//! The conversation with the Claude API: streams replies, runs the tools
//! Claude calls and sends the results back until it is done.
//!
//! The history is append-only (thinking blocks are only valid behind the
//! exact messages that produced them). A reply that was stopped, refused or
//! cut off is never added, so the history is always valid to continue.
use std::future::Future;

use anthropic::types::beta::messages::{
    BetaBase64ImageSourceMediaType, BetaCacheControl, BetaContentBlock, BetaContentBlockDelta,
    BetaContentBlockParam, BetaContentBlockStartEventContentBlock as Start, BetaEffortLevel,
    BetaFallbacksParam, BetaImageBlockParam, BetaMessage, BetaMessageParam, BetaMessageStreamEvent,
    BetaOutputConfig, BetaStopReason, BetaThinkingConfigAdaptive, BetaThinkingDisplayMode,
    BetaTool, BetaToolInputSchema, BetaToolResultBlockParam, BetaToolUseBlock, MessageCreateParams,
};
use anthropic::{ApiErrorKind, CallError, Client, StreamError};
use hds_building::{Engine, Update};
use hds_core::LevelId;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::watch;

use crate::tools::{self, Content, Done, Toolbox};
use crate::{prompt, summary};

const MAX_TOKENS: i64 = 64_000;
/// Replies per user message before the agent pauses and asks.
const MAX_STEPS: usize = 60;
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
const UPDATES_BETA: &str = "thinking-display-updates-2026-08-18";

/// A model the user can choose.
#[derive(Debug, Clone, Copy, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelChoice {
    pub id: &'static str,
    pub label: &'static str,
    pub note: &'static str,
}

/// The first is the default.
pub const MODELS: &[ModelChoice] = &[
    ModelChoice {
        id: "claude-opus-5-6",
        label: "Opus 5.6",
        note: "Best designs",
    },
    ModelChoice {
        id: "claude-sonnet-5-6",
        label: "Sonnet 5.6",
        note: "Lower cost",
    },
    ModelChoice {
        id: "claude-haiku-5-5",
        label: "Haiku 5.5",
        note: "Lowest cost, for small changes",
    },
];

/// What the panel shows while the agent works.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AgentEvent {
    /// A request was sent, or Claude is thinking.
    Thinking,
    /// A new paragraph of the reply starts (`note`: a progress note).
    TextStart {
        note: bool,
    },
    Text {
        delta: String,
    },
    /// The connection broke; the text since the last tool is sent again.
    Restart,
    /// Claude is writing a tool call.
    ToolStart {
        id: String,
        name: String,
    },
    /// Operations written so far.
    ToolProgress {
        id: String,
        count: usize,
    },
    ToolEnd {
        id: String,
        ok: bool,
        title: String,
    },
    /// Claude wants to see this picture; answered through the host.
    Picture {
        #[ts(type = "number")]
        id: u64,
        request: PictureRequest,
    },
    /// Tokens of the last reply.
    Usage {
        #[ts(type = "number")]
        input: i64,
        #[ts(type = "number")]
        cached: i64,
        #[ts(type = "number")]
        output: i64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum PictureView {
    /// Floor plan of `level`.
    Plan,
    Front,
    Back,
    Left,
    Right,
    /// The whole house from above, at the front right.
    Aerial,
    /// `level` from above without roof and ceiling.
    Cutaway,
    /// From `from` towards `to` at eye height on `level`.
    Interior,
}

/// A picture the user interface draws for the agent.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct PictureRequest {
    pub view: PictureView,
    pub level: LevelId,
    pub from: Option<[f64; 2]>,
    pub to: Option<[f64; 2]>,
}

/// The app around the agent.
pub trait Host: Send + Sync {
    fn emit(&self, event: AgentEvent);
    /// Run `f` on the open project. Fails when the project this
    /// conversation is about was closed.
    fn engine<R>(&self, f: impl FnOnce(&mut Engine) -> R) -> Result<R, String>;
    /// Called from inside [`Host::engine`], so updates arrive in order.
    fn updated(&self, update: &Update);
    /// A JPEG picture of the design.
    fn picture(
        &self,
        request: PictureRequest,
    ) -> impl Future<Output = Result<Vec<u8>, String>> + Send;
}

/// How a message ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum End {
    Done,
    /// The user pressed Stop.
    Stopped,
    /// Many steps without finishing; the user may ask to go on.
    Paused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub message: String,
    /// Nothing was done: the user's message was taken back.
    pub unsent: bool,
}

pub struct Conversation {
    system: String,
    messages: Vec<BetaMessageParam>,
    tools: Toolbox,
    /// Another model took over once, which the history records.
    fell_back: bool,
}

impl Default for Conversation {
    fn default() -> Self {
        Self {
            system: prompt::system(),
            messages: Vec::new(),
            tools: Toolbox::default(),
            fell_back: false,
        }
    }
}

enum Stop {
    User,
    Error(String),
}

/// Resolves when the user presses Stop.
async fn stopped(stop: &mut watch::Receiver<bool>) {
    if stop.wait_for(|s| *s).await.is_err() {
        // Nobody can stop it any more.
        std::future::pending::<()>().await;
    }
}

impl Conversation {
    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    /// Send the user's message and work until Claude is done. `context`
    /// says what the user has selected.
    pub async fn send<H: Host>(
        &mut self,
        client: &Client,
        host: &H,
        model: &str,
        text: &str,
        context: &str,
        stop: &mut watch::Receiver<bool>,
    ) -> Result<End, Failure> {
        let start = self.messages.len();
        let seen = self.tools.seen;
        let fail = |message: String, unsent: bool| Failure { message, unsent };
        self.tools.next_message();
        // The design as it is now, unless Claude has seen this very state.
        let (revision, design) = host
            .engine(|e| (e.revision(), summary::design(e, None)))
            .map_err(|m| fail(m, true))?;
        let mut about = String::from("<app_state>\n");
        if self.tools.seen != Some(revision) {
            about.push_str(if self.tools.seen.is_some() {
                "The design was changed in the app since your last look. It is now:\n"
            } else {
                "The design now:\n"
            });
            about.push_str(&design);
        }
        about.push_str(context);
        about.push_str("\n</app_state>");
        self.tools.seen = Some(revision);
        self.messages.push(BetaMessageParam::user(vec![
            BetaContentBlockParam::text(about),
            BetaContentBlockParam::text(text),
        ]));

        for _ in 0..MAX_STEPS {
            let reply = match self.reply(client, host, model, stop).await {
                Ok(r) => r,
                Err(s) => {
                    // Without an answer the message is as good as not sent.
                    let unsent = self.messages.len() == start + 1;
                    if unsent {
                        self.messages.truncate(start);
                        self.tools.seen = seen;
                    }
                    return match s {
                        Stop::User => Ok(End::Stopped),
                        Stop::Error(m) => Err(fail(m, unsent)),
                    };
                }
            };
            let reply = for_history(reply);
            self.fell_back |= reply
                .content
                .iter()
                .any(|b| matches!(b, BetaContentBlock::Fallback(_)));
            let calls: Vec<BetaToolUseBlock> = match reply.stop_reason {
                Some(BetaStopReason::ToolUse) => reply.tool_uses().cloned().collect(),
                _ => Vec::new(),
            };
            let pause = reply.stop_reason == Some(BetaStopReason::PauseTurn);
            // The API takes no empty messages.
            if !reply.content.is_empty() {
                self.messages.push(reply.into());
            }
            if calls.is_empty() {
                if pause {
                    continue;
                }
                return Ok(End::Done);
            }
            // Every call gets a result, all in one message.
            let mut results = Vec::new();
            for call in &calls {
                let r = if *stop.borrow() {
                    call.error_result("The user stopped you before this ran.")
                } else {
                    self.run(host, call, stop).await
                };
                results.push(r);
            }
            self.messages.push(BetaMessageParam::user(results));
            if *stop.borrow() {
                return Ok(End::Stopped);
            }
        }
        Ok(End::Paused)
    }

    fn params(&self, model: &str) -> MessageCreateParams {
        let mut p = MessageCreateParams::new(model, self.messages.clone(), MAX_TOKENS)
            .system(self.system.as_str())
            .cache_control(BetaCacheControl::ephemeral())
            .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium));
        let mut thinking = BetaThinkingConfigAdaptive::new();
        if !model.contains("haiku") {
            // Progress notes between tool calls, and another model when the
            // safety classifiers wrongly decline a harmless request.
            thinking = thinking.display(BetaThinkingDisplayMode::Updates);
            p = p
                .add_beta(UPDATES_BETA)
                .add_beta(FALLBACK_BETA)
                .fallbacks(BetaFallbacksParam::Default);
        } else if self.fell_back {
            // The history has blocks that belong to that feature.
            p = p.add_beta(FALLBACK_BETA);
        }
        p = p.thinking(thinking);
        for t in tools() {
            p = p.add_tool(t);
        }
        p
    }

    /// One complete reply that may go into the history.
    async fn reply<H: Host>(
        &self,
        client: &Client,
        host: &H,
        model: &str,
        stop: &mut watch::Receiver<bool>,
    ) -> Result<BetaMessage, Stop> {
        let params = self.params(model);
        let mut again = true;
        let reply = loop {
            host.emit(AgentEvent::Thinking);
            let sent = tokio::select! {
                biased;
                () = stopped(stop) => return Err(Stop::User),
                r = stream(client, host, &params) => r,
            };
            match sent {
                Ok(m) => break m,
                // The SDK retries requests, but not a stream that broke.
                Err((_, true)) if again => {
                    again = false;
                    host.emit(AgentEvent::Restart);
                }
                Err((m, _)) => return Err(Stop::Error(m)),
            }
        };
        let u = &reply.usage;
        let cached = u.cache_read_input_tokens.unwrap_or(0);
        host.emit(AgentEvent::Usage {
            input: u.input_tokens + cached + u.cache_creation_input_tokens.unwrap_or(0),
            cached,
            output: u.output_tokens,
        });
        match &reply.stop_reason {
            Some(BetaStopReason::Refusal) => Err(Stop::Error(
                "Claude declined this request. Try to word it differently.".into(),
            )),
            Some(BetaStopReason::MaxTokens) => Err(Stop::Error(
                "The reply got too long and was cut off. Ask for the design in smaller parts."
                    .into(),
            )),
            Some(BetaStopReason::ModelContextWindowExceeded) => Err(Stop::Error(
                "This conversation is full. Start a new chat; your design stays as it is.".into(),
            )),
            _ => Ok(reply),
        }
    }

    async fn run<H: Host>(
        &mut self,
        host: &H,
        call: &BetaToolUseBlock,
        stop: &mut watch::Receiver<bool>,
    ) -> BetaToolResultBlockParam {
        let input = match call.parse_input::<Value>() {
            Ok(v) => v,
            Err(e) => return call.error_result(format!("Invalid input: {e}")),
        };
        let done = tokio::select! {
            r = self.tools.run(host, &call.name, &input) => r,
            () = stopped(stop) => Done::failed("The user stopped you.", "Stopped"),
        };
        host.emit(AgentEvent::ToolEnd {
            id: call.id.clone(),
            ok: done.result.is_ok(),
            title: done.title,
        });
        match done.result {
            Ok(Content::Text(t)) => BetaToolResultBlockParam::new(&call.id).add_block(t),
            Ok(Content::Jpeg(b)) => BetaToolResultBlockParam::new(&call.id).add_block(
                BetaImageBlockParam::from_bytes(b, BetaBase64ImageSourceMediaType::Jpeg),
            ),
            Err(e) => call.error_result(e),
        }
    }
}

/// Send one request and pass its events on. The error says whether trying
/// again can help.
async fn stream<H: Host>(
    client: &Client,
    host: &H,
    params: &MessageCreateParams,
) -> Result<BetaMessage, (String, bool)> {
    let mut s = client
        .beta()
        .messages()
        .create_stream(params)
        .accumulate()
        .await
        .map_err(|e| (call_error(&e), false))?;
    let broken = |e: StreamError| (stream_error(&e), e.is_retryable());
    // The tool call being written: id, operations announced, unread text.
    let mut tool: Option<(String, usize, String)> = None;
    let mut note = false;
    while let Some(event) = s.try_next().await.map_err(broken)? {
        match event {
            BetaMessageStreamEvent::ContentBlockStart(b) => {
                tool = None;
                note = false;
                match b.content_block {
                    Start::Text(t) => {
                        host.emit(AgentEvent::TextStart { note: false });
                        if !t.text.is_empty() {
                            host.emit(AgentEvent::Text { delta: t.text });
                        }
                    }
                    Start::Thinking(_) => host.emit(AgentEvent::Thinking),
                    Start::ToolUse(t) => {
                        host.emit(AgentEvent::ToolStart {
                            id: t.id.clone(),
                            name: t.name.clone(),
                        });
                        tool = Some((t.id, 0, String::new()));
                    }
                    _ => {}
                }
            }
            BetaMessageStreamEvent::ContentBlockDelta(d) => match d.delta {
                BetaContentBlockDelta::Text(t) => host.emit(AgentEvent::Text { delta: t.text }),
                BetaContentBlockDelta::Thinking(t) if !t.thinking.is_empty() => {
                    if !note {
                        note = true;
                        host.emit(AgentEvent::TextStart { note: true });
                    }
                    host.emit(AgentEvent::Text { delta: t.thinking });
                }
                BetaContentBlockDelta::InputJson(j) => {
                    if let Some((id, count, rest)) = &mut tool {
                        rest.push_str(&j.partial_json);
                        let found = rest.matches("\"type\"").count();
                        if found > 0 {
                            *count += found;
                            let end = rest.rfind("\"type\"").unwrap_or(0) + "\"type\"".len();
                            rest.drain(..end);
                            host.emit(AgentEvent::ToolProgress {
                                id: id.clone(),
                                count: *count,
                            });
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    s.final_message().await.map_err(broken)
}

/// The reply as it goes back to the API: without empty texts and without
/// what a model that declined had begun before another one took over.
fn for_history(mut m: BetaMessage) -> BetaMessage {
    let boundary = m
        .content
        .iter()
        .rposition(|b| matches!(b, BetaContentBlock::Fallback(_)));
    let mut i = 0;
    m.content.retain(|b| {
        let before = boundary.is_some_and(|at| i < at);
        i += 1;
        match b {
            BetaContentBlock::Text(t) => !t.text.is_empty(),
            BetaContentBlock::Fallback(_) => true,
            _ => !before,
        }
    });
    m
}

fn call_error(e: &CallError) -> String {
    match e {
        CallError::Api(a) => {
            let said = a.message().unwrap_or_default();
            match a.kind() {
                ApiErrorKind::Authentication => {
                    "Anthropic did not accept the sign-in. Check the API key in the Claude panel."
                        .into()
                }
                ApiErrorKind::RateLimit => {
                    "Too many requests at the moment. Wait a minute and try again.".into()
                }
                ApiErrorKind::Overloaded | ApiErrorKind::ServiceUnavailable => {
                    "Claude is very busy at the moment. Try again in a few minutes.".into()
                }
                ApiErrorKind::ContentTooLarge => {
                    "This conversation is too long. Start a new chat; your design stays as it is."
                        .into()
                }
                _ if said.contains("credit balance") => {
                    "Your Anthropic account has no credit left. Add credit in the Claude Console."
                        .into()
                }
                _ => format!("Claude could not answer: {}", or_status(said, a.status().as_u16())),
            }
        }
        CallError::Timeout(_) => "Claude took too long to answer. Try again.".into(),
        CallError::Connection(_) => {
            "Claude could not be reached. Check your internet connection; everything else in the app works without it."
                .into()
        }
        e => format!("Claude could not be asked: {e}"),
    }
}

fn or_status(said: &str, status: u16) -> String {
    if said.is_empty() {
        format!("error {status}")
    } else {
        said.into()
    }
}

fn stream_error(e: &StreamError) -> String {
    match e {
        StreamError::Timeout(_) | StreamError::Connection(_) => {
            "The connection to Claude was lost. Check your internet connection and try again."
                .into()
        }
        e => format!("Claude's reply broke off: {e}"),
    }
}

/// Check a sign-in without using any tokens.
pub async fn check(client: &Client) -> Result<(), String> {
    client
        .models()
        .list(anthropic::types::models::ModelListParams::new())
        .await
        .map(|_| ())
        .map_err(|e| call_error(&e))
}

fn tools() -> Vec<BetaTool> {
    tools::SPECS
        .iter()
        .map(|t| {
            let schema = BetaToolInputSchema::try_from((t.schema)()).expect("a JSON schema object");
            BetaTool::new(t.name, schema)
                .description(t.description)
                .eager_input_streaming(true)
        })
        .collect()
}
