//! The Claude design agent.
//!
//! Claude works on the design through the same typed commands as the user
//! interface, so everything it does is validated by the engine, shows up in
//! 2D and 3D at once and can be undone.
//!
//! - [`refs`]: short element ids (`w-1a2b3c4d`) used in the conversation.
//! - [`ops`]: runs a list of operations as one undo step and reports back.
//! - [`summary`]: the design as text, and problems worth fixing.
//! - [`prompt`]: instructions and the command reference (generated from the
//!   Rust types, so it cannot go stale).
//! - [`tools`]: what Claude can do, however it is connected.
//! - [`chat`]: the conversation with the Claude API and the tool loop.
//! - [`mcp`]: the tools for Claude Code, over the Model Context Protocol.
//! - [`claude_code`]: how the user's Claude Code is started in the app.
pub mod chat;
pub mod claude_code;
pub mod mcp;
pub mod ops;
pub mod prompt;
pub mod refs;
pub mod summary;
pub mod tools;

pub use anthropic::{Client, ClientBuilder};
pub use chat::{
    AgentEvent, Conversation, End, Host, ModelChoice, PictureRequest, PictureView, MODELS,
};

/// Whether this computer has an Anthropic sign-in outside the app: an API
/// key in the environment, or a profile made by `ant auth login`.
pub fn has_environment_sign_in() -> bool {
    use anthropic::credentials::profiles::ConfigDir;
    let set = |k: &str| std::env::var(k).is_ok_and(|v| !v.trim().is_empty());
    if set("ANTHROPIC_API_KEY") || set("ANTHROPIC_AUTH_TOKEN") {
        return true;
    }
    let Ok(dir) = ConfigDir::from_env() else {
        return false;
    };
    let name = std::env::var("ANTHROPIC_PROFILE")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| dir.active_profile().ok());
    name.is_some_and(|n| dir.load(&n).is_ok())
}
