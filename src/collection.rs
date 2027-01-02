//! `tetron-appstore collection ...`: list, inspect, install and remove the
//! app collections. Settings > App Collections and the Store call this, so
//! every surface shares one answer. `--json` prints one JSON document on
//! stdout; the installers' own output then goes to stderr.

use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use tetron_catalog::presence::{self, Host, Kind, Line, Row};
use tetron_catalog::Collection;

/// The script and release installers (moved from tetron-wm's suite installer).
const SCRIPT: &str = include_str!("../assets/install-script-app.sh");

pub const HELP: &str = "tetron-appstore collection: the app collections

Usage: tetron-appstore collection COMMAND [--json]

  list                          the collections, whether each is chosen, what is missing
  state NAME                    each app of NAME: how it installs, whether it is here
  plan NAME... [--remove]       what install (or remove) would do, and the advised
                                collections not chosen
  install NAME... [--yes] [--no-scripts]
                                install the missing apps: the package manager (the
                                collection's metapackage on Debian and Ubuntu), then
                                releases and the apps with their own installers
  remove NAME... [--yes]        remove what this command installed for NAME and no
                                other chosen collection uses; never anything else
  migrate                       on Debian and Ubuntu: mark the collection
                                metapackages apt installed only as a dependency
                                of another as manually installed, so apt keeps
                                each now that none depends on another (install
                                and remove do this first)

  --json   one JSON document on stdout
  --yes    do not ask (needed with --json for install and remove)

Each collection stands alone. Some advise others (recommended advises
essentials and tetron-wm-tools): choosing one ticks the advised ones too, and
they can be unticked. desktop, the old name of tetron-wm-tools, still works.
";

struct Opts {
    json: bool,
    yes: bool,
    no_scripts: bool,
    remove: bool,
    names: Vec<String>,
}

/// Run `collection ARGS`; the process exit code.
pub fn run(args: &[String]) -> i32 {
    let Some(cmd) = args.first().map(String::as_str) else {
        print!("{HELP}");
        return 2;
    };
    if matches!(cmd, "-h" | "--help") {
        print!("{HELP}");
        return 0;
    }
    let mut o =Opts { json: false, yes: false, no_scripts: false, remove: false, names: Vec::new() };
    for a in &args[1..] {
        match a.as_str() {
            "--json" => o.json = true,
            "--yes" | "-y" => o.yes = true,
            "--no-scripts" => o.no_scripts = true,
            "--remove" => o.remove = true,
            "-h" | "--help" => {
                print!("{HELP}");
                return 0;
            }
            f if f.starts_with('-') => return fail(&o, &format!("unknown option {f}")),
            n => o.names.push(tetron_catalog::collection_name(n).to_string()),
        }
    }
    if let Some(bad) = o.names.iter().find(|n| find(n).is_none()) {
        let known: Vec<&str> = tetron_catalog::collections().iter().map(|c| c.name.as_str()).collect();
        return fail(&o, &format!("no collection {bad} (known: {})", known.join(", ")));
    }
    let needs_names = matches!(cmd, "state" | "plan" | "install" | "remove");
    if needs_names && o.names.is_empty() {
        return fail(&o, &format!("{cmd} needs a collection name"));
    }
    let mut st = State::load();
    match cmd {
        "list" => list(&o, &st),
        "state" => state(&o, &st),
        "plan" => {
            let p = if o.remove { remove_plan(&o.names, &st) } else { install_plan(&o.names, &st, &Host::probe()) };
            out(&o, &p, &plan_text(&p));
            0
        }
        "install" => install(&o, &mut st),
        "remove" => remove(&o, &mut st),
        "migrate" => migrate(&o),
        "help" => {
            print!("{HELP}");
            0
        }
        c => fail(&o, &format!("unknown command {c} (see tetron-appstore collection --help)")),
    }
}

fn find(name: &str) -> Option<&'static Collection> {
    tetron_catalog::collections().iter().find(|c| c.name == name)
}

fn fail(o: &Opts, msg: &str) -> i32 {
    if o.json {
        println!("{}", json!({ "error": msg }));
    } else {
        eprintln!("tetron-appstore collection: {msg}");
    }
    2
}

fn out(o: &Opts, v: &Value, text: &str) {
    if o.json {
        println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
    } else {
        print!("{text}");
    }
}

// ── State ──────────────────────────────────────────────────────────────

/// What this command chose and installed, per user:
/// `$XDG_STATE_HOME/tetron-appstore/collections.json` (`~/.local/state/...`).
/// `{"collections": {"NAME": {"installed": ["app", ...]}}}`; a listed name
/// is chosen. Apps not in `installed` are never removed.
struct State {
    path: PathBuf,
    doc: Value,
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

impl State {
    fn load() -> State {
        let dir = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".local/state"));
        let path = dir.join("tetron-appstore/collections.json");
        let doc = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok());
        let mut doc = doc.unwrap_or_else(|| json!({ "collections": imported() }));
        rename_desktop(&mut doc);
        State { path, doc }
    }

    fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(self.path.parent().unwrap())?;
        let tmp = self.path.with_extension("json.new");
        std::fs::write(&tmp, serde_json::to_string_pretty(&self.doc)? + "\n")?;
        std::fs::rename(tmp, &self.path)
    }

    fn chosen(&self, name: &str) -> bool {
        self.doc["collections"].get(name).is_some()
    }

    fn installed(&self, name: &str) -> Vec<String> {
        self.doc["collections"][name]["installed"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default()
    }

    fn choose(&mut self, name: &str, added: &[String]) {
        let mut set: BTreeSet<String> = self.installed(name).into_iter().collect();
        set.extend(added.iter().cloned());
        self.doc["collections"][name] = json!({ "installed": set.into_iter().collect::<Vec<_>>() });
    }

    fn drop_choice(&mut self, name: &str) {
        if let Some(m) = self.doc["collections"].as_object_mut() {
            m.remove(name);
        }
    }
}

/// The collections chosen before this command kept state, read once when it
/// has none: the size of tetron-wm's suite installer (`size=` in
/// `~/.config/tetron-wm/suite-state`) and the installed collection debs
/// (tetron-wm-desktop, -essentials, -recommended, -extras; a TetronOS
/// Desktop install has these and no suite state). Their apps were not
/// installed by this command, so none is offered for removal.
fn imported() -> Value {
    let text = std::fs::read_to_string(home().join(".config/tetron-wm/suite-state")).unwrap_or_default();
    imported_from(&text, &|p| tetron_catalog::deb_installed(p))
}

fn imported_from(suite_state: &str, has_deb: &dyn Fn(&str) -> bool) -> Value {
    // Each collection with the deb that brings it (tetron-wm-tools: tetron-wm-desktop).
    const ALL: [(&str, &str); 4] = [
        (tetron_catalog::TOOLS, "tetron-wm-desktop"),
        ("essentials", "tetron-wm-essentials"),
        ("recommended", "tetron-wm-recommended"),
        ("extras", "tetron-wm-extras"),
    ];
    let size = suite_state.lines().filter_map(|l| l.strip_prefix("size=")).next_back().unwrap_or("");
    let upto = match size {
        "essentials" | "desktop" => 2,
        "recommended" => 3,
        "extras" => 4,
        _ => 0,
    };
    let chosen = ALL.iter().enumerate().filter(|&(i, (_, deb))| i < upto || has_deb(deb));
    Value::Object(chosen.map(|(_, (n, _))| (n.to_string(), json!({ "installed": [] }))).collect())
}

/// A state file written before the rename calls tetron-wm-tools `desktop`.
fn rename_desktop(doc: &mut Value) {
    if let Some(m) = doc["collections"].as_object_mut() {
        if let Some(v) = m.remove("desktop") {
            m.entry(tetron_catalog::TOOLS).or_insert(v);
        }
    }
}

// ── list and state ─────────────────────────────────────────────────────

fn row_json(r: &Row) -> Value {
    json!({ "id": r.id, "key": r.name, "kind": r.kind.as_str(), "package": r.pkg, "present": r.present })
}

fn list(o: &Opts, st: &State) -> i32 {
    let rows = presence::rows_here(&tetron_catalog::collections().iter().map(|c| c.name.as_str()).collect::<Vec<_>>());
    let mut v = Vec::new();
    let mut text = String::new();
    for c in tetron_catalog::collections() {
        let mine: Vec<&Row> = rows.iter().filter(|r| r.collection == c.name).collect();
        let missing: Vec<Value> = mine.iter().filter(|r| !r.present).map(|r| row_json(r)).collect();
        v.push(json!({
            "name": c.name, "description": c.description, "advises": c.advised(),
            "chosen": st.chosen(&c.name), "apps": mine.len(), "missing": missing,
        }));
        let mark = if st.chosen(&c.name) { "[x]" } else { "[ ]" };
        text += &format!("{mark} {:<15} {:>3} apps, {:>3} missing  {}\n", c.name, mine.len(), missing.len(), c.description);
    }
    out(o, &json!({ "collections": v }), &text);
    0
}

/// The Store's top row for collection `name` (ASSTO-003): chosen or not, and
/// how many of its apps are missing here.
pub fn summary(name: &str) -> String {
    let rows = presence::rows_here(&[name]);
    let missing = rows.iter().filter(|r| !r.present).count();
    let chosen = if State::load().chosen(name) { "chosen" } else { "not chosen" };
    if rows.is_empty() {
        return format!("{name}: {chosen}, no apps in the list in use");
    }
    format!("{name}: {chosen}, {missing} of {} missing", rows.len())
}

fn state(o: &Opts, st: &State) -> i32 {
    let names: Vec<&str> = o.names.iter().map(String::as_str).collect();
    let rows = presence::rows_here(&names);
    let mut v = Vec::new();
    let mut text = String::new();
    for n in &names {
        let mine: Vec<&Row> = rows.iter().filter(|r| r.collection == *n).collect();
        v.push(json!({
            "name": n, "chosen": st.chosen(n), "installed_here": st.installed(n),
            "apps": mine.iter().map(|r| row_json(r)).collect::<Vec<_>>(),
        }));
        text += &format!("{n}{}\n", if st.chosen(n) { " (chosen)" } else { "" });
        for r in mine {
            text += &format!("  {} {:<22} {}\n", if r.present { "ok " } else { "-- " }, r.id, r.kind.as_str());
        }
    }
    out(o, &json!({ "collections": v }), &text);
    0
}

// ── plan ───────────────────────────────────────────────────────────────

/// The collection metapackage on Debian and Ubuntu (tetron-wm-tools has
/// none: its deb, tetron-wm-desktop, also brings tetron-wm).
fn metapackage(name: &str) -> Option<String> {
    matches!(name, "essentials" | "recommended" | "extras").then(|| format!("tetron-wm-{name}"))
}

fn apt_has(pkg: &str) -> bool {
    Command::new("apt-cache")
        .args(["policy", pkg])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l.trim().starts_with("Candidate:") && !l.contains("(none)")))
}

/// What `install NAMES` does here, as JSON: the advised collections not
/// chosen, the metapackages, the packages, the releases and the scripts.
fn install_plan(names: &[String], st: &State, host: &Host) -> Value {
    let advised: BTreeSet<String> =
        names.iter().filter_map(|n| find(n)).flat_map(|c| c.advised()).filter(|a| !names.contains(a) && !st.chosen(a)).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let missing: Vec<Row> = presence::rows_here(&refs).into_iter().filter(|r| !r.present).collect();
    let metas: Vec<String> = if host.pm == "apt" {
        names.iter().filter_map(|n| metapackage(n)).filter(|m| !tetron_catalog::deb_installed(m) && apt_has(m)).collect()
    } else {
        Vec::new()
    };
    let pick = |k: Kind| -> Vec<&Row> { missing.iter().filter(|r| r.kind == k).collect() };
    let pkgs: Vec<&Row> = pick(Kind::Package).into_iter().filter(|r| !r.pkg.is_empty()).collect();
    let no_pkg: Vec<&Row> = pick(Kind::Package).into_iter().filter(|r| r.pkg.is_empty()).collect();
    json!({
        "action": "install",
        "collections": names,
        "advised_not_chosen": advised,
        "package_manager": host.pm,
        "metapackages": metas,
        "packages": pkgs.iter().map(|r| r.pkg.clone()).collect::<BTreeSet<_>>(),
        "releases": pick(Kind::Release).iter().map(|r| &r.id).chain(no_pkg.iter().map(|r| &r.id)).collect::<Vec<_>>(),
        "scripts": pick(Kind::Script).iter().map(|r| &r.id).collect::<Vec<_>>(),
        "missing": missing.iter().map(row_json).collect::<Vec<_>>(),
    })
}

/// What `remove NAMES` would remove: the apps this command installed for
/// them that are still here and that no other chosen collection lists.
fn remove_plan(names: &[String], st: &State) -> Value {
    let all: Vec<&str> = tetron_catalog::collections().iter().map(|c| c.name.as_str()).collect();
    let rows = presence::rows_here(&all);
    let kept: BTreeSet<&str> = rows.iter().filter(|r| st.chosen(&r.collection) && !names.contains(&r.collection)).map(|r| r.id.as_str()).collect();
    let mut apps: Vec<Value> = Vec::new();
    let mut seen = BTreeSet::new();
    for n in names {
        for a in st.installed(n) {
            let Some(r) = rows.iter().find(|r| r.id == a && r.collection == *n) else { continue };
            if r.present && !kept.contains(a.as_str()) && seen.insert(a.clone()) {
                apps.push(row_json(r));
            }
        }
    }
    let metas: Vec<String> = names.iter().filter_map(|n| metapackage(n)).filter(|m| tetron_catalog::deb_installed(m)).collect();
    json!({ "action": "remove", "collections": names, "metapackages": metas, "apps": apps, "kept_for_other_collections": kept.iter().filter(|k| rows.iter().any(|r| r.id == **k && names.contains(&r.collection))).collect::<Vec<_>>() })
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

fn plan_text(p: &Value) -> String {
    let mut t = String::new();
    let line = |t: &mut String, label: &str, v: &Value| {
        let s = strs(v);
        if !s.is_empty() {
            *t += &format!("{label}: {}\n", s.join(" "));
        }
    };
    if p["action"] == "install" {
        line(&mut t, "Advised, not chosen", &p["advised_not_chosen"]);
        line(&mut t, "Metapackages", &p["metapackages"]);
        line(&mut t, "Packages", &p["packages"]);
        line(&mut t, "From releases", &p["releases"]);
        line(&mut t, "Own installers", &p["scripts"]);
        if p["missing"].as_array().is_none_or(|a| a.is_empty()) {
            t += "Nothing missing.\n";
        }
    } else {
        line(&mut t, "Metapackages", &p["metapackages"]);
        let apps: Vec<String> = p["apps"].as_array().map(|a| a.iter().filter_map(|r| r["id"].as_str().map(String::from)).collect()).unwrap_or_default();
        if !apps.is_empty() {
            t += &format!("Apps: {}\n", apps.join(" "));
        }
        line(&mut t, "Kept (another chosen collection lists them)", &p["kept_for_other_collections"]);
        if apps.is_empty() && strs(&p["metapackages"]).is_empty() {
            t += "Nothing this command installed to remove.\n";
        }
    }
    t
}

// ── install, remove, migrate ───────────────────────────────────────────

fn confirm(o: &Opts, q: &str) -> bool {
    if o.yes {
        return true;
    }
    if o.json {
        return false;
    }
    print!("{q} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut a = String::new();
    let _ = std::io::stdin().lock().read_line(&mut a);
    matches!(a.trim(), "y" | "Y" | "yes")
}

/// Run a command, its output on stderr under --json; whether it succeeded.
fn sh(o: &Opts, prog: &str, args: &[String]) -> bool {
    let mut c = Command::new(prog);
    c.args(args);
    if o.json {
        c.stdout(Stdio::from(std::io::stderr()));
    }
    c.status().is_ok_and(|s| s.success())
}

fn sudo() -> Vec<String> {
    let root = Command::new("id").arg("-u").output().is_ok_and(|o| o.stdout.starts_with(b"0"));
    if root { Vec::new() } else { vec!["sudo".into()] }
}

/// The package manager install command for `pkgs`.
fn pm_install(o: &Opts, pm: &str, pkgs: &[String]) -> bool {
    if pkgs.is_empty() {
        return true;
    }
    let y = |v: &mut Vec<String>| {
        if o.yes || o.json {
            v.push("-y".into());
        }
    };
    let mut a = sudo();
    match pm {
        "apt" => {
            a.extend(["env".into(), "DEBIAN_FRONTEND=noninteractive".into(), "apt-get".into(), "install".into()]);
            y(&mut a);
        }
        "dnf" => {
            a.extend(["dnf".into(), "install".into()]);
            y(&mut a);
        }
        "pacman" => {
            a.extend(["pacman".into(), "-S".into(), "--needed".into()]);
            if o.yes || o.json {
                a.push("--noconfirm".into());
            }
        }
        "brew" => a = vec!["brew".into(), "install".into()],
        _ => return false,
    }
    a.extend(pkgs.iter().cloned());
    sh(o, &a[0].clone(), &a[1..])
}

/// Install one app from its GitHub release with the suite installer's release
/// method (sha256 checked), for `tetron-appstore install --release APP`.
/// With `json` the installer's output goes to stderr.
pub fn release_install(check: &str, r: &tetron_catalog::Release, json: bool) -> bool {
    let mut c = Command::new("bash");
    c.args(["-c", SCRIPT, "install-script-app.sh", "release", check, &r.repo, &r.amd64, &r.arm64]);
    if json {
        c.stdout(Stdio::from(std::io::stderr()));
    }
    c.status().is_ok_and(|s| s.success())
}

fn script(o: &Opts, args: &[String]) -> bool {
    let mut a = vec!["-c".to_string(), SCRIPT.to_string(), "install-script-app.sh".to_string()];
    a.extend(args.iter().cloned());
    sh(o, "bash", &a)
}

fn install(o: &Opts, st: &mut State) -> i32 {
    let host = Host::probe();
    let p = install_plan(&o.names, st, &host);
    if !o.json {
        print!("{}", plan_text(&p));
    }
    let nothing = p["missing"].as_array().is_none_or(|a| a.is_empty()) && strs(&p["metapackages"]).is_empty();
    if !nothing && !confirm(o, "Install these?") {
        return fail(o, if o.json { "install needs --yes with --json" } else { "not installed" });
    }
    if !nothing {
        migrate_first(o);
    }
    let refs: Vec<&str> = o.names.iter().map(String::as_str).collect();
    let was_missing: BTreeSet<String> = presence::rows_here(&refs).into_iter().filter(|r| !r.present).map(|r| r.id).collect();
    let metas = strs(&p["metapackages"]);
    pm_install(o, host.pm, &metas);
    // What the metapackages did not bring, by name.
    tetron_catalog::refresh_installed();
    let left: Vec<String> = presence::rows_here(&refs).into_iter().filter(|r| !r.present && r.kind == Kind::Package && !r.pkg.is_empty()).map(|r| r.pkg).collect();
    let left: Vec<String> = if host.pm == "apt" { left.into_iter().filter(|p| apt_has(p)).collect() } else { left };
    let left: Vec<String> = left.into_iter().collect::<BTreeSet<_>>().into_iter().collect();
    pm_install(o, host.pm, &left);
    tetron_catalog::refresh_installed();
    // Releases: release rows and packages still missing that have a release line.
    let lines = presence::parse(tetron_catalog::suite_apps());
    let still: BTreeSet<String> = presence::rows_here(&refs).into_iter().filter(|r| !r.present && r.kind != Kind::Script).map(|r| r.name).collect();
    for l in &lines {
        if let Line::Release { collection, check, repo, amd64, arm64 } = l {
            if refs.contains(&collection.as_str()) && still.contains(check) {
                script(o, &["release".into(), check.clone(), repo.clone(), amd64.clone(), arm64.clone()]);
            }
        }
    }
    if !o.no_scripts {
        let scripts: Vec<String> = presence::rows_here(&refs).into_iter().filter(|r| !r.present && r.kind == Kind::Script).map(|r| r.name).collect();
        if !scripts.is_empty() {
            script(o, &scripts);
        }
    }
    tetron_catalog::refresh_installed();
    let after = presence::rows_here(&refs);
    let mut failed = Vec::new();
    for n in &o.names {
        let added: Vec<String> = after.iter().filter(|r| r.collection == *n && r.present && was_missing.contains(&r.id)).map(|r| r.id.clone()).collect();
        st.choose(n, &added);
    }
    for r in after.iter().filter(|r| !r.present) {
        if !(o.no_scripts && r.kind == Kind::Script) {
            failed.push(r.id.clone());
        }
    }
    let saved = st.save();
    let installed: Vec<String> = after.iter().filter(|r| r.present && was_missing.contains(&r.id)).map(|r| r.id.clone()).collect();
    let text = format!(
        "Installed: {}\n{}",
        if installed.is_empty() { "nothing new".to_string() } else { installed.join(" ") },
        if failed.is_empty() { String::new() } else { format!("Still missing: {}\n", failed.join(" ")) }
    );
    out(o, &json!({ "installed": installed, "still_missing": failed, "state_saved": saved.is_ok() }), &text);
    let path = tetron_catalog::shellpath::setup("them");
    if !installed.is_empty() && !path.is_empty() {
        let mut c = Command::new("sh");
        c.args(["-c", &path]);
        if o.json {
            c.stdout(std::process::Stdio::from(std::io::stderr()));
        }
        let _ = c.status();
    }
    if saved.is_err() || !failed.is_empty() {
        1
    } else {
        0
    }
}

/// The packages `apt-get -s remove PKGS` would remove (its "Remv NAME" lines).
fn remv_lines(sim: &str) -> BTreeSet<String> {
    sim.lines().filter_map(|l| l.strip_prefix("Remv ")).filter_map(|l| l.split_whitespace().next()).map(String::from).collect()
}

/// Whether apt removes only `pkgs` (and none of their dependents) when asked
/// to remove them: else another package needs one, and nothing is removed.
fn apt_removes_only(pkgs: &[String]) -> bool {
    let mut c = Command::new("apt-get");
    c.args(["-s", "remove"]).args(pkgs).env("LC_ALL", "C");
    let Ok(out) = c.output() else { return false };
    let want: BTreeSet<String> = pkgs.iter().cloned().collect();
    out.status.success() && remv_lines(&String::from_utf8_lossy(&out.stdout)).is_subset(&want)
}

/// Remove one app that this command installed: its package, else what its
/// own installer put in the home directory.
fn remove_app(o: &Opts, host: &Host, r: &Value) -> bool {
    let name = r["key"].as_str().unwrap_or_default().to_string();
    let pkg = r["package"].as_str().unwrap_or_default().to_string();
    let local = home().join(".local/bin").join(&name);
    if !pkg.is_empty() && (host.pm != "apt" || tetron_catalog::deb_installed(&pkg)) {
        if host.pm == "apt" && !apt_removes_only(std::slice::from_ref(&pkg)) {
            eprintln!("{pkg}: kept, another installed package needs it");
            return false;
        }
        let mut a = sudo();
        match host.pm {
            "apt" => a.extend(["apt-get".into(), "remove".into(), "-y".into(), pkg]),
            "dnf" => a.extend(["dnf".into(), "remove".into(), "-y".into(), pkg]),
            "pacman" => a.extend(["pacman".into(), "-R".into(), "--noconfirm".into(), pkg]),
            "brew" => a = vec!["brew".into(), "uninstall".into(), pkg],
            _ => return false,
        }
        return sh(o, &a[0].clone(), &a[1..]);
    }
    match name.as_str() {
        "catt" | "casttui" | "pyradio" | "llm" | "yt-dlp" => {
            let uv = if tetron_catalog::is_installed("uv") { "uv".to_string() } else { home().join(".local/bin/uv").display().to_string() };
            sh(o, &uv, &["tool".into(), "uninstall".into(), name])
        }
        "freebuff" => {
            let _ = std::fs::remove_dir_all(home().join(".local/share/freebuff"));
            std::fs::remove_file(local).is_ok()
        }
        "nerd-font" => {
            let d = home().join(".local/share/fonts");
            let mut ok = false;
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                if e.file_name().to_string_lossy().starts_with("SymbolsNerdFont") {
                    ok |= std::fs::remove_file(e.path()).is_ok();
                }
            }
            ok
        }
        "helpers" => std::fs::remove_file(home().join(".local/bin/tetron-wm-startpage")).is_ok(),
        _ if local.is_file() || local.is_symlink() => std::fs::remove_file(local).is_ok(),
        _ => false,
    }
}

fn remove(o: &Opts, st: &mut State) -> i32 {
    let host = Host::probe();
    let p = remove_plan(&o.names, st);
    if !o.json {
        print!("{}", plan_text(&p));
    }
    let apps = p["apps"].as_array().cloned().unwrap_or_default();
    let metas = strs(&p["metapackages"]);
    if (!apps.is_empty() || !metas.is_empty()) && !confirm(o, "Remove these?") {
        return fail(o, if o.json { "remove needs --yes with --json" } else { "nothing removed" });
    }
    if !apps.is_empty() || !metas.is_empty() {
        migrate_first(o);
    }
    let mut removed = Vec::new();
    let mut failed = Vec::new();
    if !metas.is_empty() && !apt_removes_only(&metas) {
        eprintln!("{}: kept, another installed package needs them", metas.join(" "));
        failed.extend(metas.clone());
    } else if !metas.is_empty() {
        let mut a = sudo();
        a.extend(["apt-get".into(), "remove".into(), "-y".into()]);
        a.extend(metas.iter().cloned());
        if sh(o, &a[0].clone(), &a[1..]) { removed.extend(metas.clone()) } else { failed.extend(metas.clone()) }
    }
    for r in &apps {
        let n = r["id"].as_str().unwrap_or_default().to_string();
        if remove_app(o, &host, r) { removed.push(n) } else { failed.push(n) }
    }
    for n in &o.names {
        st.drop_choice(n);
    }
    let saved = st.save();
    let text = format!(
        "Removed: {}\n{}",
        if removed.is_empty() { "nothing".to_string() } else { removed.join(" ") },
        if failed.is_empty() { String::new() } else { format!("Not removed: {}\n", failed.join(" ")) }
    );
    out(o, &json!({ "removed": removed, "not_removed": failed, "state_saved": saved.is_ok() }), &text);
    i32::from(saved.is_err() || !failed.is_empty())
}

/// The installed collection metapackages apt marks as installed only as a
/// dependency: an older recommended depended on essentials, which depended
/// on tetron-wm-desktop. Now that none depends on another, apt would offer
/// to autoremove these and the apps they recommend.
fn auto_metas() -> Vec<String> {
    let Ok(o) = Command::new("apt-mark").arg("showauto").output() else { return Vec::new() };
    auto_metas_in(&String::from_utf8_lossy(&o.stdout))
}

fn auto_metas_in(showauto: &str) -> Vec<String> {
    const METAS: [&str; 4] = ["tetron-wm-desktop", "tetron-wm-essentials", "tetron-wm-recommended", "tetron-wm-extras"];
    METAS.iter().filter(|m| showauto.lines().any(|l| l.trim() == **m)).map(|m| m.to_string()).collect()
}

/// Mark [`auto_metas`] as manually installed; whether that worked, and which.
fn mark_manual(o: &Opts) -> (bool, Vec<String>) {
    let metas = auto_metas();
    if metas.is_empty() {
        return (true, metas);
    }
    let mut a = sudo();
    a.extend(["apt-mark".into(), "manual".into()]);
    a.extend(metas.iter().cloned());
    (sh(o, &a[0].clone(), &a[1..]), metas)
}

/// Before install or remove touches apt: quietly mark the collection
/// metapackages manual, so the flat ones never orphan a collection.
fn migrate_first(o: &Opts) {
    if Host::probe().pm == "apt" {
        let (ok, metas) = mark_manual(o);
        if !ok {
            eprintln!("apt-mark manual failed for: {}", metas.join(" "));
        }
    }
}

fn migrate(o: &Opts) -> i32 {
    let (ok, metas) = mark_manual(o);
    let text = match (ok, metas.is_empty()) {
        (_, true) => "No collection metapackage is marked as a dependency; nothing to do.\n".to_string(),
        (true, _) => format!("Marked manual: {}\n", metas.join(" ")),
        (false, _) => format!("apt-mark failed for: {}\n", metas.join(" ")),
    };
    out(o, &json!({ "marked": if ok { metas.clone() } else { Vec::new() }, "ok": ok }), &text);
    i32::from(!ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| s.to_string()).collect()
    }

    /// `collection --help` and `collection -h` print the help (the error
    /// message points there).
    #[test]
    fn collection_help_flag_alone_is_help() {
        assert_eq!(run(&opts(&["--help"])), 0);
        assert_eq!(run(&opts(&["-h"])), 0);
    }

    /// The suite installer's size is read once as the collections it meant;
    /// none of their apps is recorded as installed here, so remove offers none.
    #[test]
    fn state_imports_suite_size_and_records_only_what_it_installed() {
        let d = std::env::temp_dir().join(format!("tas-coll-{}", std::process::id()));
        std::fs::create_dir_all(d.join(".config/tetron-wm")).unwrap();
        std::fs::write(d.join(".config/tetron-wm/suite-state"), "size=essentials\nsize=recommended\n").unwrap();
        std::env::set_var("HOME", &d);
        std::env::set_var("XDG_STATE_HOME", d.join("state"));
        let mut st = State::load();
        assert!(st.chosen("tetron-wm-tools") && st.chosen("recommended") && !st.chosen("extras"));
        assert!(st.installed("recommended").is_empty());
        st.choose("extras", &["glow".into()]);
        st.choose("extras", &["xh".into(), "glow".into()]);
        st.save().unwrap();
        let st = State::load();
        assert_eq!(st.installed("extras"), ["glow", "xh"]);
        let mut st = st;
        st.drop_choice("extras");
        assert!(!st.chosen("extras"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn metapackages_only_for_the_three_collections() {
        assert_eq!(metapackage("recommended").as_deref(), Some("tetron-wm-recommended"));
        assert_eq!(metapackage("tetron-wm-tools"), None);
    }

    #[test]
    fn plan_text_names_each_part() {
        let p = json!({ "action": "install", "advised_not_chosen": ["essentials"], "metapackages": ["tetron-wm-recommended"],
            "packages": ["jq"], "releases": ["glow"], "scripts": ["opencode"], "missing": [{}] });
        assert_eq!(plan_text(&p), "Advised, not chosen: essentials\nMetapackages: tetron-wm-recommended\nPackages: jq\nFrom releases: glow\nOwn installers: opencode\n");
        let p = json!({ "action": "remove", "metapackages": [], "apps": [], "kept_for_other_collections": [] });
        assert_eq!(plan_text(&p), "Nothing this command installed to remove.\n");
    }

    #[test]
    fn import_reads_the_suite_size_and_the_collection_debs() {
        let names = |v: Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        let none = |_: &str| false;
        assert!(names(imported_from("", &none)).is_empty());
        assert_eq!(names(imported_from("size=desktop\n", &none)), ["essentials", "tetron-wm-tools"], "desktop meant essentials");
        let debs = |p: &str| matches!(p, "tetron-wm-desktop" | "tetron-wm-essentials" | "tetron-wm-recommended");
        assert_eq!(names(imported_from("", &debs)), ["essentials", "recommended", "tetron-wm-tools"], "TetronOS Desktop: debs, no suite state");
        assert_eq!(names(imported_from("size=extras\n", &|p| p == "tetron-wm-desktop")).len(), 4);
    }

    /// Removing jq where yq needs it would take yq too: such a remove is skipped.
    #[test]
    fn simulated_remove_names_every_package_apt_would_take() {
        let sim = "Reading package lists...\nRemv yq [3.1.0-3]\nRemv jq [1.7.1-3]\n";
        let r = remv_lines(sim);
        assert_eq!(r.iter().map(String::as_str).collect::<Vec<_>>(), ["jq", "yq"]);
        assert!(!r.is_subset(&BTreeSet::from(["jq".to_string()])));
    }

    #[test]
    fn bad_input_exits_2() {
        assert_eq!(run(&opts(&["nope"])), 2);
        assert_eq!(run(&opts(&["state"])), 2);
        assert_eq!(run(&opts(&["state", "bogus", "--json"])), 2);
        assert_eq!(run(&opts(&["list", "--frob"])), 2);
    }

    #[test]
    fn script_installer_is_embedded() {
        assert!(SCRIPT.starts_with("#!/usr/bin/env bash") && SCRIPT.contains("install_from_release"));
    }

    /// A state file from before the rename keeps its tetron-wm-tools choice
    /// and what it installed.
    #[test]
    fn state_desktop_is_read_as_tetron_wm_tools() {
        let mut doc = json!({ "collections": { "desktop": { "installed": ["x"] }, "extras": { "installed": [] } } });
        rename_desktop(&mut doc);
        assert_eq!(doc["collections"]["tetron-wm-tools"]["installed"], json!(["x"]));
        assert!(doc["collections"].get("desktop").is_none() && doc["collections"].get("extras").is_some());
    }

    /// Only the collection metapackages apt marks as dependencies are
    /// marked manual.
    #[test]
    fn migrate_marks_only_auto_collection_metapackages() {
        let auto = "libfoo1\ntetron-wm-essentials\ntetron-wm-desktop\ntetron-wm-essentials-x\n";
        assert_eq!(auto_metas_in(auto), ["tetron-wm-desktop", "tetron-wm-essentials"]);
        assert!(auto_metas_in("").is_empty());
    }
}
