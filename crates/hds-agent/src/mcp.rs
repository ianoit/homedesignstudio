//! The design tools for Claude Code, over the Model Context Protocol
//! (streamable HTTP, on this computer only).
//!
//! The server answers only requests that carry the token of the session and
//! that no web page sent: a browser always names the page's `Origin`.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use base64::prelude::{Engine as _, BASE64_STANDARD};
use serde_json::{json, Value};

use crate::chat::Host;
use crate::tools::{Content, Done, Toolbox, SPECS};

/// Name of the server in Claude Code; its tools are `mcp__<name>__<tool>`.
pub const NAME: &str = "home-design";
const VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];
const BODY_LIMIT: usize = 8 << 20;

/// Answer one JSON-RPC message; notifications have no answer. `context` is
/// added to `get_design`: what the user is looking at.
pub async fn handle<H: Host>(
    host: &H,
    tools: &mut Toolbox,
    context: &str,
    message: &Value,
) -> Option<Value> {
    let id = message.get("id").filter(|v| !v.is_null())?;
    let params = &message["params"];
    let result = match message["method"].as_str().unwrap_or_default() {
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or_default();
            let version = VERSIONS
                .iter()
                .find(|v| **v == asked)
                .unwrap_or(&VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "Home Design Studio", "version": env!("CARGO_PKG_VERSION") }
            })
        }
        "ping" => json!({}),
        "tools/list" => {
            let list: Vec<Value> = SPECS
                .iter()
                .map(|t| {
                    json!({
                        "name": t.name,
                        "description": t.description,
                        "inputSchema": (t.schema)(),
                        "annotations": {
                            "readOnlyHint": t.name != "apply_design",
                            "destructiveHint": false,
                            "openWorldHint": false
                        }
                    })
                })
                .collect();
            json!({ "tools": list })
        }
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let none = json!({});
            let input = params.get("arguments").unwrap_or(&none);
            let done = tools.run(host, name, input).await;
            tool_result(done, if name == "get_design" { context } else { "" })
        }
        other => {
            return Some(json!({
                "jsonrpc": "2.0", "id": id,
                "error": { "code": -32601, "message": format!("unknown method {other}") }
            }))
        }
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

pub fn tool_result(done: Done, context: &str) -> Value {
    match done.result {
        Ok(Content::Text(t)) => {
            json!({ "content": [{ "type": "text", "text": format!("{t}{context}") }] })
        }
        Ok(Content::Jpeg(b)) => json!({
            "content": [{ "type": "image", "data": BASE64_STANDARD.encode(&b), "mimeType": "image/jpeg" }]
        }),
        Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
    }
}

/// Listens until it is dropped.
pub struct Server {
    port: u16,
    closed: Arc<AtomicBool>,
}

impl Server {
    /// Start on a free port of the loopback interface. `answer` gets each
    /// message with its path, on a thread of its own.
    pub fn start(
        token: String,
        answer: impl Fn(&str, Value) -> Option<Value> + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let closed = Arc::new(AtomicBool::new(false));
        let stop = closed.clone();
        let answer = Arc::new(answer);
        let token: Arc<str> = format!("Bearer {token}").into();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(stream) = stream else { continue };
                let (answer, token) = (answer.clone(), token.clone());
                std::thread::spawn(move || {
                    let _ = connection(stream, &token, &*answer);
                });
            }
        });
        Ok(Self { port, closed })
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
        // Wake the listener so that it sees it.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
    }
}

fn connection(
    mut stream: TcpStream,
    token: &str,
    answer: &dyn Fn(&str, Value) -> Option<Value>,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(20)))?;
    // The head is small; the body is read by its length.
    let mut reader = BufReader::new(stream.try_clone()?.take((BODY_LIMIT + (64 << 10)) as u64));
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut first = line.split(' ').map(String::from);
    let method = first.next().unwrap_or_default();
    let path = first.next().unwrap_or_default();
    let (mut length, mut allowed, mut web, mut wait) = (0, false, false, false);
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let Some((name, value)) = line.trim_end().split_once(':') else {
            break;
        };
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().unwrap_or(usize::MAX),
            "authorization" => allowed = same(value, token),
            "origin" => web = true,
            "expect" => wait = true,
            _ => {}
        }
    }
    let (status, body) = if web {
        ("403 Forbidden", None)
    } else if !allowed {
        ("401 Unauthorized", None)
    } else if method != "POST" {
        // No stream of server messages, and no session to delete.
        ("405 Method Not Allowed", None)
    } else if length > BODY_LIMIT {
        ("413 Content Too Large", None)
    } else {
        if wait {
            stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        match serde_json::from_slice(&body) {
            Err(_) => ("400 Bad Request", None),
            Ok(message) => match answer(&path, message) {
                Some(a) => ("200 OK", Some(a.to_string())),
                None => ("202 Accepted", None),
            },
        }
    };
    let body = body.unwrap_or_default();
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    stream.flush()
}

/// Compare without telling by the time taken how much was right.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}
