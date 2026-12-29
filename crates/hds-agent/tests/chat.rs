//! The conversation loop against recorded API replies (no network).
use std::sync::Mutex;

use anthropic::transport::mock::MockHttpClient;
use anthropic::transport::TransportError;
use anthropic::types::beta::messages::{BetaMessage, BetaStopReason};
use anthropic::types::shared::ErrorType;
use hds_agent::chat::End;
use hds_agent::{AgentEvent, Conversation, Host, PictureRequest, PictureView, MODELS};
use hds_building::{Engine, Update};
use hds_core::Document;
use serde_json::{json, Value};
use tokio::sync::watch;

struct App {
    engine: Mutex<Engine>,
    events: Mutex<Vec<AgentEvent>>,
    updates: Mutex<usize>,
    pictures: Mutex<Vec<PictureRequest>>,
    /// Press Stop when a tool ends.
    stop: Option<watch::Sender<bool>>,
    closed: bool,
}

impl App {
    fn new() -> Self {
        Self {
            engine: Mutex::new(Engine::new(Document::new("Test"), None)),
            events: Default::default(),
            updates: Default::default(),
            pictures: Default::default(),
            stop: None,
            closed: false,
        }
    }
    fn text(&self) -> String {
        let mut s = String::new();
        for e in self.events.lock().unwrap().iter() {
            match e {
                AgentEvent::TextStart { .. } if !s.is_empty() => s.push('|'),
                AgentEvent::Text { delta } => s.push_str(delta),
                _ => {}
            }
        }
        s
    }
    fn walls(&self) -> usize {
        self.engine.lock().unwrap().document().walls.len()
    }
}

impl Host for App {
    fn emit(&self, event: AgentEvent) {
        if let (AgentEvent::ToolEnd { .. }, Some(s)) = (&event, &self.stop) {
            s.send(true).unwrap();
        }
        self.events.lock().unwrap().push(event);
    }
    fn engine<R>(&self, f: impl FnOnce(&mut Engine) -> R) -> Result<R, String> {
        if self.closed {
            return Err("closed".into());
        }
        Ok(f(&mut self.engine.lock().unwrap()))
    }
    fn updated(&self, _: &Update) {
        *self.updates.lock().unwrap() += 1;
    }
    async fn picture(&self, r: PictureRequest) -> Result<Vec<u8>, String> {
        self.pictures.lock().unwrap().push(r);
        Ok(vec![0xff, 0xd8, 0xff])
    }
}

fn reply(blocks: Value) -> BetaMessage {
    let calls = blocks
        .as_array()
        .unwrap()
        .iter()
        .any(|b| b["type"] == "tool_use");
    serde_json::from_value(json!({
        "id": "msg_1", "type": "message", "role": "assistant", "model": MODELS[0].id,
        "content": blocks, "stop_reason": if calls { "tool_use" } else { "end_turn" },
        "stop_sequence": null, "usage": { "input_tokens": 10, "output_tokens": 5 }
    }))
    .unwrap()
}
fn call(id: &str, name: &str, input: Value) -> Value {
    json!({ "type": "tool_use", "id": id, "name": name, "input": input })
}
fn say(text: &str) -> Value {
    json!({ "type": "text", "text": text })
}
fn walls() -> Value {
    json!({ "summary": "Walls", "operations": [
        { "type": "addWalls", "level": "Ground floor", "points": [[0,0],[4,0],[4,3],[0,3]], "closed": true, "kind": "exterior" }
    ]})
}

async fn send(
    c: &mut Conversation,
    mock: &MockHttpClient,
    app: &App,
    text: &str,
) -> Result<End, hds_agent::chat::Failure> {
    let (_tx, mut rx) = watch::channel(false);
    c.send(
        &mock.client(),
        app,
        MODELS[0].id,
        text,
        "Current floor: Ground floor.",
        &mut rx,
    )
    .await
}

#[tokio::test(flavor = "current_thread")]
async fn a_message_changes_the_design_and_looks_at_it() {
    let app = App::new();
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply(json!([
        { "type": "thinking", "thinking": "Drawing the walls", "signature": "sig" },
        say("I will draw a room."),
        call("t1", "apply_design", walls())
    ])));
    mock.push_message_stream(reply(json!([
        call("t2", "view_design", json!({ "view": "plan" })),
        call("t3", "view_design", json!({ "view": "interior" })),
        call("t4", "nonsense", json!({}))
    ])));
    mock.push_message_stream(reply(json!([say("Done: one room of 4 × 3 m.")])));
    let mut c = Conversation::default();
    assert_eq!(
        send(&mut c, &mock, &app, "Draw a room").await.unwrap(),
        End::Done
    );
    assert_eq!(app.walls(), 4);
    assert_eq!(*app.updates.lock().unwrap(), 1);
    assert_eq!(
        app.text(),
        "Drawing the walls|I will draw a room.|Done: one room of 4 × 3 m."
    );
    let pics = app.pictures.lock().unwrap().clone();
    assert_eq!(pics.len(), 1);
    assert_eq!(pics[0].view, PictureView::Plan);
    let events = app.events.lock().unwrap().clone();
    assert!(events.contains(&AgentEvent::ToolStart {
        id: "t1".into(),
        name: "apply_design".into()
    }));
    assert!(events.contains(&AgentEvent::ToolProgress {
        id: "t1".into(),
        count: 1
    }));
    assert!(events.contains(&AgentEvent::ToolEnd {
        id: "t1".into(),
        ok: true,
        title: "Walls".into()
    }));
    assert!(events
        .iter()
        .any(|e| matches!(e, AgentEvent::ToolEnd { id, ok: false, .. } if id == "t3")));

    // What went over the wire.
    let sent: Vec<Value> = mock.requests().iter().map(|r| r.json()).collect();
    assert_eq!(sent.len(), 3);
    let first = &sent[0];
    assert_eq!(first["model"], "claude-opus-5-6");
    assert_eq!(first["stream"], true);
    assert_eq!(first["output_config"]["effort"], "medium");
    assert_eq!(
        first["thinking"],
        json!({ "type": "adaptive", "display": "updates" })
    );
    assert_eq!(first["fallbacks"], "default");
    assert_eq!(first["cache_control"]["type"], "ephemeral");
    assert_eq!(first["tools"].as_array().unwrap().len(), 3);
    assert!(first["tools"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["eager_input_streaming"] == true));
    let beta = mock.requests()[0]
        .header("anthropic-beta")
        .unwrap()
        .to_string();
    assert!(beta.contains("server-side-fallback") && beta.contains("thinking-display-updates"));
    let about = first["messages"][0]["content"][0]["text"].as_str().unwrap();
    assert!(
        about.contains("Ground floor") && about.contains("Current floor"),
        "{about}"
    );
    // Append-only: each request starts with the messages of the one before.
    for w in sent.windows(2) {
        let (a, b) = (
            w[0]["messages"].as_array().unwrap(),
            w[1]["messages"].as_array().unwrap(),
        );
        assert_eq!(a[..], b[..a.len()]);
        assert_eq!(w[0]["system"], w[1]["system"]);
        assert_eq!(w[0]["tools"], w[1]["tools"]);
    }
    let last = sent[2]["messages"].as_array().unwrap();
    assert_eq!(last[1]["content"][0]["signature"], "sig");
    let results = last[4]["content"].as_array().unwrap();
    assert_eq!(results.len(), 3, "every call has its result");
    assert_eq!(
        results[0]["content"][0]["source"]["media_type"],
        "image/jpeg"
    );
    assert_eq!(results[1]["is_error"], true);
    assert_eq!(results[2]["is_error"], true);

    // Everything of the message is one undo step.
    let u = app.engine.lock().unwrap().undo().unwrap();
    assert!(u.snapshot.document.walls.is_empty() && !u.snapshot.can_undo);

    // The user changed the design (undo): Claude is told the new state.
    mock.push_message_stream(reply(json!([say("Yes.")])));
    send(&mut c, &mock, &app, "Is it gone?").await.unwrap();
    let r = mock.last_request().json();
    let m = r["messages"].as_array().unwrap();
    let about = m[m.len() - 1]["content"][0]["text"].as_str().unwrap();
    assert!(about.contains("was changed in the app"), "{about}");
    // Unchanged since: not repeated.
    mock.push_message_stream(reply(json!([say("Sure.")])));
    send(&mut c, &mock, &app, "Sure?").await.unwrap();
    let r = mock.last_request().json();
    let m = r["messages"].as_array().unwrap();
    let about = m[m.len() - 1]["content"][0]["text"].as_str().unwrap();
    assert!(!about.contains("Default finishes"), "{about}");
}

#[tokio::test(flavor = "current_thread")]
async fn a_message_without_an_answer_is_taken_back() {
    let app = App::new();
    let mock = MockHttpClient::new();
    mock.push_api_error(401, ErrorType::Authentication, "invalid x-api-key");
    let mut c = Conversation::default();
    let e = send(&mut c, &mock, &app, "Hello").await.unwrap_err();
    assert!(e.unsent && e.message.contains("API key"), "{e:?}");
    assert!(c.is_empty());
    // The next one works and brings the design along again.
    mock.push_message_stream(reply(json!([say("Hi.")])));
    send(&mut c, &mock, &app, "Hello").await.unwrap();
    let r = mock.last_request().json();
    assert_eq!(r["messages"].as_array().unwrap().len(), 1);
    assert!(r["messages"][0]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("The design now"));

    let mut refused = reply(json!([]));
    refused.stop_reason = Some(BetaStopReason::Refusal);
    mock.push_message_stream(refused);
    let e = send(&mut c, &mock, &app, "x").await.unwrap_err();
    assert!(e.unsent && e.message.contains("declined"), "{e:?}");
    mock.push_api_error(
        400,
        ErrorType::InvalidRequest,
        "Your credit balance is too low",
    );
    let e = send(&mut c, &mock, &app, "x").await.unwrap_err();
    assert!(e.message.contains("no credit left"), "{e:?}");

    let gone = App {
        closed: true,
        ..App::new()
    };
    assert!(send(&mut c, &mock, &gone, "x").await.unwrap_err().unsent);
}

#[tokio::test(flavor = "current_thread")]
async fn a_broken_stream_is_read_again_and_never_runs_half_a_tool() {
    let app = App::new();
    let mock = MockHttpClient::new();
    let start = json!({ "type": "message_start", "message": {
        "id": "m", "type": "message", "role": "assistant", "model": MODELS[0].id, "content": [],
        "stop_reason": null, "stop_sequence": null, "usage": { "input_tokens": 1, "output_tokens": 1 } } });
    let tool = json!({ "type": "content_block_start", "index": 0,
        "content_block": call("t0", "apply_design", json!({})) });
    let part = json!({ "type": "content_block_delta", "index": 0,
        "delta": { "type": "input_json_delta", "partial_json": "{\"summary\":\"W\",\"operations\":[{\"type\"" } });
    mock.push_events_then_error(
        [
            ("message_start", start),
            ("content_block_start", tool),
            ("content_block_delta", part),
        ],
        TransportError::io("reset"),
    );
    mock.push_message_stream(reply(json!([call("t1", "apply_design", walls())])));
    mock.push_message_stream(reply(json!([say("Done.")])));
    let mut c = Conversation::default();
    assert_eq!(send(&mut c, &mock, &app, "Draw").await.unwrap(), End::Done);
    assert_eq!(app.walls(), 4);
    assert!(app.events.lock().unwrap().contains(&AgentEvent::Restart));
}

#[tokio::test(flavor = "current_thread")]
async fn stop_ends_the_work_and_keeps_a_valid_history() {
    let (tx, mut rx) = watch::channel(false);
    let app = App {
        stop: Some(tx.clone()),
        ..App::new()
    };
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply(json!([
        call("t1", "apply_design", walls()),
        call("t2", "view_design", json!({ "view": "plan" }))
    ])));
    let mut c = Conversation::default();
    let end = c
        .send(&mock.client(), &app, MODELS[2].id, "Draw", "", &mut rx)
        .await
        .unwrap();
    assert_eq!(end, End::Stopped);
    assert_eq!(app.walls(), 4, "what was done stays");
    assert!(app.pictures.lock().unwrap().is_empty());
    // Haiku has neither progress notes nor server-side fallbacks.
    let r = mock.last_request().json();
    assert!(r.get("fallbacks").is_none() && r["thinking"].get("display").is_none());

    tx.send(false).unwrap();
    mock.push_message_stream(reply(json!([say("OK.")])));
    send(&mut c, &mock, &app, "Go on").await.unwrap();
    let r = mock.last_request().json();
    let m = r["messages"].as_array().unwrap();
    assert_eq!(m[2]["content"].as_array().unwrap().len(), 2);

    // Stopped while waiting for the answer: nothing was sent, as it were.
    let before = m.len() + 1;
    tx.send(true).unwrap();
    mock.push_stall();
    let end = c
        .send(&mock.client(), &app, MODELS[0].id, "And", "", &mut rx)
        .await
        .unwrap();
    assert_eq!(end, End::Stopped);
    let mock2 = MockHttpClient::new();
    mock2.push_message_stream(reply(json!([say("OK.")])));
    send(&mut c, &mock2, &app, "Again").await.unwrap();
    let r = mock2.last_request().json();
    assert_eq!(r["messages"].as_array().unwrap().len(), before + 1);
}

#[tokio::test(flavor = "current_thread")]
async fn what_a_declining_model_began_does_not_go_back() {
    let app = App::new();
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply(json!([
        { "type": "thinking", "thinking": "", "signature": "old" },
        call("t0", "apply_design", walls()),
        { "type": "fallback", "from": { "model": "claude-opus-5-6" }, "to": { "model": "claude-opus-4-8" },
          "trigger": { "type": "refusal", "category": null, "explanation": null } },
        say(""),
        say("Looking."),
        call("t1", "get_design", json!({}))
    ])));
    mock.push_message_stream(reply(json!([say("Done.")])));
    let mut c = Conversation::default();
    send(&mut c, &mock, &app, "Draw").await.unwrap();
    assert_eq!(app.walls(), 0, "the abandoned call does not run");
    let r = mock.last_request().json();
    let kinds: Vec<&str> = r["messages"][1]["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["type"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["fallback", "text", "tool_use"]);
    assert_eq!(
        r["messages"][2]["content"].as_array().unwrap().len(),
        1,
        "one result for one call"
    );
}
