//! The local server for Claude Code, over a real connection.
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};

use hds_agent::claude_code::Session;
use hds_agent::mcp::{handle, Server};
use hds_agent::{AgentEvent, Host, PictureRequest};
use hds_building::{Engine, Update};
use hds_core::Document;
use serde_json::{json, Value};

struct App(Mutex<Engine>);

impl Host for App {
    fn emit(&self, _: AgentEvent) {}
    fn engine<R>(&self, f: impl FnOnce(&mut Engine) -> R) -> Result<R, String> {
        Ok(f(&mut self.0.lock().unwrap()))
    }
    fn updated(&self, _: &Update) {}
    async fn picture(&self, _: PictureRequest) -> Result<Vec<u8>, String> {
        Ok(vec![0xff, 0xd8, 0xff])
    }
}

struct Setup {
    app: Arc<App>,
    server: Server,
}

fn setup() -> Setup {
    let app = Arc::new(App(Mutex::new(Engine::new(Document::new("Test"), None))));
    let a = app.clone();
    let session = Mutex::new(Session::default());
    let server = Server::start("secret".into(), move |path, m| {
        let mut s = session.lock().unwrap();
        if path == "/hook" {
            return s.hook(&*a, "The user is on floor X.\n", &m);
        }
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(handle(&*a, &mut s.tools, "CONTEXT", &m))
    })
    .unwrap();
    Setup { app, server }
}

impl Setup {
    fn raw(&self, request: String) -> (u16, String) {
        let host = self.server.url().replace("http://", "");
        let mut c = TcpStream::connect(host).unwrap();
        c.write_all(request.as_bytes()).unwrap();
        let mut s = String::new();
        c.read_to_string(&mut s).unwrap();
        let (head, body) = s.split_once("\r\n\r\n").unwrap();
        (
            head.split(' ').nth(1).unwrap().parse().unwrap(),
            body.into(),
        )
    }
    fn post(&self, path: &str, headers: &str, body: &str) -> (u16, String) {
        self.raw(format!(
            "POST {path} HTTP/1.1\r\nHost: x\r\n{headers}Content-Length: {}\r\n\r\n{body}",
            body.len()
        ))
    }
    fn send(&self, path: &str, message: Value) -> Value {
        let (status, body) = self.post(
            path,
            "authorization: Bearer secret\r\n",
            &message.to_string(),
        );
        assert_eq!(status, 200, "{body}");
        serde_json::from_str(&body).unwrap()
    }
    fn call(&self, name: &str, arguments: Value) -> Value {
        self.send(
            "/mcp",
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } }),
        )["result"]
            .clone()
    }
    fn message(&self, conversation: &str) -> String {
        self.send(
            "/hook",
            json!({ "hook_event_name": "UserPromptSubmit", "session_id": conversation, "prompt": "hi" }),
        )["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .into()
    }
}

fn wall(y: f64) -> Value {
    json!({ "summary": "A wall", "operations": [{ "type": "addWalls", "level": "Ground floor", "points": [[0, y], [4, y]], "kind": "interior" }] })
}

#[test]
fn only_claude_code_gets_in() {
    let s = setup();
    let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    assert_eq!(s.post("/mcp", "", ping).0, 401);
    assert_eq!(
        s.post("/mcp", "Authorization: Bearer secreT\r\n", ping).0,
        401
    );
    // A web page cannot use it, even with the token.
    assert_eq!(
        s.post(
            "/mcp",
            "Origin: https://example.com\r\nAuthorization: Bearer secret\r\n",
            ping
        )
        .0,
        403
    );
    let auth = "Authorization: Bearer secret\r\n";
    assert_eq!(s.post("/mcp", auth, ping).0, 200);
    assert_eq!(s.post("/mcp", auth, "{").0, 400);
    assert_eq!(
        s.raw(format!("GET /mcp HTTP/1.1\r\n{auth}\r\n")).0,
        405,
        "no event stream"
    );
    assert_eq!(
        s.raw(format!(
            "POST /mcp HTTP/1.1\r\n{auth}Content-Length: 99999999999\r\n\r\n"
        ))
        .0,
        413
    );
    let note = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    assert_eq!(s.post("/mcp", auth, note).0, 202);
}

#[test]
fn it_offers_the_design_tools() {
    let s = setup();
    let hello = s.send(
        "/mcp",
        json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } }),
    );
    assert_eq!(hello["result"]["protocolVersion"], "2025-03-26");
    let list = s.send(
        "/mcp",
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
    );
    let tools = list["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 3);
    assert!(tools.iter().all(|t| t["inputSchema"]["type"] == "object"));
    let unknown = s.send(
        "/mcp",
        json!({ "jsonrpc": "2.0", "id": 2, "method": "resources/list" }),
    );
    assert_eq!(unknown["error"]["code"], -32601);
    assert_eq!(s.call("nothing", json!({}))["isError"], true);
    let picture = s.call("view_design", json!({ "view": "plan" }));
    assert_eq!(picture["content"][0]["data"], "/9j/");
}

#[test]
fn a_message_is_one_undo_step_and_says_what_changed() {
    let s = setup();
    let walls = || s.app.0.lock().unwrap().document().walls.len();
    assert!(s.message("a").contains("not seen the open design"));
    let seen = s.call("get_design", json!({}));
    assert!(seen["content"][0]["text"]
        .as_str()
        .unwrap()
        .ends_with("CONTEXT"));
    assert!(s.call("apply_design", wall(0.0))["isError"].is_null());
    s.call("apply_design", wall(3.0));
    assert_eq!(walls(), 2);
    let again = s.message("a");
    assert!(again.contains("as you last saw it"), "{again}");
    assert!(again.contains("The user is on floor X."));
    s.call("apply_design", wall(6.0));
    s.app.0.lock().unwrap().undo().unwrap();
    assert_eq!(walls(), 2, "only the last message");
    assert!(s.message("a").contains("was changed in the app"));
    s.app.0.lock().unwrap().undo().unwrap();
    assert_eq!(walls(), 0, "both changes of the first message");
    s.call("get_design", json!({}));
    assert!(s.message("a").contains("as you last saw it"));
    assert!(s.message("b").contains("not seen the open design"));
}
