//! What Claude can do with the design, whichever way it is connected: in the
//! app's own chat ([`crate::chat`]) or from Claude Code ([`crate::mcp`]).
use hds_building::Engine;
use hds_core::LevelId;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::chat::{Host, PictureRequest, PictureView};
use crate::refs::{resolve, Names};
use crate::{ops, summary};

pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: fn() -> Value,
}

pub const SPECS: &[ToolSpec] = &[
    ToolSpec {
        name: "apply_design",
        description: "Change the design with a list of operations, run in order. Operations that fail change nothing and are reported; the others are kept. Returns the ids of what was created, the rooms, and the problems found in the design.",
        schema: || {
            json!({
                "type": "object",
                "properties": {
                    "summary": {
                        "type": "string",
                        "description": "What these operations do, for the user, in their language and in a few words: \"Walls and rooms of the ground floor\"."
                    },
                    "operations": {
                        "type": "array",
                        "description": "Operations as described under \"apply_design operations\" and \"Commands\".",
                        "items": {
                            "type": "object",
                            "properties": { "type": { "type": "string" } },
                            "required": ["type"]
                        }
                    }
                },
                "required": ["summary", "operations"]
            })
        },
    },
    ToolSpec {
        name: "get_design",
        description: "The design as text: floors, walls, doors and windows, rooms, furniture, stairs, roofs and the rest, with ids, positions and sizes, and the problems found. The state at the start of a message comes with that message; use this when you need ids or positions after changes.",
        schema: || {
            json!({
                "type": "object",
                "properties": {
                    "level": { "type": "string", "description": "Only this floor (id or name)." }
                }
            })
        },
    },
    ToolSpec {
        name: "view_design",
        description: "A picture of the design. \"plan\" is the floor plan of a floor; \"front\", \"back\", \"left\" and \"right\" are the outside from that side; \"aerial\" is the whole house from above at the front right; \"cutaway\" is a floor from above without roof and ceiling; \"interior\" looks from one point to another at eye height.",
        schema: || {
            json!({
                "type": "object",
                "properties": {
                    "view": { "type": "string", "enum": ["plan", "front", "back", "left", "right", "aerial", "cutaway", "interior"] },
                    "level": { "type": "string", "description": "Floor for plan, cutaway and interior (id or name); the lowest floor when left out." },
                    "from": { "type": "array", "items": { "type": "number" }, "description": "interior: where to stand, [x, y]. Stay 0.4 m away from walls and furniture." },
                    "to": { "type": "array", "items": { "type": "number" }, "description": "interior: point to look at, [x, y]." }
                },
                "required": ["view"]
            })
        },
    },
];

pub enum Content {
    Text(String),
    Jpeg(Vec<u8>),
}

pub struct Done {
    /// The answer for Claude, or what went wrong.
    pub result: Result<Content, String>,
    /// What was done, for the user.
    pub title: String,
}

impl Done {
    pub fn failed(message: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            result: Err(message.into()),
            title: title.into(),
        }
    }
}

#[derive(Default)]
pub struct Toolbox {
    /// Revision of the design Claude knows about.
    pub(crate) seen: Option<u64>,
    /// Undo group of the current message.
    group: u64,
}

impl Toolbox {
    /// What follows belongs to a new message of the user: a new undo step.
    pub fn next_message(&mut self) {
        self.group = self.group.wrapping_add(1);
    }

    /// Another project is open: Claude knows nothing about it.
    pub fn forget(&mut self) {
        self.seen = None;
        self.next_message();
    }

    pub async fn run<H: Host>(&mut self, host: &H, name: &str, input: &Value) -> Done {
        match name {
            "apply_design" => self.apply(host, input),
            "get_design" => self.look_up(host, input),
            "view_design" => view(host, input).await,
            other => Done::failed(format!("There is no tool called {other}."), "Unknown tool"),
        }
    }

    fn apply<H: Host>(&mut self, host: &H, input: &Value) -> Done {
        #[derive(Deserialize)]
        struct Input {
            summary: String,
            operations: Vec<Value>,
        }
        let input = match Input::deserialize(input) {
            Ok(i) => i,
            Err(e) => return Done::failed(format!("Invalid input: {e}"), "Change failed"),
        };
        // The undo step is named after what was asked for first.
        let label = format!("Claude: {}", clip(&input.summary, 60));
        let title = clip(&input.summary, 80);
        let group = self.group;
        let done = host.engine(|e| {
            let before = e.revision();
            let o = ops::apply(e, &label, group, &input.operations);
            if let Some(u) = &o.update {
                host.updated(u);
            }
            (o.done, o.failed, o.report, before, e.revision())
        });
        let (done, failed, mut report, before, revision) = match done {
            Err(e) => return Done::failed(e, title),
            Ok(d) => d,
        };
        if self.seen == Some(before) {
            self.seen = Some(revision);
        } else if self.seen.take().is_some() {
            report.push_str(
                "\nThe user also changed the design while you were working. Call get_design before you go on.",
            );
        }
        if done == 0 {
            return Done::failed(report, title);
        }
        Done {
            result: Ok(Content::Text(report)),
            title: if failed > 0 {
                format!("{title} ({failed} of {} not possible)", done + failed)
            } else {
                title
            },
        }
    }

    fn look_up<H: Host>(&mut self, host: &H, input: &Value) -> Done {
        let r = host.engine(|e| {
            let level = level_arg(e, input)?;
            Ok::<_, String>((summary::design(e, level), e.revision(), level.is_none()))
        });
        let result = r.and_then(|r| r).map(|(text, revision, all)| {
            if all {
                self.seen = Some(revision);
            }
            Content::Text(text)
        });
        Done {
            result,
            title: "Looked at the design data".into(),
        }
    }
}

fn level_arg(e: &Engine, input: &Value) -> Result<Option<LevelId>, String> {
    match input.get("level").and_then(Value::as_str) {
        None => Ok(None),
        Some(s) => resolve(e.document(), &Names::new(), true, s).map(|id| Some(LevelId(id))),
    }
}

async fn view<H: Host>(host: &H, input: &Value) -> Done {
    #[derive(Deserialize)]
    struct Input {
        view: PictureView,
        from: Option<[f64; 2]>,
        to: Option<[f64; 2]>,
    }
    let given = match Input::deserialize(input) {
        Ok(i) => i,
        Err(e) => return Done::failed(format!("Invalid input: {e}"), "Looked at the design"),
    };
    let title = match given.view {
        PictureView::Plan => "Looked at the floor plan",
        PictureView::Interior => "Looked inside",
        PictureView::Cutaway => "Looked into the house from above",
        _ => "Looked at the outside",
    };
    let level = host.engine(|e| {
        let l = level_arg(e, input)?;
        Ok::<_, String>(l.unwrap_or(e.document().levels[0].id))
    });
    let level = match level.and_then(|r| r) {
        Ok(l) => l,
        Err(e) => return Done::failed(e, title),
    };
    if given.view == PictureView::Interior && (given.from.is_none() || given.to.is_none()) {
        return Done::failed("\"interior\" needs \"from\" and \"to\".", title);
    }
    let request = PictureRequest {
        view: given.view,
        level,
        from: given.from,
        to: given.to,
    };
    Done {
        result: host
            .picture(request)
            .await
            .map(Content::Jpeg)
            .map_err(|e| format!("The picture could not be made: {e}")),
        title: title.into(),
    }
}

fn clip(s: &str, max: usize) -> String {
    let s = s.trim().trim_end_matches('.');
    if s.chars().count() <= max {
        s.into()
    } else {
        let cut: String = s.chars().take(max - 1).collect();
        format!("{}…", cut.trim_end())
    }
}
