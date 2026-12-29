//! The Claude design agent in the app: sign-in, one conversation about the
//! open project, and the connection between `hds_agent` and the window.
//!
//! The user's API key is kept in the system's credential store (macOS
//! Keychain, Windows Credential Manager, Secret Service on Linux). It is
//! never written to a file and never sent to the user interface.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use hds_agent::{AgentEvent, Client, Conversation, End, Host, ModelChoice, PictureRequest, MODELS};
use hds_building::{Engine, Update};
use hds_core::LevelId;
use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, Response};
use tauri::{Manager, State};
use tokio::sync::{oneshot, watch};

use crate::{bin, header, lock, raw_body, AppState, CmdResult};

const KEY_SERVICE: &str = "studio.homedesign.app";
const KEY_NAME: &str = "anthropic-api-key";
const PICTURE_TIMEOUT: Duration = Duration::from_secs(60);
const PICTURE_LIMIT: usize = 4 << 20;

/// Which account the agent uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// The API key entered in the app.
    Key,
    /// The Anthropic sign-in of this computer, chosen by the user.
    Environment,
    /// The user's own Claude Code, in the panel (see `claude_code.rs`).
    ClaudeCode,
}

/// Saved in `agent.json`; holds no secrets.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Settings {
    source: Option<Source>,
    model: Option<String>,
}

type PictureReply = oneshot::Sender<Result<Vec<u8>, String>>;

pub struct Agent {
    file: PathBuf,
    settings: Mutex<Settings>,
    client: Mutex<Option<Client>>,
    /// Counts opened projects and new chats: work of an older one ends.
    chat: AtomicU64,
    /// The conversation while no message is being worked on.
    conversation: Mutex<Option<(u64, Conversation)>>,
    /// Stops the message being worked on.
    running: Mutex<Option<watch::Sender<bool>>>,
    waiting: Mutex<HashMap<u64, PictureReply>>,
    pictures: AtomicU64,
}

pub fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Agent {
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join("agent.json");
        let settings = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            file,
            settings: Mutex::new(settings),
            client: Mutex::new(None),
            chat: AtomicU64::new(0),
            conversation: Mutex::new(None),
            running: Mutex::new(None),
            waiting: Mutex::default(),
            pictures: AtomicU64::new(0),
        }
    }

    /// Another project replaces the open one. Call with the engine locked,
    /// so that no change meant for the old project reaches the new one.
    pub fn project_closed(&self) {
        self.chat.fetch_add(1, Ordering::SeqCst);
        self.stop();
        *held(&self.conversation) = None;
    }

    /// Number of the current chat.
    pub fn chat(&self) -> u64 {
        self.chat.load(Ordering::SeqCst)
    }

    fn stop(&self) {
        if let Some(s) = &*held(&self.running) {
            let _ = s.send(true);
        }
    }

    fn change(&self, f: impl FnOnce(&mut Settings)) -> CmdResult<()> {
        let mut s = held(&self.settings);
        f(&mut s);
        let text = serde_json::to_vec_pretty(&*s).map_err(|e| e.to_string())?;
        std::fs::write(&self.file, text)
            .map_err(|e| format!("The agent's settings could not be saved: {e}"))
    }

    fn model(&self) -> &'static str {
        let s = held(&self.settings);
        MODELS
            .iter()
            .find(|m| Some(m.id) == s.model.as_deref())
            .unwrap_or(&MODELS[0])
            .id
    }

    fn status(&self) -> AgentStatus {
        let source = held(&self.settings).source;
        AgentStatus {
            source,
            environment: hds_agent::has_environment_sign_in(),
            claude_code: crate::claude_code::program().is_some(),
            model: self.model(),
            models: MODELS,
        }
    }

    /// The signed-in client, made at the first message (reading the key may
    /// make the system ask the user for permission).
    async fn client(&self) -> CmdResult<Client> {
        if let Some(c) = &*held(&self.client) {
            return Ok(c.clone());
        }
        let source = held(&self.settings).source;
        let c = match source {
            None | Some(Source::ClaudeCode) => {
                return Err("Connect the agent to an Anthropic account first.".into())
            }
            Some(Source::Environment) => environment_client().await?,
            Some(Source::Key) => {
                let key = key_store(|e| e.get_password())
                    .await
                    .map_err(|e| format!("The API key could not be read ({e}). Enter it again."))?;
                Client::new(key).map_err(|e| e.to_string())?
            }
        };
        *held(&self.client) = Some(c.clone());
        Ok(c)
    }
}

/// Access the credential store away from the async threads: it may wait for
/// the user to answer a system prompt.
async fn key_store<T: Send + 'static>(
    f: impl FnOnce(keyring::Entry) -> keyring::Result<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        keyring::Entry::new(KEY_SERVICE, KEY_NAME).and_then(f)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

async fn environment_client() -> CmdResult<Client> {
    // Reads files.
    tauri::async_runtime::spawn_blocking(Client::from_env)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("The Anthropic sign-in of this computer does not work: {e}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStatus {
    /// `null`: not connected.
    source: Option<Source>,
    /// This computer has an Anthropic sign-in that could be used.
    environment: bool,
    /// Claude Code is installed on this computer.
    claude_code: bool,
    model: &'static str,
    models: &'static [ModelChoice],
}

#[tauri::command]
pub async fn agent_status(state: State<'_, AppState>) -> CmdResult<AgentStatus> {
    Ok(state.agent.status())
}

/// Connect with an API key, or (without one) with this computer's own
/// Anthropic sign-in. Checked with Anthropic before it is kept.
#[tauri::command]
pub async fn agent_connect(
    state: State<'_, AppState>,
    key: Option<String>,
) -> CmdResult<AgentStatus> {
    let agent = &state.agent;
    let (client, source) = match key {
        Some(k) => {
            let k = k.trim().to_string();
            if k.is_empty() || k.chars().any(|c| c.is_whitespace() || c.is_control()) {
                return Err("Paste the whole API key. It starts with \"sk-ant-\".".into());
            }
            let c = Client::new(k.clone()).map_err(|e| e.to_string())?;
            hds_agent::chat::check(&c).await?;
            key_store(move |e| e.set_password(&k)).await.map_err(|e| {
                format!("The API key could not be stored safely on this computer: {e}")
            })?;
            (c, Source::Key)
        }
        None => {
            let c = environment_client().await?;
            hds_agent::chat::check(&c).await?;
            (c, Source::Environment)
        }
    };
    // What Claude thought in a conversation is only valid in its account.
    end_chat(&state);
    *held(&agent.client) = Some(client);
    agent.change(|s| s.source = Some(source))?;
    Ok(agent.status())
}

/// Work with the user's Claude Code, which has its own sign-in.
#[tauri::command]
pub async fn agent_use_claude_code(state: State<'_, AppState>) -> CmdResult<AgentStatus> {
    let agent = &state.agent;
    if crate::claude_code::program().is_none() {
        return Err(
            "Claude Code was not found on this computer. Install it, then try again.".into(),
        );
    }
    end_chat(&state);
    *held(&agent.client) = None;
    agent.change(|s| s.source = Some(Source::ClaudeCode))?;
    Ok(agent.status())
}

/// Forget the account and delete the stored key.
#[tauri::command]
pub async fn agent_disconnect(state: State<'_, AppState>) -> CmdResult<AgentStatus> {
    let agent = &state.agent;
    end_chat(&state);
    state.claude_code.stop();
    let had_key = held(&agent.settings).source == Some(Source::Key);
    *held(&agent.client) = None;
    agent.change(|s| s.source = None)?;
    if had_key {
        key_store(|e| match e.delete_credential() {
            Err(keyring::Error::NoEntry) => Ok(()),
            r => r,
        })
        .await
        .map_err(|e| format!("The API key could not be deleted from this computer: {e}"))?;
    }
    Ok(agent.status())
}

#[tauri::command]
pub async fn agent_set_model(state: State<'_, AppState>, model: String) -> CmdResult<AgentStatus> {
    if !MODELS.iter().any(|m| m.id == model) {
        return Err("This model is not available.".into());
    }
    state.agent.change(|s| s.model = Some(model))?;
    Ok(state.agent.status())
}

/// What became of a message.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentOutcome {
    end: Option<End>,
    error: Option<String>,
    /// Nothing was done; the message can be sent again as it is.
    unsent: bool,
}

pub struct Window {
    pub app: tauri::AppHandle,
    /// The chat it works for: see [`Agent::chat`].
    pub chat: u64,
    pub events: Channel<AgentEvent>,
    pub updates: Channel<Response>,
}

impl Host for Window {
    fn emit(&self, event: AgentEvent) {
        let _ = self.events.send(event);
    }
    fn engine<R>(&self, f: impl FnOnce(&mut Engine) -> R) -> Result<R, String> {
        let state = self.app.state::<AppState>();
        let mut e = lock(&state);
        if state.agent.chat() != self.chat {
            return Err("The project was closed.".into());
        }
        Ok(f(&mut e))
    }
    fn updated(&self, update: &Update) {
        if let Ok(r) = bin(update) {
            let _ = self.updates.send(r);
        }
    }
    async fn picture(&self, request: PictureRequest) -> Result<Vec<u8>, String> {
        let state = self.app.state::<AppState>();
        let id = state.agent.pictures.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = oneshot::channel();
        held(&state.agent.waiting).insert(id, tx);
        self.emit(AgentEvent::Picture { id, request });
        let drawn = tokio::time::timeout(PICTURE_TIMEOUT, rx).await;
        held(&state.agent.waiting).remove(&id);
        match drawn {
            Ok(Ok(r)) => r,
            _ => Err("the window did not draw it".into()),
        }
    }
}

/// Send a message and work on it until Claude is done. Events for the chat
/// and updates of the design (as from `execute`) come over the channels.
#[tauri::command]
pub async fn agent_send(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    text: String,
    level: Option<LevelId>,
    selected: Vec<uuid::Uuid>,
    events: Channel<AgentEvent>,
    updates: Channel<Response>,
) -> CmdResult<AgentOutcome> {
    let agent = &state.agent;
    let (stop, mut stopped) = watch::channel(false);
    {
        let mut r = held(&agent.running);
        if r.is_some() {
            return Err("Claude is still working on the last message.".into());
        }
        *r = Some(stop);
    }
    // Whatever happens, the next message must be possible.
    struct Free<'a>(&'a Agent);
    impl Drop for Free<'_> {
        fn drop(&mut self) {
            *held(&self.0.running) = None;
        }
    }
    let _free = Free(agent);

    let failed = |message: String| AgentOutcome {
        end: None,
        error: Some(message),
        unsent: true,
    };
    let chat = agent.chat();
    let client = match agent.client().await {
        Ok(c) => c,
        Err(e) => return Ok(failed(e)),
    };
    let mut conversation = match held(&agent.conversation).take() {
        Some((id, c)) if id == chat => c,
        _ => Conversation::default(),
    };
    let window = Window {
        app: app.clone(),
        chat,
        events,
        updates,
    };
    let context = window.engine(|e| hds_agent::summary::context(e.document(), level, &selected));
    let result = match context {
        Ok(context) => {
            conversation
                .send(
                    &client,
                    &window,
                    agent.model(),
                    &text,
                    &context,
                    &mut stopped,
                )
                .await
        }
        Err(e) => return Ok(failed(e)),
    };
    {
        let mut kept = held(&agent.conversation);
        if agent.chat() == chat {
            *kept = Some((chat, conversation));
        }
    }
    Ok(match result {
        Ok(end) => AgentOutcome {
            end: Some(end),
            error: None,
            unsent: false,
        },
        Err(f) => AgentOutcome {
            end: None,
            error: Some(f.message),
            unsent: f.unsent,
        },
    })
}

#[tauri::command]
pub async fn agent_stop(state: State<'_, AppState>) -> CmdResult<()> {
    state.agent.stop();
    Ok(())
}

/// End the conversation; the project stays open.
fn end_chat(state: &State<'_, AppState>) {
    let _e = lock(state);
    state.agent.project_closed();
}

/// Start a new conversation about the same project.
#[tauri::command]
pub async fn agent_reset(state: State<'_, AppState>) -> CmdResult<()> {
    end_chat(&state);
    Ok(())
}

/// The picture asked for with [`AgentEvent::Picture`] (`x-id` header, JPEG
/// body), or why there is none (`x-error` header).
#[tauri::command]
pub async fn agent_picture(
    state: State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> CmdResult<()> {
    let id: u64 = header(&request, "x-id")?
        .parse()
        .map_err(|_| "bad picture number")?;
    let result = match header(&request, "x-error") {
        Ok(e) if !e.is_empty() => Err(e),
        _ => raw_body(&request).and_then(|b| {
            if b.len() > PICTURE_LIMIT || !b.starts_with(&[0xff, 0xd8]) {
                Err("not a usable picture".into())
            } else {
                Ok(b)
            }
        }),
    };
    if let Some(tx) = held(&state.agent.waiting).remove(&id) {
        let _ = tx.send(result);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_hold_the_choice_but_never_a_key() {
        let dir = std::env::temp_dir().join(format!("hds-agent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = Agent::load(&dir);
        assert!(a.status().source.is_none());
        assert_eq!(a.model(), MODELS[0].id);
        a.change(|s| {
            s.source = Some(Source::Key);
            s.model = Some(MODELS[1].id.into());
        })
        .unwrap();
        let b = Agent::load(&dir);
        assert_eq!(b.model(), MODELS[1].id);
        assert_eq!(b.status().source, Some(Source::Key));
        // A model that no longer exists falls back to the default.
        b.change(|s| s.model = Some("gone".into())).unwrap();
        assert_eq!(Agent::load(&dir).model(), MODELS[0].id);
        let mut keys: Vec<String> = serde_json::from_slice::<serde_json::Value>(
            &std::fs::read(dir.join("agent.json")).unwrap(),
        )
        .unwrap()
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
        keys.sort();
        assert_eq!(keys, ["model", "source"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn closing_the_project_stops_the_work_and_forgets_the_chat() {
        let a = Agent::load(Path::new("/nonexistent"));
        let (tx, rx) = watch::channel(false);
        *held(&a.running) = Some(tx);
        *held(&a.conversation) = Some((0, Conversation::default()));
        a.project_closed();
        assert!(*rx.borrow());
        assert!(held(&a.conversation).is_none());
        assert_eq!(a.chat.load(Ordering::SeqCst), 1);
    }
}
