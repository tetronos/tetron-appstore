//! The `tetron-appstore` commands (ASSTO-001) and all help text (ASSTO-002).
//! Every Store action has a command here; the ones that report take
//! `--json` and print one JSON document on stdout.

use crate::store::{self, Side};
use serde_json::{json, Value};
use std::process::Command;
use tetron_catalog::{self as catalog, CatalogApp};

pub struct Cmd {
    pub name: &'static str,
    pub usage: &'static str,
    pub about: &'static str,
    pub help: &'static str,
}

/// Every command, in help order. scripts/check_catalog.py keeps app names
/// off these (COMMAND_NAMES).
pub const COMMANDS: &[Cmd] = &[
    Cmd {
        name: "search",
        usage: "search [WORDS] [--category NAME] [--collection NAME] [--json]",
        about: "the apps matching WORDS, as the Store lists them",
        help: "WORDS search names and descriptions; from:NAME keeps one list
(from:trove, from:awesome, from:tetron). --category and --collection
narrow to one sidebar entry (see categories). Each line: a check mark when
installed, the name, CLI for a command-line tool, the description.
",
    },
    Cmd { name: "categories", usage: "categories [--json]", about: "the Store sidebar: categories and collections", help: "" },
    Cmd {
        name: "info",
        usage: "info APP [--json]",
        about: "one app: the Store's details pane",
        help: "APP is an app's name, id or command. Shows the description, the setup
tip, the lists that name it, the install test result, the project and
releases links, its collection and whether it is installed here.
",
    },
    Cmd {
        name: "install",
        usage: "install APP [--release] [--json]",
        about: "install APP here, as Enter does in the Store",
        help: "Uses the host's package manager when it has the app, else on Linux its
GitHub release (the collections' installer, sha256 checked), else the
upstream recipe; sudo may ask for a password. --release installs from the
release only. --json sends the installer's output
to stderr and prints {\"app\", \"installed\"}. Exits 1 when it is still
not installed.
",
    },
    Cmd {
        name: "launch",
        usage: "launch APP [ARGS...]",
        about: "run an installed APP in this terminal",
        help: "Runs the app's command with ARGS and exits with its exit code.
",
    },
    Cmd {
        name: "open",
        usage: "open APP [project|releases] [--copy]",
        about: "open an app's project or releases page",
        help: "Opens the link (project by default) in the first installed terminal web
browser (w3m, lynx, links, elinks, browsh, carbonyl), else prints it.
--copy puts it on the clipboard instead (OSC 52, as the Store's Copy).
",
    },
    Cmd {
        name: "update",
        usage: "update [--json]",
        about: "download the newest app list, as F5 does",
        help: "Fetches the newest catalog, checks it and keeps it; a failed download
leaves the list in use. Exits 1 when the list was not updated.
",
    },
    Cmd { name: "collection", usage: "collection COMMAND [--json]", about: "the app collections (see help collection)", help: "" },
    Cmd { name: "help", usage: "help [COMMAND]", about: "this help, or one command's", help: "" },
];

/// The Store's keys: the help view and `help` show the same text.
pub const KEYS: &str = "Store keys:
  Type            search (from:NAME shows one list: from:trove, from:awesome,
                  from:tetron); Backspace deletes
  Up, Down, PgUp, PgDn   move in the list
  Left, Right     the previous or next sidebar entry: All, TetronOS, the
                  collections, then the categories
  Enter           install the app, or launch it when installed
  Alt+O, right click   the app menu: install or launch, open or copy the
                  project and releases links; in a collection, install or
                  remove the collection
  F5, [ Update list ]  download the newest app list
  F1, ?, [ Help ]  this help (? with an empty search)
  Esc             close a menu or this help; quit

Inside tetron-wm, installs and apps open in tetron-wm windows.
";

pub fn is_command(s: &str) -> bool {
    COMMANDS.iter().any(|c| c.name == s)
}

/// `help`: the usage, every command, the keys.
pub fn help_text() -> String {
    let mut t = String::from(
        "tetron-appstore: browse, install and launch terminal apps

Usage: tetron-appstore [SEARCH]       open the Store, showing the apps matching SEARCH
       tetron-appstore COMMAND [ARGS]

Commands:
",
    );
    for c in COMMANDS {
        t += &format!("  {:<62} {}\n", c.usage, c.about);
    }
    t += "\n  --json      one JSON document on stdout
  -h, --help  help; COMMAND --help or help COMMAND for one command
  -V, --version

";
    t + KEYS
}

/// `help NAME` and `NAME --help`.
pub fn command_help(name: &str) -> Option<String> {
    if name == "collection" {
        return Some(crate::collection::HELP.to_string());
    }
    COMMANDS.iter().find(|c| c.name == name).map(|c| format!("Usage: tetron-appstore {}\n\n{}.\n{}", c.usage, c.about, if c.help.is_empty() { String::new() } else { format!("\n{}", c.help) }))
}

struct Opts {
    json: bool,
    copy: bool,
    release: bool,
    category: Option<String>,
    collection: Option<String>,
    words: Vec<String>,
}

fn fail(json: bool, msg: &str) -> i32 {
    if json {
        println!("{}", json!({ "error": msg }));
    } else {
        eprintln!("tetron-appstore: {msg}");
    }
    2
}

fn out(json: bool, v: &Value, text: &str) {
    if json {
        println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
    } else {
        print!("{text}");
    }
}

/// Run command `args[0]` (one of [`COMMANDS`]); the exit code.
pub fn run(args: &[String]) -> i32 {
    let cmd = args[0].as_str();
    if cmd == "collection" {
        return crate::collection::run(&args[1..]);
    }
    let rest = &args[1..];
    if cmd == "help" || rest.iter().any(|a| a == "-h" || a == "--help") {
        let topic = if cmd == "help" { rest.first().map(String::as_str) } else { Some(cmd) };
        return match topic {
            None => {
                print!("{}", help_text());
                0
            }
            Some(t) => match command_help(t) {
                Some(h) => {
                    print!("{h}");
                    0
                }
                None => fail(false, &format!("no command {t} (see tetron-appstore help)")),
            },
        };
    }
    if cmd == "launch" {
        return launch(rest);
    }
    let mut o = Opts { json: false, copy: false, release: false, category: None, collection: None, words: Vec::new() };
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => o.json = true,
            "--copy" => o.copy = true,
            "--release" if cmd == "install" => o.release = true,
            "--category" | "--collection" => {
                let Some(v) = it.next() else { return fail(o.json, &format!("{a} needs a name")) };
                if a == "--category" {
                    o.category = Some(v.clone());
                } else {
                    o.collection = Some(catalog::collection_name(v).to_string());
                }
            }
            f if f.starts_with('-') => return fail(o.json, &format!("unknown option {f} (see tetron-appstore {cmd} --help)")),
            w => o.words.push(w.to_string()),
        }
    }
    match cmd {
        "search" => search(&o),
        "categories" => categories(&o),
        "info" | "install" | "open" => {
            let Some(name) = o.words.first() else { return fail(o.json, &format!("{cmd} needs an app name")) };
            let Some(app) = find_app(name) else { return fail(o.json, &format!("no app {name} here (see tetron-appstore search)")) };
            match cmd {
                "info" => info(&o, app),
                "install" => install(&o, app),
                _ => open(&o, app),
            }
        }
        "update" => update(&o),
        _ => fail(o.json, &format!("unknown command {cmd}")),
    }
}

/// The app called `name` (its name, id or command, any case) that runs here.
pub fn find_app(name: &str) -> Option<&'static CatalogApp> {
    let n = name.to_lowercase();
    let here = || catalog::catalog().iter().filter(|a| catalog::runs_here(a));
    here().find(|a| a.name.to_lowercase() == n || a.id.to_lowercase() == n).or_else(|| here().find(|a| a.bin.to_lowercase() == n))
}

fn brief(a: &CatalogApp) -> Value {
    json!({ "name": a.name, "id": a.id, "category": a.category, "description": a.description, "cli": a.cli, "installed": catalog::app_installed(a) })
}

fn search(o: &Opts) -> i32 {
    let side = match (&o.category, &o.collection) {
        (Some(_), Some(_)) => return fail(o.json, "give --category or --collection, not both"),
        (Some(c), None) => match store::sides().into_iter().find(|s| matches!(s, Side::Category(x) if x.eq_ignore_ascii_case(c))) {
            Some(s) => s,
            None => return fail(o.json, &format!("no category {c} here (see tetron-appstore categories)")),
        },
        (None, Some(n)) if catalog::collections().iter().any(|c| c.name == *n) => Side::Collection(n.clone()),
        (None, Some(n)) => return fail(o.json, &format!("no collection {n} (see tetron-appstore categories)")),
        (None, None) => Side::Category("All".into()),
    };
    let apps = store::filter(&side, &o.words.join(" "));
    let mut text = String::new();
    for a in &apps {
        let mark = if catalog::app_installed(a) { "\u{2713}" } else { " " };
        text += &format!("{mark} {:<24} {:<3}  {}\n", a.name, if a.cli { "CLI" } else { "" }, a.description);
    }
    out(o.json, &json!({ "apps": apps.iter().map(|a| brief(a)).collect::<Vec<_>>() }), &text);
    0
}

fn categories(o: &Opts) -> i32 {
    let sides = store::sides();
    let cats: Vec<&str> = sides.iter().filter_map(|s| if let Side::Category(c) = s { Some(c.as_str()) } else { None }).collect();
    let colls: Vec<&str> = catalog::collections().iter().map(|c| c.name.as_str()).collect();
    let text = format!("Categories: {}\nCollections: {}\n", cats.join(", "), colls.join(", "));
    out(o.json, &json!({ "categories": cats, "collections": colls }), &text);
    0
}

fn info(o: &Opts, a: &CatalogApp) -> i32 {
    let tip = catalog::recipe(&a.name).map(|r| r.tip.clone()).filter(|t| !t.is_empty());
    let v = json!({
        "name": a.name, "id": a.id, "bin": a.bin, "category": a.category, "also_in": a.also_in,
        "description": a.description, "cli": a.cli, "collection": a.collection, "setup": tip,
        "listed_by": catalog::listed_by(a), "tested": store::tested_line(a),
        "homepage": a.homepage, "releases": catalog::releases_url(a),
        "installed": catalog::app_installed(a), "launchable": a.launchable(),
    });
    let mut t = format!("{}  ({}{})\n{}\n", a.name, a.category, if a.cli { ", CLI" } else { "" }, a.description);
    let mut line = |label: &str, s: Option<String>| {
        if let Some(s) = s.filter(|s| !s.is_empty()) {
            t += &format!("{label:<11}{s}\n");
        }
    };
    line("Setup:", tip);
    line("Listed by:", Some(catalog::listed_by(a).join(", ")));
    line("Tested:", store::tested_line(a));
    line("Project:", Some(a.homepage.clone()));
    line("Prebuilt:", catalog::releases_url(a));
    line("Collection:", a.collection.clone());
    line("Installed:", Some(if catalog::app_installed(a) { "yes" } else { "no" }.into()));
    out(o.json, &v, &t);
    0
}

/// The install script for a terminal that stays open: no clear, no window
/// to close; where the window script starts a shell (at the end, or to stop
/// when a toolchain is declined) this one exits.
pub fn install_script_cli(app: &CatalogApp) -> String {
    crate::actions::with_self(&catalog::install::install_command(app))
        .replacen("clear; ", "", 1)
        .replace("echo 'Close this window (x) when finished.'; ", "")
        .replace("echo 'Close this window (x) when done.'; ", "")
        .replace("exec \"$SHELL\"", "exit")
}

fn install(o: &Opts, a: &CatalogApp) -> i32 {
    if o.release && !catalog::app_installed(a) {
        let Some(r) = a.release.as_ref() else { return fail(o.json, &format!("{} has no release to install from", a.name)) };
        crate::collection::release_install(&a.bin, r, o.json);
        catalog::refresh_installed();
    } else if !catalog::app_installed(a) {
        let mut c = Command::new("sh");
        c.args(["-lc", &install_script_cli(a)]);
        if o.json {
            c.stdout(std::process::Stdio::from(std::io::stderr()));
        }
        if let Err(e) = c.status() {
            return fail(o.json, &format!("sh: {e}"));
        }
        catalog::refresh_installed();
    }
    let ok = catalog::app_installed(a);
    let text = format!("{} {}\n", a.name, if ok { "is installed" } else { "is not installed" });
    out(o.json, &json!({ "app": a.name, "installed": ok }), &text);
    i32::from(!ok)
}

fn launch(rest: &[String]) -> i32 {
    let Some(name) = rest.first() else { return fail(false, "launch needs an app name") };
    let Some(a) = find_app(name) else { return fail(false, &format!("no app {name} here")) };
    if !catalog::app_installed(a) {
        return fail(false, &format!("{} is not installed (tetron-appstore install {})", a.name, a.name));
    }
    if !a.launchable() {
        return fail(false, &format!("{} has no command to launch", a.name));
    }
    let mut c = Command::new(if a.needs_root { "sh" } else { a.bin.as_str() });
    if a.needs_root {
        c.args(["-c", &catalog::root_script(&a.name, &a.bin, &rest[1..])]);
    } else {
        c.args(&rest[1..]);
    }
    match c.status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => fail(false, &format!("{}: {e}", a.bin)),
    }
}

fn open(o: &Opts, a: &CatalogApp) -> i32 {
    let which = o.words.get(1).map(String::as_str).unwrap_or("project");
    let url = match which {
        "project" => Some(a.homepage.clone()).filter(|u| !u.is_empty()),
        "releases" => catalog::releases_url(a),
        w => return fail(false, &format!("open takes project or releases, not {w}")),
    };
    let Some(url) = url else { return fail(false, &format!("{} has no {which} link", a.name)) };
    if o.copy {
        print!("{}", crate::actions::osc52(&url));
        eprintln!("{url}: copied");
        return 0;
    }
    match crate::actions::browser() {
        Some(b) => match Command::new(b).arg(&url).status() {
            Ok(s) => s.code().unwrap_or(1),
            Err(e) => fail(false, &format!("{b}: {e}")),
        },
        None => {
            println!("{url}");
            0
        }
    }
}

fn update(o: &Opts) -> i32 {
    match catalog::update::update() {
        Ok(n) => {
            out(o.json, &json!({ "updated": true, "apps": n }), &format!("List updated: {n} apps\n"));
            0
        }
        Err(e) => {
            out(o.json, &json!({ "updated": false, "error": e }), &format!("Update list: not used ({e}); the list in use stays\n"));
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The catalog checks keep app names off exactly these commands.
    #[test]
    fn catalog_check_reserves_every_command_name() {
        let py = include_str!("../scripts/check_catalog.py");
        let line = py.lines().find(|l| l.starts_with("COMMAND_NAMES = ")).expect("COMMAND_NAMES");
        let mut names: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        let mut mine: Vec<&str> = COMMANDS.iter().map(|c| c.name).collect();
        names.sort();
        mine.sort();
        assert_eq!(names, mine);
    }

    #[test]
    fn every_command_has_help_and_help_lists_them_with_the_keys() {
        let h = help_text();
        for c in COMMANDS {
            assert!(h.contains(c.usage), "{}", c.name);
            let one = command_help(c.name).unwrap();
            assert!(one.starts_with("Usage: tetron-appstore ") || c.name == "collection", "{one}");
        }
        assert!(h.contains(KEYS));
        assert!(command_help("collection").unwrap().contains("migrate"));
        assert!(command_help("nope").is_none());
    }

    #[test]
    fn bad_input_exits_2() {
        let a = |v: &[&str]| run(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&["info"]), 2);
        assert_eq!(a(&["info", "no-such-app-here", "--json"]), 2);
        assert_eq!(a(&["search", "--frob"]), 2);
        assert_eq!(a(&["search", "--category"]), 2);
        assert_eq!(a(&["search", "--category", "No Such"]), 2);
        assert_eq!(a(&["search", "--collection", "nope"]), 2);
        assert_eq!(a(&["open", "x", "y"]), 2);
        assert_eq!(a(&["help", "nope"]), 2);
        assert_eq!(a(&["help", "search"]), 0);
    }

    #[test]
    fn find_app_by_name_id_or_command() {
        let a = catalog::catalog().iter().find(|a| catalog::runs_here(a) && !a.id.is_empty()).unwrap();
        assert_eq!(find_app(&a.name.to_uppercase()).map(|x| &x.name), Some(&a.name));
        assert_eq!(find_app(&a.id).map(|x| &x.name), Some(&a.name));
    }

    #[test]
    fn cli_install_script_keeps_the_terminal() {
        let a = catalog::catalog().iter().find(|a| a.recipe.is_some()).unwrap();
        let s = install_script_cli(a);
        assert!(!s.starts_with("clear") && !s.contains("$SHELL\"") && !s.contains("Close this window"), "{s}");
        assert!(Command::new("sh").args(["-n", "-c", &s]).status().unwrap().success(), "valid sh: {s}");
    }
}
