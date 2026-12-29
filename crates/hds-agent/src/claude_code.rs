//! The user's own Claude Code, run in the app's panel: how it is started so
//! that it knows the app, and what it is told with every message.
//!
//! The program is the one the user installed, unchanged. Signing in is
//! between the user and that program; the app never sees an account.
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::chat::Host;
use crate::mcp;
use crate::tools::Toolbox;

/// Environment variable with the token of the app's local server.
pub const TOKEN: &str = "HOME_DESIGN_STUDIO_TOKEN";

const PROGRAM: &str = if cfg!(windows) {
    "claude.exe"
} else {
    "claude"
};

/// Find Claude Code: on the search path, where its installers put it, or
/// inside its editor extension (the newest one).
pub fn find(home: &Path, search_path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = search_path
        .map(|p| std::env::split_paths(p).collect())
        .unwrap_or_default();
    // Apps started from the desktop do not get the search path of a terminal.
    for d in [
        ".local/bin",
        ".claude/local",
        ".bun/bin",
        ".volta/bin",
        ".npm-global/bin",
    ] {
        dirs.push(home.join(d));
    }
    if cfg!(unix) {
        dirs.push("/opt/homebrew/bin".into());
        dirs.push("/usr/local/bin".into());
    }
    let installed = dirs
        .into_iter()
        .filter(|d| d.is_absolute())
        .map(|d| d.join(PROGRAM))
        .find(|p| p.is_file());
    installed.or_else(|| {
        [
            ".antigravity-ide",
            ".antigravity",
            ".vscode",
            ".cursor",
            ".windsurf",
        ]
        .iter()
        .filter_map(|d| std::fs::read_dir(home.join(d).join("extensions")).ok())
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let version: Vec<u32> = name
                .strip_prefix("anthropic.claude-code-")?
                .split(['.', '-'])
                .map_while(|n| n.parse().ok())
                .collect();
            let program = e.path().join("resources/native-binary").join(PROGRAM);
            program.is_file().then_some((version, program))
        })
        .max()
        .map(|(_, p)| p)
    })
}

/// Command line for a session with the design tools. `url` is the app's
/// server, `instructions` a file with [`crate::prompt::claude_code`].
pub fn arguments(server: &str, instructions: &Path) -> Vec<String> {
    let bearer = |var: &str| json!({ "Authorization": format!("Bearer {var}") });
    let servers = json!({ "mcpServers": { mcp::NAME: {
        "type": "http",
        "url": format!("{server}/mcp"),
        "headers": bearer(&format!("${{{TOKEN}}}")),
        "alwaysLoad": true
    }}});
    let hook = json!([{ "hooks": [{
        "type": "http",
        "url": format!("{server}/hook"),
        "headers": bearer(&format!("${TOKEN}")),
        "allowedEnvVars": [TOKEN],
        "timeout": 10
    }]}]);
    let settings = json!({ "hooks": { "UserPromptSubmit": hook, "PreCompact": hook } });
    let design: Vec<String> = crate::tools::SPECS
        .iter()
        .map(|t| format!("mcp__{}__{}", mcp::NAME, t.name))
        .collect();
    vec![
        "--mcp-config".into(),
        servers.to_string(),
        "--strict-mcp-config".into(),
        "--settings".into(),
        settings.to_string(),
        "--append-system-prompt-file".into(),
        instructions.to_string_lossy().into_owned(),
        // Designing needs no commands and no file changes. Reading a photo
        // or a sketch, and the web, stay possible; Claude Code asks first.
        "--tools".into(),
        "Read,WebSearch,WebFetch,AskUserQuestion".into(),
        // Changes to the design need no question each: they can be undone.
        "--allowedTools".into(),
        design.join(","),
    ]
}

/// What the app remembers about one running Claude Code.
#[derive(Default)]
pub struct Session {
    pub tools: Toolbox,
    conversation: Option<String>,
}

impl Session {
    /// Claude Code reports a message of the user, or that it is about to
    /// shorten the conversation. The answer goes along with the message.
    pub fn hook<H: Host>(&mut self, host: &H, context: &str, event: &Value) -> Option<Value> {
        let id = event["session_id"].as_str().map(String::from);
        if id != self.conversation {
            // A new or an older conversation, which saw another state.
            self.conversation = id;
            self.tools.forget();
        }
        match event["hook_event_name"].as_str()? {
            "PreCompact" => {
                self.tools.forget();
                None
            }
            "UserPromptSubmit" => {
                self.tools.next_message();
                let design = match host.engine(|e| e.revision()) {
                    Ok(r) if self.tools.seen == Some(r) => "The design is as you last saw it.",
                    _ if self.tools.seen.is_some() => {
                        "The design was changed in the app since your last look. Call get_design before you change or judge it."
                    }
                    _ => "You have not seen the open design yet. Call get_design before you change or judge it.",
                };
                Some(json!({ "hookSpecificOutput": {
                    "hookEventName": "UserPromptSubmit",
                    "additionalContext": format!("<app_state>\n{design}\n{context}</app_state>")
                }}))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(dir: &Path) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let p = dir.join(PROGRAM);
        std::fs::write(&p, "").unwrap();
        p
    }

    #[test]
    fn an_installed_program_comes_before_the_newest_editor_extension() {
        let home = std::env::temp_dir().join(format!("hds-claude-{}", std::process::id()));
        let ext = |v: &str| {
            home.join(format!(
                ".vscode/extensions/anthropic.claude-code-{v}/resources/native-binary"
            ))
        };
        program(&ext("2.1.99-darwin-arm64"));
        let newest = program(&ext("2.1.358-darwin-arm64"));
        // A real installation on this computer may come first.
        if !["/opt/homebrew/bin/claude", "/usr/local/bin/claude"]
            .iter()
            .any(|p| Path::new(p).is_file())
        {
            assert_eq!(find(&home, None), Some(newest));
        }
        let installed = program(&home.join(".local/bin"));
        assert_eq!(find(&home, None), Some(installed));
        let on_path = program(&home.join("bin"));
        assert_eq!(
            find(&home, Some(home.join("bin").as_os_str())),
            Some(on_path)
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn the_command_line_holds_no_token_and_allows_only_the_design_tools() {
        let a = arguments("http://127.0.0.1:1234", Path::new("/tmp/x.md"));
        let after = |k: &str| &a[a.iter().position(|x| x == k).unwrap() + 1];
        let servers: Value = serde_json::from_str(after("--mcp-config")).unwrap();
        let server = &servers["mcpServers"]["home-design"];
        assert_eq!(server["url"], "http://127.0.0.1:1234/mcp");
        assert_eq!(
            server["headers"]["Authorization"],
            "Bearer ${HOME_DESIGN_STUDIO_TOKEN}"
        );
        assert_eq!(
            after("--allowedTools"),
            "mcp__home-design__apply_design,mcp__home-design__get_design,mcp__home-design__view_design"
        );
        let settings: Value = serde_json::from_str(after("--settings")).unwrap();
        assert!(settings["hooks"]["UserPromptSubmit"][0]["hooks"][0]["url"]
            .as_str()
            .unwrap()
            .ends_with("/hook"));
    }
}
