//! Runs the user's own Claude Code in a terminal inside the app and gives
//! it the design tools through a server on this computer.
//!
//! The app starts the installed program as it is and shows its terminal.
//! Signing in happens in Claude Code itself: the app neither asks for nor
//! reads any account data.
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};

use hds_agent::claude_code::{self, Session, TOKEN};
use hds_agent::{mcp, prompt, summary, AgentEvent, Host};
use hds_core::LevelId;
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use serde_json::Value;
use tauri::ipc::{Channel, Response};
use tauri::{Manager, State};

use crate::agent::{held, Window};
use crate::{AppState, CmdResult};

struct Running {
    id: u64,
    terminal: Box<dyn MasterPty + Send>,
    /// Typed text, written by a thread so that the window never waits.
    input: mpsc::Sender<String>,
    program: Box<dyn ChildKiller + Send + Sync>,
    _server: mcp::Server,
}

/// The floor the user is on and what they have selected.
type View = (Option<LevelId>, Vec<uuid::Uuid>);

#[derive(Default)]
pub struct ClaudeCode {
    running: Mutex<Option<Running>>,
    view: Mutex<View>,
    ids: AtomicU64,
}

impl ClaudeCode {
    pub fn stop(&self) {
        if let Some(mut r) = held(&self.running).take() {
            let _ = r.program.kill();
        }
    }
}

/// The installed Claude Code.
pub fn program() -> Option<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    claude_code::find(home.as_ref(), std::env::var_os("PATH").as_deref())
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        cols: cols.clamp(20, 500),
        rows: rows.clamp(5, 300),
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// What the local server does for Claude Code.
struct Bridge {
    app: tauri::AppHandle,
    events: Channel<AgentEvent>,
    updates: Channel<Response>,
    /// One call at a time, and the chat (project) that Claude knows.
    session: Mutex<Known>,
}

#[derive(Default)]
struct Known {
    session: Session,
    chat: Option<u64>,
    /// Claude Code announces the user's messages (hooks may be turned off).
    announced: bool,
}

impl Bridge {
    fn answer(&self, path: &str, message: &Value) -> Option<Value> {
        let state = self.app.state::<AppState>();
        let hook = path == "/hook";
        let call = message["method"] == "tools/call";
        if !hook && !call {
            // Must not wait for a picture that is being drawn.
            let window = self.window(0);
            return tauri::async_runtime::block_on(mcp::handle(
                &window,
                &mut Default::default(),
                "",
                message,
            ));
        }
        let mut known = held(&self.session);
        let now = state.agent.chat();
        known.announced |= hook;
        // Work that is under way must not reach another project. The user's
        // next message is about the one that is open then.
        let read = message["params"]["name"] == "get_design";
        let adopt = known.chat.is_none() || hook || (!known.announced && read);
        if adopt && known.chat.replace(now) != Some(now) {
            known.session.tools.forget();
        }
        let window = self.window(known.chat.unwrap_or(now));
        let (level, selected) = held(&state.claude_code.view).clone();
        let context = window
            .engine(|e| summary::context(e.document(), level, &selected))
            .unwrap_or_default();
        if hook {
            return known.session.hook(&window, &context, message);
        }
        tauri::async_runtime::block_on(mcp::handle(
            &window,
            &mut known.session.tools,
            &context,
            message,
        ))
    }

    fn window(&self, chat: u64) -> Window {
        Window {
            app: self.app.clone(),
            chat,
            events: self.events.clone(),
            updates: self.updates.clone(),
        }
    }
}

/// Start Claude Code in a terminal of the given size. What it prints comes
/// over `output`; `ended` gets its exit code.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn claude_code_start(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    cols: u16,
    rows: u16,
    output: Channel<Response>,
    ended: Channel<u32>,
    events: Channel<AgentEvent>,
    updates: Channel<Response>,
) -> CmdResult<()> {
    let program = program()
        .ok_or("Claude Code was not found on this computer. Install it, then try again.")?;
    let this = &state.claude_code;
    this.stop();

    // A folder of its own: Claude Code works in the folder it starts in.
    let folder = state.data_dir.join("claude-code");
    let instructions = state.data_dir.join("claude-code-instructions.md");
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(&instructions, prompt::claude_code()))
        .map_err(|e| format!("Claude Code could not be prepared: {e}"))?;

    let token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let bridge = Arc::new(Bridge {
        app: app.clone(),
        events,
        updates,
        session: Mutex::default(),
    });
    let server = mcp::Server::start(token.clone(), move |path, m| bridge.answer(path, &m))
        .map_err(|e| format!("The connection for Claude Code could not be opened: {e}"))?;

    let mut cmd = CommandBuilder::new(&program);
    cmd.args(claude_code::arguments(&server.url(), &instructions));
    cmd.cwd(&folder);
    cmd.env(TOKEN, &token);
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    // The description of a large house is longer than the usual limit.
    cmd.env("MAX_MCP_OUTPUT_TOKENS", "60000");
    // Set when the app itself was started from a Claude Code session.
    for k in [
        "CLAUDECODE",
        "CLAUDE_CODE_ENTRYPOINT",
        "CLAUDE_CODE_SSE_PORT",
        "CLAUDE_CODE_SESSION_ID",
        "CLAUDE_CODE_CHILD_SESSION",
    ] {
        cmd.env_remove(k);
    }

    let failed = |e: &dyn std::fmt::Display| format!("Claude Code could not be started: {e}");
    let pty = native_pty_system()
        .openpty(size(cols, rows))
        .map_err(|e| failed(&e))?;
    let mut reader = pty.master.try_clone_reader().map_err(|e| failed(&e))?;
    let mut writer = pty.master.take_writer().map_err(|e| failed(&e))?;
    let mut child = pty.slave.spawn_command(cmd).map_err(|e| failed(&e))?;
    drop(pty.slave);

    let (input, typed) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for t in typed {
            if writer
                .write_all(t.as_bytes())
                .and_then(|()| writer.flush())
                .is_err()
            {
                return;
            }
        }
    });
    let id = this.ids.fetch_add(1, Ordering::SeqCst) + 1;
    let started = Running {
        id,
        terminal: pty.master,
        input,
        program: child.clone_killer(),
        _server: server,
    };
    if let Some(mut other) = held(&this.running).replace(started) {
        // Started twice at the same moment.
        let _ = other.program.kill();
    }
    std::thread::spawn(move || {
        let mut buf = vec![0; 32 << 10];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 || output.send(Response::new(buf[..n].to_vec())).is_err() {
                return;
            }
        }
    });
    std::thread::spawn(move || {
        let code = child.wait().map(|s| s.exit_code()).unwrap_or(1);
        let state = app.state::<AppState>();
        let mut running = held(&state.claude_code.running);
        if running.as_ref().is_some_and(|r| r.id == id) {
            *running = None;
        }
        drop(running);
        let _ = ended.send(code);
    });
    Ok(())
}

/// Keys and pasted text. Not async: they must arrive in order.
#[tauri::command]
pub fn claude_code_input(state: State<'_, AppState>, text: String) {
    if let Some(r) = &*held(&state.claude_code.running) {
        let _ = r.input.send(text);
    }
}

#[tauri::command]
pub fn claude_code_resize(state: State<'_, AppState>, cols: u16, rows: u16) {
    if let Some(r) = &*held(&state.claude_code.running) {
        let _ = r.terminal.resize(size(cols, rows));
    }
}

/// What "this" and "here" mean in the user's next message.
#[tauri::command]
pub fn claude_code_context(
    state: State<'_, AppState>,
    level: Option<LevelId>,
    selected: Vec<uuid::Uuid>,
) {
    *held(&state.claude_code.view) = (level, selected);
}

#[tauri::command]
pub async fn claude_code_stop(state: State<'_, AppState>) -> CmdResult<()> {
    state.claude_code.stop();
    Ok(())
}
