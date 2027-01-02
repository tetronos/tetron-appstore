//! What the Store does with an app or a link. Inside tetron-wm (it sets
//! `TETRON_WM_SESSION` for its apps) installs, launches and browsers open in
//! tetron-wm windows through `tetron-wm msg`; elsewhere they run in this
//! terminal and the Store comes back when they end. Copy sets the clipboard
//! with OSC 52, which tetron-wm records and passes on to the real terminal.

use base64::Engine;
use std::process::Command;
use tetron_catalog::CatalogApp;

/// Terminal web browsers that open a URL given as their argument, first wins.
pub const WEB_BROWSERS: [&str; 6] = tetron_catalog::WEB_BROWSERS;

/// Whether this Store runs inside a tetron-wm window.
pub fn in_tetron_wm() -> bool {
    std::env::var_os("TETRON_WM_SESSION").is_some_and(|v| !v.is_empty()) && tetron_catalog::is_installed("tetron-wm")
}

/// The first installed terminal web browser.
pub fn browser() -> Option<&'static str> {
    WEB_BROWSERS.into_iter().find(|b| tetron_catalog::is_installed(b))
}

/// The JSON of a tetron-wm `Launch` message: a window called `name` running
/// `command args`; `cwd_prompt` asks for a working folder first (agents).
pub fn launch_msg(name: &str, command: &str, args: &[String], cwd_prompt: bool) -> String {
    serde_json::json!({ "Launch": { "name": name, "command": command, "args": args, "cwd_prompt": cwd_prompt } }).to_string()
}

fn tetron_wm_launch(name: &str, command: &str, args: &[String], cwd_prompt: bool) -> Result<(), String> {
    let st = Command::new("tetron-wm").args(["msg", &launch_msg(name, command, args, cwd_prompt)]).status();
    match st {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("tetron-wm msg failed ({s})")),
        Err(e) => Err(format!("tetron-wm msg: {e}")),
    }
}

/// `script` with `$TETRON_APPSTORE` set to this program, so its release
/// branch runs this Store's own installer, not another tetron-appstore on PATH.
pub fn with_self(script: &str) -> String {
    match std::env::current_exe() {
        Ok(p) => format!("TETRON_APPSTORE={}; {script}", sh_quote(&p.to_string_lossy())),
        Err(_) => script.to_string(),
    }
}

/// The install script for running in this terminal: the shared install
/// command, ending with a prompt to return to the Store instead of a shell.
pub fn install_script_here(app: &CatalogApp) -> String {
    with_self(&tetron_catalog::install::install_command(app)).replace(
        "exec \"$SHELL\"",
        "printf '\\nPress Enter to return to the Store '; read _",
    )
}

/// What [`run_here`] needs: leave the Store's screen, run, come back.
pub trait Suspend {
    fn suspend(&mut self);
    fn resume(&mut self);
}

fn run_here(t: &mut impl Suspend, command: &str, args: &[String]) -> Result<(), String> {
    t.suspend();
    let r = Command::new(command).args(args).status();
    t.resume();
    r.map(|_| ()).map_err(|e| format!("{command}: {e}"))
}

/// Install `app` (or launch it when installed). Returns the status line.
pub fn activate(t: &mut impl Suspend, app: &CatalogApp) -> String {
    let installed = tetron_catalog::app_installed(app);
    if installed && !app.launchable() {
        return format!("{} is installed", app.name);
    }
    let inside = in_tetron_wm();
    let r = match (installed, inside) {
        (false, true) => {
            let script = format!(
                "{}; echo; echo '── install finished — close this window (x) to refresh ──'; exec \"$SHELL\"",
                with_self(&tetron_catalog::install::install_command(app))
            );
            tetron_wm_launch(&format!("install: {}", app.name), "sh", &["-lc".into(), script], false)
        }
        (false, false) => {
            let r = run_here(t, "sh", &["-lc".into(), install_script_here(app)]);
            tetron_catalog::refresh_installed();
            r
        }
        (true, true) => {
            let cwd = tetron_catalog::recipe(&app.name).is_some_and(|r| r.requires_cwd) || app.category == "AI";
            tetron_wm_launch(&app.name, &app.bin, &[], cwd)
        }
        (true, false) if app.cli => {
            let script = format!("{} --help; printf '\\nPress Enter to return to the Store '; read _", sh_quote(&app.bin));
            // Not a login shell: that resets the PATH main set.
            run_here(t, "sh", &["-c".into(), script])
        }
        (true, false) if app.needs_root => run_here(t, "sh", &["-c".into(), tetron_catalog::root_script(&app.name, &app.bin, &[])]),
        (true, false) => run_here(t, &app.bin, &[]),
    };
    match (r, installed) {
        (Ok(()), false) if inside => format!("Installing {} in a new window", app.name),
        (Ok(()), false) if tetron_catalog::app_installed(app) => format!("{} installed", app.name),
        (Ok(()), false) => format!("{} is not installed yet", app.name),
        (Ok(()), true) => String::new(),
        (Err(e), _) => e,
    }
}

/// The shell line that installs or removes collection `name` with this
/// program's own `collection` command (ASSTO-003), as Settings does.
pub fn collection_script(exe: &str, install: bool, name: &str) -> String {
    format!("{} collection {} {}", sh_quote(exe), if install { "install" } else { "remove" }, sh_quote(name))
}

/// Install or remove collection `name`. Returns the status line.
pub fn collection(t: &mut impl Suspend, install: bool, name: &str) -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "tetron-appstore".into());
    let cmd = collection_script(&exe, install, name);
    let verb = if install { "install" } else { "remove" };
    let r = if in_tetron_wm() {
        let script = format!("{cmd}; echo; echo '── finished — close this window (x) ──'; exec \"$SHELL\"");
        tetron_wm_launch(&format!("collection: {verb} {name}"), "sh", &["-lc".into(), script], false).map(|_| format!("Collection {name}: {verb} in a new window"))
    } else {
        let script = format!("{cmd}; printf '\\nPress Enter to return to the Store '; read _");
        let r = run_here(t, "sh", &["-lc".into(), script]).map(|_| format!("Collection {name}: {verb} finished"));
        tetron_catalog::refresh_installed();
        r
    };
    r.unwrap_or_else(|e| e)
}

/// Open `url` in the first installed terminal browser.
pub fn open(t: &mut impl Suspend, label: &str, url: &str) -> String {
    let Some(b) = browser() else { return format!("{label}: no terminal web browser installed") };
    let r = if in_tetron_wm() { tetron_wm_launch(url, b, &[url.to_string()], false) } else { run_here(t, b, &[url.to_string()]) };
    match r {
        Ok(()) => format!("{label}: opened in {b}"),
        Err(e) => e,
    }
}

/// The OSC 52 sequence that puts `text` on the clipboard.
pub fn osc52(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", base64::engine::general_purpose::STANDARD.encode(text))
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Download, check and keep the catalog (the same file tetron-wm reads);
/// returns the status line. Run on a worker thread.
pub fn update_list() -> String {
    match tetron_catalog::update::update() {
        Ok(n) => format!("List updated: {n} apps"),
        Err(e) => format!("Update list: not used ({e}); the list in use stays"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> CatalogApp {
        serde_json::from_str(r#"{"name":"demo","bin":"demo","category":"X","description":"d","homepage":"https://github.com/o/demo"}"#).unwrap()
    }

    #[test]
    fn install_here_returns_to_the_store_not_a_shell() {
        let s = install_script_here(&demo());
        assert!(!s.contains("exec \"$SHELL\""), "{s}");
        assert!(s.contains("return to the Store"), "{s}");
        let ok = Command::new("sh").args(["-n", "-c", &s]).status().unwrap().success();
        assert!(ok, "valid sh: {s}");
    }

    #[test]
    fn launch_message_is_a_tetron_wm_launch() {
        let m: serde_json::Value = serde_json::from_str(&launch_msg("install: x", "sh", &["-lc".into(), "a 'b'".into()], true)).unwrap();
        assert_eq!(m["Launch"]["name"], "install: x");
        assert_eq!(m["Launch"]["args"][1], "a 'b'");
        assert_eq!(m["Launch"]["cwd_prompt"], true);
    }

    #[test]
    fn collection_runs_this_programs_collection_command() {
        assert_eq!(collection_script("/usr/bin/tetron-appstore", true, "extras"), "'/usr/bin/tetron-appstore' collection install 'extras'");
        assert_eq!(collection_script("/x", false, "tetron-wm-tools"), "'/x' collection remove 'tetron-wm-tools'");
    }

    #[test]
    fn osc52() {
        assert_eq!(super::osc52("hi"), "\x1b]52;c;aGk=\x07");
    }
}
