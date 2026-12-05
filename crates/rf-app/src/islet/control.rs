//! Starting and stopping Islet's island process from the main rustyfiles, made like the dock's (`dock/control.rs`).
//!
//! The island is its own process (`rustyfiles.exe --islet`), a single instance of the group "rustyfiles-islet". Its pipe carries one
//! word per line: `ping` (are you there?), `reload` (the settings file changed: read it again) and `stop` (go away). The main
//! rustyfiles starts it when Settings › Islet › "Show the island" goes on (and at its own start while the switch is on), tells it to
//! reload when an Islet setting changes, and stops it when the switch goes off or on "Exit". The island also reads the file itself
//! when told to reload, and ends when it finds the switch off there.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::settings::Settings;
use crate::islet::settings::IsletSettings;

/// The single-instance group of the island.
pub const APP: &str = "rustyfiles-islet";

/// The command-line argument of the island's process.
pub const ARG: &str = "--islet";

/// Whether `arg` (the first argument) starts the island's process.
pub fn is_arg(arg: Option<&str>) -> bool {
    arg == Some(ARG)
}

/// What a message on the island's pipe asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Stop,
    Reload,
    /// Send these files (rustyfiles' "Send file…" menu): the island lists the devices for them.
    Share(Vec<std::path::PathBuf>),
    /// Open the Tools window with these files (rustyfiles' "Islet tools…" menu).
    Tools(Vec<std::path::PathBuf>),
    /// A job of the Tools page in the main rustyfiles ended (its title, and the files it made or why it failed): the island says
    /// so, as it did when the tools were its own window, for a user who went on with something else meanwhile.
    ToolDone { title: String, result: Result<Vec<std::path::PathBuf>, String> },
    Nothing,
}

/// The line that tells the island a tool's job ended: `tool-done`, the title, `ok` and the files, or `failed` and why (tabs apart: a
/// path has none, and a reason has its tabs and line breaks made spaces).
pub fn tool_done_line(title: &str, result: &Result<Vec<std::path::PathBuf>, String>) -> String {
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

/// Tells the island a tool's job ended (blocks on the pipe for a moment: call it off the UI thread). False when no island answered.
pub fn tool_done(title: &str, result: &Result<Vec<std::path::PathBuf>, String>) -> bool {
    rf_win::single_instance::send_to(APP, &tool_done_line(title, result))
}

/// The line that asks the island to send `paths` (tab-separated: no path has a tab).
pub fn share_line(paths: &[std::path::PathBuf]) -> String {
    std::iter::once("share".to_string()).chain(paths.iter().map(|p| p.to_string_lossy().into_owned())).collect::<Vec<_>>().join("\t")
}

/// The line that asks the island to open the Tools window with `paths`.
pub fn tools_line(paths: &[std::path::PathBuf]) -> String {
    std::iter::once("tools".to_string()).chain(paths.iter().map(|p| p.to_string_lossy().into_owned())).collect::<Vec<_>>().join("\t")
}

pub fn parse_command(line: &str) -> Command {
    let line = line.trim_end_matches(['\r', '\n']);
    if let Some(rest) = line.strip_prefix("tool-done\t") {
        let mut parts = rest.split('\t');
        let title = parts.next().unwrap_or_default().to_string();
        return match parts.next() {
            Some("ok") => Command::ToolDone { title, result: Ok(parts.filter(|p| !p.is_empty()).map(std::path::PathBuf::from).collect()) },
            Some("failed") => Command::ToolDone { title, result: Err(parts.collect::<Vec<_>>().join(" ")) },
            _ => Command::Nothing,
        };
    }
    if line == "tools" {
        return Command::Tools(Vec::new());
    }
    if let Some(rest) = line.strip_prefix("tools\t") {
        return Command::Tools(rest.split('\t').filter(|p| !p.is_empty()).map(std::path::PathBuf::from).collect());
    }
    if let Some(rest) = line.strip_prefix("share\t") {
        let paths: Vec<std::path::PathBuf> = rest.split('\t').filter(|p| !p.is_empty()).map(std::path::PathBuf::from).collect();
        return if paths.is_empty() { Command::Nothing } else { Command::Share(paths) };
    }
    match line.trim() {
        "stop" => Command::Stop,
        "reload" => Command::Reload,
        _ => Command::Nothing,
    }
}

/// Asks the island to send `paths` (it shows the devices). False when no island answered.
pub fn share(paths: &[std::path::PathBuf]) -> bool {
    rf_win::single_instance::send_to(APP, &share_line(paths))
}

/// Asks the island to open the Tools window with `paths`. False when no island answered.
pub fn tools(paths: &[std::path::PathBuf]) -> bool {
    rf_win::single_instance::send_to(APP, &tools_line(paths))
}

/// What the main rustyfiles does about the island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Start,
    Stop,
    Reload,
    Nothing,
}

pub fn plan(wanted: bool, running: bool) -> Step {
    match (wanted, running) {
        (true, false) => Step::Start,
        (true, true) => Step::Reload,
        (false, true) => Step::Stop,
        (false, false) => Step::Nothing,
    }
}

/// `RUSTYFILES_NO_DOCK=1` (automated runs, a test copy) keeps the island away too.
fn disabled_by_environment() -> bool {
    std::env::var_os("RUSTYFILES_NO_DOCK").is_some_and(|v| !v.is_empty() && v != "0")
}

/// The sign an island announces while it runs (`single_instance::announce`): its Islet version and which rustyfiles.exe it is. A
/// running island without this build's sign is another build's (say 0.4.0 still up after 0.5.0 was unpacked): it is replaced.
pub fn build_sign() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string().to_lowercase()).unwrap_or_default();
    format!("{APP}-{}-{:08x}", super::VERSION, fnv1a(&exe))
}

fn fnv1a(s: &str) -> u32 {
    s.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// Whether the island running is this build's.
fn running_is_ours() -> bool {
    rf_win::single_instance::is_announced(&build_sign())
}

/// Whether an island answers on its pipe right now.
pub fn is_running() -> bool {
    rf_win::single_instance::send_to(APP, "ping")
}

fn start_process() -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    let exe = std::env::current_exe()?;
    std::process::Command::new(exe)
        .arg(ARG)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(|_| ())
}

static BUSY: Mutex<()> = Mutex::new(());

/// When this process last started an island, and which Islet settings it was last told about.
struct Told {
    started: Option<Instant>,
    seen: Option<IsletSettings>,
}

static TOLD: Mutex<Told> = Mutex::new(Told { started: None, seen: None });

/// A started island has no pipe for a moment.
const STARTING: Duration = Duration::from_secs(8);

fn may_still_be_starting(started: Option<Instant>, now: Instant) -> bool {
    started.is_some_and(|t| now.saturating_duration_since(t) < STARTING)
}

fn wait_until_running(started: Option<Instant>) -> bool {
    while may_still_be_starting(started, Instant::now()) {
        if is_running() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    is_running()
}

/// Brings the island in line with the settings (after they were saved). Blocks briefly: call it off the UI thread.
pub fn sync_process(s: &Settings) {
    if crate::background::side_process() || disabled_by_environment() {
        return;
    }
    let _one_at_a_time = BUSY.lock().unwrap_or_else(|p| p.into_inner());
    WANTED.store(s.islet.enabled, std::sync::atomic::Ordering::Relaxed);
    let mut running = is_running();
    if !running {
        let started = TOLD.lock().unwrap_or_else(|p| p.into_inner()).started;
        if may_still_be_starting(started, Instant::now()) {
            running = wait_until_running(started);
        }
    }
    match plan(s.islet.enabled, running) {
        Step::Start => match start_process() {
            Ok(()) => {
                log::info!("islet: started");
                let mut told = TOLD.lock().unwrap_or_else(|p| p.into_inner());
                told.started = Some(Instant::now());
                told.seen = Some(s.islet.clone());
            }
            Err(e) => log::warn!("islet: cannot start: {e}"),
        },
        Step::Stop => {
            if !tell_to_stop() {
                log::warn!("islet: could not be told to stop; it stops when it reads the settings");
            }
            let mut told = TOLD.lock().unwrap_or_else(|p| p.into_inner());
            told.started = None;
            told.seen = None;
        }
        Step::Reload if !running_is_ours() && !may_still_be_starting(TOLD.lock().unwrap_or_else(|p| p.into_inner()).started, Instant::now()) => {
            // another build's island: stopped, and this build's started in its place
            log::info!("islet: the island running is another build's; replacing it");
            tell_to_stop();
            let until = Instant::now() + Duration::from_secs(4);
            while is_running() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(100));
            }
            match start_process() {
                Ok(()) => {
                    let mut told = TOLD.lock().unwrap_or_else(|p| p.into_inner());
                    told.started = Some(Instant::now());
                    told.seen = Some(s.islet.clone());
                }
                Err(e) => log::warn!("islet: cannot start: {e}"),
            }
        }
        Step::Reload => {
            let mut told = TOLD.lock().unwrap_or_else(|p| p.into_inner());
            // the island acts on its own table and on the HyperGlass look (shared with the dock)
            if told.seen.as_ref() != Some(&s.islet) || LOOK.lock().map(|l| *l != look_of(s)).unwrap_or(true) {
                told.seen = Some(s.islet.clone());
                if let Ok(mut l) = LOOK.lock() {
                    *l = look_of(s);
                }
                let _ = rf_win::single_instance::send_to(APP, "reload");
            }
        }
        Step::Nothing => {}
    }
}

/// The glass's look sliders, last told.
static LOOK: Mutex<[u8; 4]> = Mutex::new([0; 4]);

fn look_of(s: &Settings) -> [u8; 4] {
    [s.hg_frost, s.hg_tint, s.hg_refraction, s.hg_saturation]
}

fn tell_to_stop() -> bool {
    for _ in 0..20 {
        if rf_win::single_instance::send_to(APP, "stop") {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
        if !is_running() {
            return false;
        }
    }
    false
}

/// "Exit" in the tray: the island is told to end, without waiting.
pub fn stop_now() -> bool {
    if crate::background::side_process() || disabled_by_environment() || !is_running() {
        return false;
    }
    rf_win::single_instance::send_to(APP, "stop")
}

/// The switch, as last brought in line (`sync_process`).
static WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// At most this many restarts of an island that ended by itself, in [`RESTART_WINDOW`] (an island that ends at every start is left
/// alone after that, until the switch is turned off and on).
const RESTARTS: usize = 3;
const RESTART_WINDOW: Duration = Duration::from_secs(120);

/// Whether an island that ended by itself may be started again now, given the restarts before (and keeps this one).
pub fn may_restart(before: &mut Vec<Instant>, now: Instant) -> bool {
    before.retain(|t| now.saturating_duration_since(*t) < RESTART_WINDOW);
    if before.len() >= RESTARTS {
        return false;
    }
    before.push(now);
    true
}

/// At the start of the main rustyfiles: starts the island when the switch is on (off the UI thread), and starts it again if it ends
/// by itself while the switch is on (a crash: the user no longer turns the switch off and on to get it back).
pub fn start_if_wanted(s: &Settings) {
    if crate::background::side_process() || disabled_by_environment() {
        return;
    }
    WANTED.store(s.islet.enabled, std::sync::atomic::Ordering::Relaxed);
    let s = s.clone();
    std::thread::Builder::new()
        .name("islet-watch".into())
        .spawn(move || {
            if s.islet.enabled {
                sync_process(&s);
            }
            let mut restarts = Vec::new();
            loop {
                std::thread::sleep(Duration::from_secs(3));
                if !WANTED.load(std::sync::atomic::Ordering::Relaxed) {
                    continue;
                }
                let _one_at_a_time = BUSY.lock().unwrap_or_else(|p| p.into_inner());
                let started = TOLD.lock().unwrap_or_else(|p| p.into_inner()).started;
                if !WANTED.load(std::sync::atomic::Ordering::Relaxed) || is_running() || may_still_be_starting(started, Instant::now()) {
                    continue;
                }
                if !may_restart(&mut restarts, Instant::now()) {
                    continue;
                }
                log::warn!("islet: the island ended by itself; starting it again");
                match start_process() {
                    Ok(()) => TOLD.lock().unwrap_or_else(|p| p.into_inner()).started = Some(Instant::now()),
                    Err(e) => log::warn!("islet: cannot start: {e}"),
                }
            }
        })
        .ok();
}

/// Takes the island's single-instance place. `None`: an island is already running and this process should end.
pub fn acquire() -> Option<(rf_win::single_instance::InstanceGuard, futures::channel::mpsc::UnboundedReceiver<String>)> {
    match rf_win::single_instance::acquire_app(APP, "hello") {
        rf_win::single_instance::Role::Forwarded => None,
        rf_win::single_instance::Role::Primary(guard) => {
            let (tx, rx) = futures::channel::mpsc::unbounded::<String>();
            rf_win::single_instance::serve_app(APP, move |m| {
                let _ = tx.unbounded_send(m);
            });
            Some((guard, rx))
        }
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
        let paths = vec![std::path::PathBuf::from(r"C:\a b\x.txt"), std::path::PathBuf::from(r"D:\y")];
        assert_eq!(parse_command(&(share_line(&paths) + "\r\n")), Command::Share(paths.clone()));
        assert_eq!(parse_command(&(tools_line(&paths) + "\r\n")), Command::Tools(paths));
        assert_eq!(parse_command("tools"), Command::Tools(Vec::new()));
        assert_eq!(parse_command("share\t"), Command::Nothing);
    }

    #[test]
    fn a_crashing_island_is_restarted_only_a_few_times() {
        let t0 = Instant::now();
        let mut v = Vec::new();
        assert!(may_restart(&mut v, t0));
        assert!(may_restart(&mut v, t0 + Duration::from_secs(5)));
        assert!(may_restart(&mut v, t0 + Duration::from_secs(10)));
        assert!(!may_restart(&mut v, t0 + Duration::from_secs(15)), "a fourth time in two minutes: left alone");
        assert!(may_restart(&mut v, t0 + Duration::from_secs(200)), "later again");
    }

    #[test]
    fn the_switch_decides() {
        assert_eq!(plan(true, false), Step::Start);
        assert_eq!(plan(true, true), Step::Reload);
        assert_eq!(plan(false, true), Step::Stop);
        assert_eq!(plan(false, false), Step::Nothing);
    }

    #[test]
    fn the_build_sign_names_the_version() {
        assert!(build_sign().starts_with(&format!("rustyfiles-islet-{}-", super::super::VERSION)));
        assert_eq!(fnv1a(""), 0x811C_9DC5);
    }

    #[test]
    fn only_its_own_argument_starts_the_island() {
        assert!(is_arg(Some("--islet")));
        assert!(!is_arg(Some("--dock")) && !is_arg(None));
    }
}

#[cfg(test)]
mod tool_done_tests {
    use super::{Command, parse_command, tool_done_line};
    use std::path::PathBuf;

    #[test]
    fn a_tools_end_goes_to_the_island_and_back() {
        let files = vec![PathBuf::from(r"C:\out\a b.pdf"), PathBuf::from(r"C:\out\c.pdf")];
        let line = tool_done_line("Merge PDF", &Ok(files.clone()));
        assert_eq!(parse_command(&line), Command::ToolDone { title: "Merge PDF".into(), result: Ok(files) });
        // a reason with tabs and line breaks comes back on one line
        let line = tool_done_line("Shrink\tpictures", &Err("no room\non the disk".into()));
        assert_eq!(parse_command(&line), Command::ToolDone { title: "Shrink pictures".into(), result: Err("no room on the disk".into()) });
        assert_eq!(parse_command("tool-done\tX\tmaybe"), Command::Nothing);
    }
}
