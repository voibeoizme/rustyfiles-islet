//! Pipe protocol between the host/settings/tools process and the running island process (`rustyfiles-islet` or `islet-next`).
//!
//! One message per line (`rf_win::single_instance`), with parts separated by tabs.

use std::path::PathBuf;
use std::sync::RwLock;

pub const STANDALONE_APP: &str = "islet-next";

static PIPE_APP: RwLock<&'static str> = RwLock::new(STANDALONE_APP);

pub fn set_pipe_app(app: &'static str) {
    if let Ok(mut slot) = PIPE_APP.write() {
        *slot = app;
    }
}

pub fn pipe_app() -> &'static str {
    PIPE_APP.read().map_or(STANDALONE_APP, |s| *s)
}

/// What a message on the island's pipe asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Stop,
    Reload,
    Screenshot,
    Recording,
    /// Send these files: the island lists the devices for them.
    Share(Vec<PathBuf>),
    /// Open Tools with these files.
    Tools(Vec<PathBuf>),
    /// A job of the Tools page/window ended: the island shows a notice.
    ToolDone { title: String, result: Result<Vec<PathBuf>, String> },
    Nothing,
}

/// The line that tells the island a tool's job ended: `tool-done`, the title, `ok` and the files, or `failed` and why (tabs apart: a
/// path has none, and a reason has its tabs and line breaks made spaces).
pub fn tool_done_line(title: &str, result: &Result<Vec<PathBuf>, String>) -> String {
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
    let mut parts = vec!["tool-done".to_string(), clean(title)];
    match result {
        Ok(files) => {
            parts.push("ok".into());
            parts.extend(files.iter().map(|f| f.to_string_lossy().into_owned()));
        }
        Err(e) => {
            parts.push("failed".into());
            parts.push(clean(e));
        }
    }
    parts.join("\t")
}

/// Tells the running island a tool's job ended (blocks on the pipe briefly: call off the UI thread).
pub fn send_tool_done(title: &str, result: &Result<Vec<PathBuf>, String>) -> bool {
    rf_win::single_instance::send_to(pipe_app(), &tool_done_line(title, result))
}

/// The line that asks the island to send `paths` (tab-separated: no path has a tab).
pub fn share_line(paths: &[PathBuf]) -> String {
    std::iter::once("share".to_string()).chain(paths.iter().map(|p| p.to_string_lossy().into_owned())).collect::<Vec<_>>().join("\t")
}

/// The line that asks the island to open Tools with `paths`.
pub fn tools_line(paths: &[PathBuf]) -> String {
    std::iter::once("tools".to_string()).chain(paths.iter().map(|p| p.to_string_lossy().into_owned())).collect::<Vec<_>>().join("\t")
}

pub fn parse_command(line: &str) -> Command {
    let line = line.trim_end_matches(['\r', '\n']);
    if let Some(rest) = line.strip_prefix("tool-done\t") {
        let mut parts = rest.split('\t');
        let title = parts.next().unwrap_or_default().to_string();
        return match parts.next() {
            Some("ok") => Command::ToolDone { title, result: Ok(parts.filter(|p| !p.is_empty()).map(PathBuf::from).collect()) },
            Some("failed") => Command::ToolDone { title, result: Err(parts.collect::<Vec<_>>().join(" ")) },
            _ => Command::Nothing,
        };
    }
    if line == "tools" {
        return Command::Tools(Vec::new());
    }
    if let Some(rest) = line.strip_prefix("tools\t") {
        return Command::Tools(rest.split('\t').filter(|p| !p.is_empty()).map(PathBuf::from).collect());
    }
    if let Some(rest) = line.strip_prefix("share\t") {
        let paths: Vec<PathBuf> = rest.split('\t').filter(|p| !p.is_empty()).map(PathBuf::from).collect();
        return if paths.is_empty() { Command::Nothing } else { Command::Share(paths) };
    }
    match line.trim() {
        "stop" => Command::Stop,
        "reload" => Command::Reload,
        _ => Command::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_understood_and_unknown_ones_are_harmless() {
        assert_eq!(parse_command("stop\r\n"), Command::Stop);
        assert_eq!(parse_command(" reload"), Command::Reload);
        assert_eq!(parse_command("ping"), Command::Nothing);
        assert_eq!(parse_command("hello"), Command::Nothing);
        let paths = vec![PathBuf::from(r"C:\a b\x.txt"), PathBuf::from(r"D:\y")];
        assert_eq!(parse_command(&(share_line(&paths) + "\r\n")), Command::Share(paths.clone()));
        assert_eq!(parse_command(&(tools_line(&paths) + "\r\n")), Command::Tools(paths));
        assert_eq!(parse_command("tools"), Command::Tools(Vec::new()));
        assert_eq!(parse_command("share\t"), Command::Nothing);
    }

    #[test]
    fn a_tools_end_goes_to_the_island_and_back() {
        let files = vec![PathBuf::from(r"C:\out\a b.pdf"), PathBuf::from(r"C:\out\c.pdf")];
        let line = tool_done_line("Merge PDF", &Ok(files.clone()));
        assert_eq!(parse_command(&line), Command::ToolDone { title: "Merge PDF".into(), result: Ok(files) });
        let line = tool_done_line("Shrink\tpictures", &Err("no room\non the disk".into()));
        assert_eq!(parse_command(&line), Command::ToolDone { title: "Shrink pictures".into(), result: Err("no room on the disk".into()) });
        assert_eq!(parse_command("tool-done\tX\tmaybe"), Command::Nothing);
    }
}
