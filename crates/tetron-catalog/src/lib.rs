//! The app catalog (WMCAT-001 to WMCAT-008), shared by tetron-wm and the
//! standalone Store: `scripts/build_catalog.py` builds the app files in
//! `apps/` and the collections in `collections/` into
//! `assets/catalog.json`, which is compiled in. [`update`] says which copy
//! is in use (a download, the last good one, the packaged one or the
//! built-in one) and replaces the download safely; [`collections`] and
//! [`collection_of`] read the catalog's collections.
//!
//! It powers two things: detecting which catalogued apps are already installed
//! on the user's `$PATH`, and browsing/installing apps ([`install`] module for
//! the install command, [`toolchain`] for the toolchains a recipe needs).
//! There is no reliable way to tell whether an arbitrary executable is a TUI, so
//! detection is restricted to this curated set rather than scanning all of `$PATH`.

pub mod install;
pub mod shellpath;
pub mod presence;
pub mod toolchain;
pub mod update;

use serde::Deserialize;
use std::collections::HashSet;

/// One catalogued terminal application.
#[derive(Clone, Debug, Deserialize)]
pub struct CatalogApp {
    /// Display name (from awesome-tuis).
    pub name: String,
    /// Best-effort executable name used for `$PATH` detection and launching.
    pub bin: String,
    /// Category (awesome-tuis section, e.g. "Dashboards", "Editors").
    pub category: String,
    /// One-line description.
    pub description: String,
    /// Project homepage / repository URL.
    pub homepage: String,
    /// Whether this is a CLI tool (prints output and exits, or needs
    /// subcommands) rather than a persistent full-screen TUI. Absent in the
    /// catalog JSON means `false` (TUI), so the existing entries don't churn.
    #[serde(default)]
    pub cli: bool,
    /// The app exits immediately when started without a URL (text browsers such
    /// as w3m). A bare launch gets the configured `web_home` as its argument.
    #[serde(default)]
    pub needs_url: bool,
    /// The app does not work for a normal user: start it with [`root_script`] (ASCAT-033).
    #[serde(default)]
    pub needs_root: bool,
    /// Alternate launch variants of this app (e.g. a "skip permissions" flavor
    /// of an AI coding agent), each surfaced as its own extra launcher entry
    /// when the app is installed. Empty for most apps.
    #[serde(default)]
    pub variants: Vec<Variant>,
    /// How to install it, when we have a recipe.
    #[serde(default)]
    pub recipe: Option<Recipe>,
    /// Its GitHub release asset per architecture, when it has one (ASCAT-004).
    #[serde(default)]
    pub release: Option<Release>,
    /// `default`, `recommended` or `optional` (WMCAT-003).
    #[serde(default = "optional_tier")]
    pub tier: String,
    /// The smallest suite size that brings it (`essentials`, `recommended`, `extras`), if any.
    #[serde(default)]
    pub set: Option<String>,
    /// The lists the app came from (`awesome-tuis`, `terminaltrove`, `tetron`
    /// for our own list), in merge order; see [`listed_by`].
    #[serde(default)]
    pub sources: Vec<String>,
    /// The GitHub repository's latest release has downloadable assets
    /// (WMCAT-006, from sources/releases.json); the Store links its page.
    #[serde(default)]
    pub releases: bool,
    /// Package names per package manager (WMCAT-005), from Repology
    /// (sources/repology.json) and the app file's `[install.pkg]`. Empty: no package known.
    #[serde(default)]
    pub pkg: Packages,
    /// Set when this app is an agent CLI the ✦ Assistant can run (WMAST-001).
    #[serde(default)]
    pub agent: Option<AgentSpec>,
    /// The app file's id (`apps/<id>.toml`); empty in older catalogs.
    #[serde(default)]
    pub id: String,
    /// The collection that lists it, if any (ASCLI-003).
    #[serde(default)]
    pub collection: Option<String>,
    /// The install test results and upstream health (ASCAT-016, ASCAT-017).
    #[serde(default)]
    pub status: Option<Status>,
    /// More Store categories the app is also listed in (ASCAT-031), besides `category`.
    #[serde(default)]
    pub also_in: Vec<String>,
    /// `"tetronos"`: shown only on TetronOS (ASCAT-031); empty: everywhere.
    #[serde(default)]
    pub only_on: String,
    /// `deb:NAME`: installed when the Debian package NAME is installed, for a
    /// package with no command of its own such as a metapackage (ASCAT-031);
    /// `font=NAME` or `consolefonts`: the suite installer's font checks.
    /// Empty: installed when `bin` is on `$PATH`.
    #[serde(default)]
    pub check: String,
    /// Directories where the command `bin` is another program of the same name (ASCAT-032).
    #[serde(default)]
    pub not_in: Vec<String>,
}

impl CatalogApp {
    /// The Debian package whose install state stands for the app (`check = "deb:NAME"`).
    pub fn deb_check(&self) -> Option<&str> {
        self.check.strip_prefix("deb:").filter(|n| !n.is_empty())
    }

    /// Whether the app has a command to open (a metapackage, a dictionary or
    /// a font has none: its check is `deb:NAME`, `font=NAME` or `consolefonts`).
    pub fn launchable(&self) -> bool {
        self.deb_check().is_none() && !self.check.starts_with("font=") && self.check != "consolefonts"
    }

    /// Whether the app is listed under `category` (its own or one of `also_in`).
    pub fn in_category(&self, category: &str) -> bool {
        self.category == category || self.also_in.iter().any(|c| c == category)
    }
}

/// An app's tested status: the install test result per platform
/// (`"debian-13": "ok"`) and the upstream health flags.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Status {
    /// Upstream health flags (`archived`, `no_release_18_months`, `gone`).
    #[serde(default)]
    pub health: Vec<String>,
    /// Result per platform: `ok`, `fail` or `skipped`.
    #[serde(flatten)]
    pub results: std::collections::BTreeMap<String, String>,
}

impl Status {
    /// The platforms its install test passed on.
    pub fn passed(&self) -> Vec<&str> {
        self.results.iter().filter(|(_, r)| *r == "ok").map(|(p, _)| p.as_str()).collect()
    }

    /// The platforms its install test failed on.
    pub fn failed(&self) -> Vec<&str> {
        self.results.iter().filter(|(_, r)| *r == "fail").map(|(p, _)| p.as_str()).collect()
    }
}

/// A collection (ASCLI-003): its apps in order, the collections it
/// advises, and the Debian Recommends of its metapackage. Each stands
/// alone: installing one installs only its own apps.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Collection {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// The next smaller collection, in catalogs before `advises`; read
    /// only as the advised chain.
    #[serde(default)]
    pub includes: Option<String>,
    /// The collections advised with this one: a picker ticks them too, the
    /// user may untick them. Replaces `includes`.
    #[serde(default)]
    pub advises: Vec<String>,
    #[serde(default)]
    pub apps: Vec<String>,
    #[serde(default)]
    pub recommends: Vec<String>,
    /// A member's key in the suite list (its script name or check command)
    /// where that differs from its id.
    #[serde(default)]
    pub checks: std::collections::BTreeMap<String, String>,
}

impl Collection {
    /// The member id of a suite list key (check command or script name).
    pub fn id_of<'a>(&'a self, key: &'a str) -> &'a str {
        self.checks.iter().find(|(_, k)| *k == key).map_or(key, |(id, _)| id)
    }
}

impl Collection {
    /// The collections advised with this one: `advises`, else the one it
    /// `includes` and what that one advises, innermost last.
    pub fn advised(&self) -> Vec<String> {
        if !self.advises.is_empty() {
            return self.advises.clone();
        }
        let mut out: Vec<String> = Vec::new();
        let mut at = self.includes.clone();
        while let Some(n) = at.filter(|n| *n != self.name && !out.contains(n)) {
            at = collections().iter().find(|c| c.name == n).and_then(|c| c.includes.clone());
            out.push(n);
        }
        out
    }
}

/// How the ✦ Assistant runs a catalogued agent CLI (the entry's `agent`
/// table). Every field is optional so newer lists stay readable here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct AgentSpec {
    /// Name in Settings; the app's name when empty.
    #[serde(default)]
    pub label: String,
    /// Command to run; the app's `bin` when empty.
    #[serde(default)]
    pub command: String,
    /// Arguments it always gets.
    #[serde(default)]
    pub args: Vec<String>,
    /// Other file names it reads its instructions from, linked to AGENTS.md.
    #[serde(default)]
    pub context_files: Vec<String>,
    /// How it gets the briefing when it runs outside the AI folder (WMAST-007).
    #[serde(default)]
    pub briefing: Option<Wiring>,
    /// How it is told about `tetron-wm mcp` (WMAST-006).
    #[serde(default)]
    pub mcp: Option<Wiring>,
}

/// How an agent is handed something from outside its working folder (the
/// briefing, the MCP server): a file written in the AI folder from a named
/// template, extra arguments, and environment variables. In args and env,
/// `{{BRIEFING}}` (AGENTS.md), `{{AI_DIR}}`, `{{MCP_JSON}}` and `{{MCP_BIN}}`
/// are filled.
#[derive(Clone, Debug, Default, Deserialize, serde::Serialize, PartialEq)]
pub struct Wiring {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub env: std::collections::BTreeMap<String, String>,
}

/// An app's package name for each package manager the Store uses; an empty
/// field means that manager has no package for it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Packages {
    #[serde(default)]
    pub apt: String,
    #[serde(default)]
    pub dnf: String,
    #[serde(default)]
    pub pacman: String,
    #[serde(default)]
    pub brew: String,
}

impl Packages {
    /// Whether any distribution package manager (apt, dnf, pacman) has it.
    pub fn any_distro(&self) -> bool {
        !(self.apt.is_empty() && self.dnf.is_empty() && self.pacman.is_empty())
    }
}

fn optional_tier() -> String {
    "optional".into()
}

/// An alternate way to launch a catalogued app: same binary, different
/// arguments, shown as a separate launcher entry named `"<app name> <suffix>"`.
#[derive(Clone, Debug, Deserialize)]
pub struct Variant {
    /// Appended to the app's name to label the variant entry (e.g. "⚠️").
    pub suffix: String,
    /// Extra arguments passed to the binary for this variant.
    #[serde(default)]
    pub args: Vec<String>,
    /// When set, launching this variant asks for confirmation first (see
    /// `AppEntry::warn` / `launchwarn.rs`) — e.g. a flag that skips safety
    /// prompts in the wrapped tool.
    #[serde(default)]
    pub warn: Option<String>,
}

const CATALOG_JSON: &str = include_str!("../../../assets/catalog.json");

/// The catalog schema major this binary reads (`schema` in the file: the
/// integer major, or `"major.minor"`). A newer minor only adds fields.
pub const SCHEMA: u32 = 1;

/// A GitHub release asset to install from (its `release` field): `repo` and
/// the asset patterns per architecture, `*` matching the version.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Release {
    pub repo: String,
    #[serde(default)]
    pub amd64: String,
    #[serde(default)]
    pub arm64: String,
}

/// A curated install recipe for a catalogued app (its `recipe` field).
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Recipe {
    /// The shell command that installs the app.
    pub install: String,
    /// Install method ("brew", "cargo", "go", …) — informational.
    #[serde(default)]
    pub method: String,
    /// Whether this recipe was verified against the app's docs.
    #[serde(default)]
    pub verified: bool,
    /// Operating systems the app runs on (e.g. `["macos","linux"]`). Empty means
    /// "any/unknown" — shown everywhere.
    #[serde(default)]
    pub os: Vec<String>,
    /// Whether launching this app should first prompt for a working directory
    /// (true for coding agents that operate on a project tree).
    #[serde(default)]
    pub requires_cwd: bool,
    /// A one-paragraph setup tip shown in the Store's detail pane (e.g. "add
    /// models/providers with `hermes model` first").
    #[serde(default)]
    pub tip: String,
}

/// A parsed, checked catalog document.
#[derive(Debug, Deserialize)]
pub struct Catalog {
    /// The schema major ([`SCHEMA`]).
    #[serde(skip)]
    pub schema: u32,
    /// The release (`YYYY.MM.DD.N`); absent in the built-in copy.
    #[serde(default)]
    pub version: Option<String>,
    pub apps: Vec<CatalogApp>,
    /// The collections in order; empty in older catalogs.
    #[serde(default)]
    pub collections: Vec<Collection>,
    /// The suite installer's app list (assets/suite-apps.txt), carried whole.
    pub suite_apps: String,
}

/// The schema major of a catalog document, if it has one.
pub fn schema_major(text: &str) -> Option<u64> {
    // Only the one field is kept; the rest of the document is skipped as it is read, not
    // built into a tree (a tree of the whole catalog is several megabytes of heap).
    #[derive(serde::Deserialize)]
    struct Head {
        schema: Option<serde_json::Value>,
    }
    let v = serde_json::from_str::<Head>(text).ok()?.schema?;
    v.as_u64().or_else(|| v.as_str()?.split('.').next()?.parse().ok())
}

/// Parse and check a catalog document: it parses, its schema major is
/// [`SCHEMA`], it has apps, and its suite list has rows. `Err` says why not.
pub fn parse(text: &str) -> Result<Catalog, String> {
    // Valid JSON, checked without building a tree of it.
    serde_json::from_str::<serde::de::IgnoredAny>(text).map_err(|e| format!("not a catalog ({e})"))?;
    let schema = schema_major(text).ok_or("no schema number")?;
    if schema != SCHEMA as u64 {
        return Err(format!("schema {schema}, this tetron-wm reads {SCHEMA}"));
    }
    let mut c: Catalog = serde_json::from_str(text).map_err(|e| format!("bad catalog ({e})"))?;
    c.schema = SCHEMA;
    rename_desktop(&mut c);
    if c.apps.is_empty() {
        return Err("no apps".into());
    }
    if !c.suite_apps.lines().any(|l| !l.starts_with('#') && l.split(':').count() >= 3) {
        return Err("no suite app list".into());
    }
    Ok(c)
}

/// [`parse`], returning only the number of apps.
pub fn parse_count(text: &str) -> Result<usize, String> {
    parse(text).map(|c| c.apps.len())
}

/// Where the downloaded copy is kept ([`update::download_path`]).
pub fn cache_path() -> Option<std::path::PathBuf> {
    update::download_path()
}

/// `$XDG_DATA_HOME` when it is an absolute path, else `~/.local/share`.
pub(crate) fn data_home_dir() -> Option<std::path::PathBuf> {
    let xdg = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    xdg.filter(|p| p.is_absolute()).or_else(|| dirs::home_dir().map(|h| h.join(".local/share")))
}

/// Where this crate's log lines go; set by the embedding program at start.
static LOGGER: std::sync::RwLock<Option<fn(&str)>> = std::sync::RwLock::new(None);

/// Hand the crate a log function (tetron-wm: its debug log). Without one the
/// crate logs nothing.
pub fn set_logger(f: fn(&str)) {
    *LOGGER.write().unwrap() = Some(f);
}

fn log(msg: &str) {
    if let Some(f) = *LOGGER.read().unwrap() {
        f(msg);
    }
}

/// The catalog in use: the first usable copy in [`update::load_order`], else
/// the built-in one. Replaced by [`update::update`]; each replacement leaks the old one
/// (a few hundred KB per Update list press) so `&'static` borrows stay valid.
static ACTIVE: std::sync::RwLock<Option<&'static Catalog>> = std::sync::RwLock::new(None);

/// The modification time of [`cache_path`] when the catalog in use was read
/// or written, and when [`reload_if_changed`] last looked.
static SEEN: std::sync::Mutex<(Option<std::time::SystemTime>, Option<std::time::Instant>)> = std::sync::Mutex::new((None, None));

fn cache_mtime() -> Option<std::time::SystemTime> {
    cache_path().and_then(|p| std::fs::metadata(p).ok()).and_then(|m| m.modified().ok())
}

/// Re-read the catalog when another program (the standalone Store's Update
/// list) replaced [`cache_path`] since it was read; looks at most once a
/// second. True when the catalog in use changed (WMCAT-009).
pub fn reload_if_changed() -> bool {
    if cfg!(any(test, feature = "builtin-only")) {
        return false;
    }
    let mut seen = SEEN.lock().unwrap();
    if seen.1.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(1)) {
        return false;
    }
    seen.1 = Some(std::time::Instant::now());
    let now = cache_mtime();
    if now.is_none() || now == seen.0 {
        return false;
    }
    seen.0 = now;
    drop(seen);
    let (c, origin) = update::load(&update::load_order(), log);
    log(&format!("catalog: reloaded {} apps ({origin:?})", c.apps.len()));
    *ACTIVE.write().unwrap() = Some(Box::leak(Box::new(c)));
    true
}

fn builtin() -> Catalog {
    parse(CATALOG_JSON).expect("the built-in catalog passes its own checks")
}

fn active() -> &'static Catalog {
    if let Some(c) = *ACTIVE.read().unwrap() {
        return c;
    }
    // Tests read only the built-in copy (the builtin-only feature is on for
    // tetron-wm's tests), never a catalog the user downloaded.
    let files = if cfg!(any(test, feature = "builtin-only")) { Vec::new() } else { update::load_order() };
    let (c, origin) = update::load(&files, log);
    if origin != update::Origin::Builtin {
        log(&format!("catalog: {} apps ({origin:?})", c.apps.len()));
    }
    let c: &'static Catalog = Box::leak(Box::new(c));
    *ACTIVE.write().unwrap() = Some(c);
    SEEN.lock().unwrap().0 = cache_mtime();
    c
}

/// Make `c` the catalog in use (after [`update::save`]); its number of apps.
fn use_catalog(c: Catalog) -> usize {
    let n = c.apps.len();
    *ACTIVE.write().unwrap() = Some(Box::leak(Box::new(c)));
    SEEN.lock().unwrap().0 = cache_mtime();
    n
}

/// The suite installer's app list of the catalog in use (WMCAT-003).
pub fn suite_apps() -> &'static str {
    &active().suite_apps
}

/// The release of the catalog in use (`YYYY.MM.DD.N`), if it has one.
pub fn version() -> Option<&'static str> {
    active().version.as_deref()
}

/// The collections of the catalog in use, in order (ASCLI-003).
pub fn collections() -> &'static [Collection] {
    &active().collections
}

/// The collection that lists app `id` (ASCLI-003).
pub fn collection_of(id: &str) -> Option<&'static Collection> {
    collections().iter().find(|c| c.apps.iter().any(|a| a == id))
}

/// A collection's own apps, in order: collections stand alone.
pub fn collection_apps(name: &str) -> Vec<&'static str> {
    collections().iter().find(|c| c.name == name).map(|c| c.apps.iter().map(String::as_str).collect()).unwrap_or_default()
}

/// The collection of the tools tetron-wm's own features call and the tetron suite's terminal apps.
pub const TOOLS: &str = "tetron-wm-tools";

/// A collection's name as this crate knows it: older catalogs and every
/// suite list call tetron-wm-tools `desktop`.
pub fn collection_name(n: &str) -> &str {
    if n == "desktop" { TOOLS } else { n }
}

/// Older catalogs name tetron-wm-tools `desktop`: read it by its name.
fn rename_desktop(c: &mut Catalog) {
    let fix = |s: &mut String| *s = collection_name(s).to_string();
    for col in &mut c.collections {
        fix(&mut col.name);
        col.includes.iter_mut().for_each(fix);
        col.advises.iter_mut().for_each(fix);
    }
    for a in &mut c.apps {
        a.collection.iter_mut().for_each(fix);
    }
}

/// The Store category of the TetronOS suite, listed right after "All" (ASCAT-031).
pub const TETRONOS_CATEGORY: &str = "TetronOS";

/// Whether this system is TetronOS: the tetronos-core package is installed
/// (ASCAT-031). `TETRON_CATALOG_TETRONOS=1` or `0` overrides it, for tests.
pub fn on_tetronos() -> bool {
    match std::env::var("TETRON_CATALOG_TETRONOS").as_deref() {
        Ok("1") => true,
        Ok("0") => false,
        _ => deb_installed("tetronos-core"),
    }
}

/// Whether the Debian package `name` is installed (dpkg keeps a file list per
/// installed package; `:arch` names are tried for multi-arch packages).
pub fn deb_installed(name: &str) -> bool {
    let info = std::path::Path::new("/var/lib/dpkg/info");
    info.join(format!("{name}.list")).exists()
        || ["amd64", "arm64"].iter().any(|a| info.join(format!("{name}:{a}.list")).exists())
}

/// Whether the app is installed: its Debian package for `check = "deb:NAME"`,
/// the font check for `font=NAME` and `consolefonts`, else its command on
/// `$PATH` ([`is_installed`]), unless that is another program of the same name.
pub fn app_installed(app: &CatalogApp) -> bool {
    match app.deb_check() {
        Some(n) => deb_installed(n),
        None if !app.launchable() => presence::check_present(&app.check),
        None => is_installed(&app.bin) && !is_other_program(app, std::env::var_os("PATH").unwrap_or_default().as_os_str()),
    }
}

/// Whether the first `app.bin` on `path` is in one of the app's `not_in` directories
/// (ASCAT-032): that one would start, and it is not the app.
fn is_other_program(app: &CatalogApp, path: &std::ffi::OsStr) -> bool {
    if app.not_in.is_empty() {
        return false;
    }
    let real = |d: &std::path::Path| d.canonicalize().unwrap_or_else(|_| d.to_path_buf());
    std::env::split_paths(path)
        .find(|d| d.join(&app.bin).is_file())
        .is_some_and(|d| app.not_in.iter().any(|n| real(n.as_ref()) == real(&d)))
}

/// The current operating system as a recipe `os` token ("macos", "linux", …).
pub fn current_os() -> &'static str {
    std::env::consts::OS
}

/// Whether an app is applicable to the current OS (true unless its recipe lists
/// operating systems that exclude this one and no package for this OS exists).
/// The lists an app is shown as coming from (WMCAT-010), as display names:
/// the imported lists it is on, in merge order; "tetron" only when no
/// imported list has it (our own list annotates nearly every app, with
/// recipes and fixes, so naming it everywhere would say nothing).
pub fn listed_by(app: &CatalogApp) -> Vec<&'static str> {
    let mut v = Vec::new();
    for s in &app.sources {
        let name = match s.as_str() {
            "awesome-tuis" => "awesome-tuis",
            "terminaltrove" => "Terminal Trove",
            _ => continue,
        };
        if !v.contains(&name) {
            v.push(name);
        }
    }
    if v.is_empty() && app.sources.iter().any(|s| s == "tetron") {
        v.push("tetron");
    }
    v
}

/// Terminal web browsers that open a URL given as their argument, in the
/// order the Store tries them for a releases page (WMCAT-006).
pub const WEB_BROWSERS: [&str; 6] = ["tetron-ladybird", "tetron-browser", "w3m", "lynx", "links", "elinks"];

/// The releases page of an app with prebuilt binaries (WMCAT-006):
/// `https://github.com/<owner>/<repo>/releases/latest`, built only from a
/// homepage that is a GitHub repository root with plain owner and repository
/// names, because the link is echoed in the install shell.
pub fn releases_url(app: &CatalogApp) -> Option<String> {
    if !app.releases {
        return None;
    }
    let rest = app.homepage.strip_prefix("https://github.com/")?.trim_end_matches('/');
    let (owner, repo) = rest.split_once('/')?;
    let plain = |s: &str| !s.is_empty() && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    (plain(owner) && plain(repo)).then(|| format!("https://github.com/{owner}/{repo}/releases/latest"))
}

/// Whether an app is shown on this system: not when it is for TetronOS only
/// and this is not TetronOS (ASCAT-031), and not when its recipe lists
/// operating systems that exclude this one and no package for this OS exists.
pub fn runs_on_current_os(name: &str) -> bool {
    let Some(a) = catalog().iter().find(|a| a.name == name) else { return true };
    runs_here(a)
}

/// [`runs_on_current_os`] for an app already in hand: no search of the catalog by
/// name (a filter over the whole catalog was quadratic through that search).
pub fn runs_here(a: &CatalogApp) -> bool {
    if a.only_on == "tetronos" && !on_tetronos() {
        return false;
    }
    match &a.recipe {
        Some(r) if !r.os.is_empty() => {
            r.os.iter().any(|o| o == current_os()) || has_package_for(&a.pkg, current_os())
        }
        _ => true,
    }
}

/// Whether `p` names a package for a manager that runs on `os`: the
/// distribution managers on Linux, Homebrew on macOS and Linux.
pub fn has_package_for(p: &Packages, os: &str) -> bool {
    match os {
        "linux" => p.any_distro() || !p.brew.is_empty(),
        "macos" => !p.brew.is_empty(),
        _ => false,
    }
}

/// The catalog in use.
pub fn catalog() -> &'static [CatalogApp] {
    &active().apps
}

/// The curated install recipe for `name`, if one exists.
pub fn recipe(name: &str) -> Option<&'static Recipe> {
    catalog().iter().find(|a| a.name == name)?.recipe.as_ref()
}

/// Count of verified recipes (progress indicator).
pub fn verified_count() -> usize {
    catalog().iter().filter(|a| a.recipe.as_ref().is_some_and(|r| r.verified)).count()
}

/// Look up the category for a known app by its display name or binary.
pub fn category_for(name_or_bin: &str) -> Option<String> {
    catalog()
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(name_or_bin) || c.bin.eq_ignore_ascii_case(name_or_bin))
        .map(|c| c.category.clone())
}

/// Whether a known app wants a working-directory prompt on launch, by display
/// name or binary. `None` when the app isn't in the catalog (so callers can keep
/// an explicitly-configured flag instead of overriding it).
pub fn requires_cwd_for(name_or_bin: &str) -> Option<bool> {
    let c = catalog().iter().find(|c| {
        c.name.eq_ignore_ascii_case(name_or_bin) || c.bin.eq_ignore_ascii_case(name_or_bin)
    })?;
    Some(recipe(&c.name).map(|r| r.requires_cwd).unwrap_or(false))
}

/// Whether a known app is a CLI tool (not a persistent TUI), by display name or
/// binary. Apps not in the catalog default to `false` (unknown apps launch as-is).
pub fn is_cli(name_or_bin: &str) -> bool {
    catalog()
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(name_or_bin) || c.bin.eq_ignore_ascii_case(name_or_bin))
        .map(|c| c.cli)
        .unwrap_or(false)
}

/// Whether a bare launch of `command` (a name or a path) must be given a start
/// URL because the app would otherwise print its usage and exit.
pub fn needs_url(command: &str) -> bool {
    let base = command.rsplit('/').next().unwrap_or(command);
    catalog().iter().any(|c| c.needs_url && c.bin.eq_ignore_ascii_case(base))
}

/// Whether a bare launch of `command` (a name or a path) needs root (ASCAT-033).
pub fn needs_root(command: &str) -> bool {
    let base = command.rsplit('/').next().unwrap_or(command);
    catalog().iter().any(|c| c.needs_root && c.bin.eq_ignore_ascii_case(base))
}

/// The shell script that runs `command` as root (ASCAT-033), for `sh -c`. `name` is the
/// app's name for the messages.
pub fn root_script(name: &str, command: &str, args: &[String]) -> String {
    let q = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let args: String = args.iter().map(|a| format!(" {}", q(a))).collect();
    format!(
        r#"n={name}; c={command}; PATH="$PATH:/usr/sbin:/sbin"; p=$(command -v -- "$c") || p=$c
if [ "$(id -u)" -eq 0 ] || [ -u "$p" ] || getcap "$p" 2>/dev/null | grep -q .; then as=
elif command -v sudo >/dev/null; then as=sudo
elif command -v doas >/dev/null; then as=doas
else printf '%s needs administrator rights, and neither sudo nor doas is installed.\nPress Enter to close. ' "$n"; read -r _; exit 1; fi
[ -z "$as" ] || printf '%s needs administrator rights. %s may ask for your password.\n' "$n" "$as"
$as "$p"{args}; s=$?
case $s in 0|130) ;; *) printf '\n%s ended with an error (exit %s). Press Enter to close. ' "$n" "$s"; read -r _ ;; esac
exit $s"#,
        name = q(name),
        command = q(command),
    )
}

/// Cached set of `$PATH` executable names. `None` until first use; replaced by
/// [`refresh_installed`] after an install so newly-added binaries are detected
/// without restarting the daemon.
static BINS: std::sync::RwLock<Option<HashSet<String>>> = std::sync::RwLock::new(None);

/// Snapshot of the current `$PATH` executables (scanning + caching on first use).
fn path_bins() -> HashSet<String> {
    if let Some(set) = BINS.read().unwrap().clone() {
        return set;
    }
    let set = path_executables();
    *BINS.write().unwrap() = Some(set.clone());
    set
}

/// Re-scan `$PATH`, replacing the cache. Call after an install completes so the
/// store and launcher pick up the newly-installed binary.
pub fn refresh_installed() {
    *BINS.write().unwrap() = Some(path_executables());
}

/// Whether an executable `bin` is present on `$PATH`.
pub fn is_installed(bin: &str) -> bool {
    // Check the cache in place: this runs per candidate per frame while a tray
    // popover is open, so it must not clone the whole set.
    if let Some(set) = BINS.read().unwrap().as_ref() {
        return set.contains(&bin.to_lowercase());
    }
    path_bins().contains(&bin.to_lowercase())
}

/// The executables on `$PATH` (lower case), scanned on first use and cached
/// until [`refresh_installed`].
pub fn installed_bins() -> HashSet<String> {
    path_bins()
}

/// Replace the `$PATH` scan with `bins` (`None`: scan again on next use).
/// For tests of code that depends on what is installed.
pub fn set_installed_bins(bins: Option<HashSet<String>>) {
    *BINS.write().unwrap() = bins;
}

/// The set of executable names found across `$PATH` (lowercased), scanned once.
fn path_executables() -> HashSet<String> {
    let mut set = HashSet::new();
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    if let Ok(name) = entry.file_name().into_string() {
                        set.insert(name.to_lowercase());
                    }
                }
            }
        }
    }
    set
}

/// Set in the environment when [`add_user_bin_to_path`] had to add
/// `~/.local/bin`: the shell this was started from does not have it.
pub const USER_BIN_ADDED: &str = "TETRON_USER_BIN_ADDED";

/// The folders apps install into besides the system's (ASSTO-004), in the
/// order they are searched: `~/.local/bin` (the Store's own, uv and pipx),
/// Go's, cargo's and Homebrew's. `var` reads an environment variable.
pub fn app_dirs(home: &std::path::Path, var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Vec<std::path::PathBuf> {
    use std::path::PathBuf;
    let set = |k: &str| var(k).filter(|v| !v.is_empty());
    let mut v = vec![home.join(".local/bin")];
    v.extend(set("GOBIN").map(PathBuf::from));
    match set("GOPATH") {
        Some(p) => v.extend(std::env::split_paths(&p).map(|d| d.join("bin"))),
        None => v.push(home.join("go/bin")),
    }
    v.push(set("CARGO_HOME").map_or_else(|| home.join(".cargo"), PathBuf::from).join("bin"));
    v.extend(["/opt/homebrew/bin", "/home/linuxbrew/.linuxbrew/bin"].map(PathBuf::from));
    v.push(home.join(".linuxbrew/bin"));
    // A relative entry would depend on the folder a program is started in.
    v.retain(|d| d.is_absolute());
    v
}

/// `path` with the `dirs` it lacks appended, else `None`. Appended, never
/// put first: nothing in them replaces a command of the system. Folders that
/// do not exist yet are added too, since an install can make them later.
pub fn path_with_dirs(path: Option<&std::ffi::OsStr>, dirs: &[std::path::PathBuf]) -> Option<std::ffi::OsString> {
    let mut all: Vec<std::path::PathBuf> = path.map(|p| std::env::split_paths(p).collect()).unwrap_or_default();
    let before = all.len();
    for d in dirs {
        if !all.contains(d) {
            all.push(d.clone());
        }
    }
    if all.len() == before {
        return None;
    }
    std::env::join_paths(all).ok()
}

/// Apply [`path_with_dirs`] with [`app_dirs`] to this process, so the app scan
/// and every child (terminals, the ✦ Assistant, Settings scripts) find apps
/// where they are. A login that starts tetron-wm before `~/.profile` runs (the
/// TetronOS console session), or one that began before a folder existed, lacks
/// even `~/.local/bin`. Called first thing in `main`, before any thread starts.
pub fn add_user_bin_to_path() {
    let Some(home) = dirs::home_dir() else { return };
    let path = std::env::var_os("PATH");
    let dirs = app_dirs(&home, |k| std::env::var_os(k));
    if !path.as_deref().is_some_and(|p| std::env::split_paths(p).any(|d| d == dirs[0])) {
        std::env::set_var(USER_BIN_ADDED, "1");
    }
    if let Some(p) = path_with_dirs(path.as_deref(), &dirs) {
        std::env::set_var("PATH", p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ASCAT-033: the script with stand-ins for id, sudo and the app.
    #[cfg(unix)]
    #[test]
    fn root_script_runs_the_app_with_sudo() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("tetron-catalog-root-{}", std::process::id()));
        let exe = |dir: &std::path::Path, name: &str, body: &str, mode: u32| {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(name), format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(dir.join(name), std::fs::Permissions::from_mode(mode)).unwrap();
        };
        let (base, with_sudo, with_doas, as_root) = (root.join("base"), root.join("sudo"), root.join("doas"), root.join("root"));
        exe(&base, "id", "echo 1000", 0o755);
        exe(&base, "grep", "exit 1", 0o755);
        exe(&base, "my app", "echo \"ran:$0:$*\"", 0o755);
        exe(&base, "broken", "exit 3", 0o755);
        exe(&with_sudo, "sudo", "echo sudo; exec \"$@\"", 0o755);
        exe(&with_doas, "doas", "echo doas; exec \"$@\"", 0o755);
        exe(&as_root, "id", "echo 0", 0o755);
        // PATH is set inside the script's shell so /usr/sbin, which it adds, is the only system one.
        let run = |dirs: &[&std::path::Path], cmd: &str, args: &[&str]| {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            let script = root_script("It's", cmd, &args).replace(":/usr/sbin:/sbin", "");
            let o = std::process::Command::new("/bin/sh")
                .args(["-c", &script])
                .env("PATH", std::env::join_paths(dirs).unwrap())
                .stdin(std::process::Stdio::null())
                .output()
                .unwrap();
            (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned())
        };
        let app = base.join("my app").display().to_string();
        let (code, out) = run(&[&with_sudo, &with_doas, &base], "my app", &["a b", "c'd"]);
        assert_eq!(code, Some(0), "{out}");
        assert!(out.contains("It's needs administrator rights. sudo may ask"), "{out}");
        assert!(out.ends_with(&format!("sudo\nran:{app}:a b c'd\n")), "the full path, no pause after success: {out}");
        assert!(run(&[&with_doas, &base], "my app", &[]).1.contains("doas\nran:"));
        let (code, out) = run(&[&as_root, &with_sudo, &base], "my app", &[]);
        assert_eq!((code, out.as_str()), (Some(0), format!("ran:{app}:\n").as_str()), "root runs it directly");
        let (code, out) = run(&[&with_sudo, &base], "broken", &[]);
        assert!(code == Some(3) && out.contains("It's ended with an error (exit 3). Press Enter"), "{out}");
        let (code, out) = run(&[&base], "my app", &[]);
        assert!(code == Some(1) && out.contains("neither sudo nor doas"), "{out}");
        std::fs::set_permissions(base.join("my app"), std::fs::Permissions::from_mode(0o4755)).unwrap();
        assert!(!run(&[&with_sudo, &base], "my app", &[]).1.contains("sudo"), "setuid needs no sudo");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn needs_root_is_by_command() {
        assert!(needs_root("iftop") && needs_root("/usr/sbin/iftop"));
        assert!(!needs_root("htop") && !needs_root("no-such-app"));
        assert!(catalog().iter().all(|a| !(a.needs_root && a.cli)), "a command-line tool gets its help and a shell");
    }

    /// ASCAT-032: a command in a `not_in` directory is another program, unless a copy
    /// elsewhere comes first on PATH.
    #[cfg(unix)]
    #[test]
    fn a_program_of_the_same_name_is_not_the_app() {
        let root = std::env::temp_dir().join(format!("tetron-catalog-not-in-{}", std::process::id()));
        let (sys, own, empty) = (root.join("sys"), root.join("own"), root.join("empty"));
        for d in [&sys, &own, &empty] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(sys.join("edit"), "").unwrap();
        std::fs::write(own.join("edit"), "").unwrap();
        let link = root.join("link");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&sys, &link).unwrap();
        let mut app = catalog().iter().find(|a| a.id == "edit").expect("edit in the catalog").clone();
        assert_eq!(app.not_in, ["/usr/bin"]);
        app.not_in = vec![sys.display().to_string()];
        let other = |app: &CatalogApp, dirs: &[&std::path::Path]| is_other_program(app, &std::env::join_paths(dirs).unwrap());
        assert!(other(&app, &[&sys]));
        assert!(other(&app, &[&empty, &link, &own]), "through a link, as /bin is");
        assert!(!other(&app, &[&own, &sys]), "the app comes first");
        assert!(!other(&app, &[&empty]));
        app.not_in.clear();
        assert!(!other(&app, &[&sys]), "no not_in: any copy is the app");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// ASCAT-031: the TetronOS suite apps, the metapackages' dpkg check and
    /// TetronOS-only flag, and tetron-browser and tetron-ladybird listed in Web too.
    #[test]
    fn tetronos_suite_fields() {
        let by = |n: &str| catalog().iter().find(|a| a.name == n).unwrap_or_else(|| panic!("{n} in the catalog"));
        for n in ["casttui", "tetron", "tetron-tui", "tetron-bmctui", "tetron-amttui", "tetron-netboot", "tetron-camera", "tetron-appstore", "tetron-browser", "tetron-ladybird", "tetron-stt"] {
            let a = by(n);
            assert_eq!(a.category, TETRONOS_CATEGORY, "{n}");
            assert!(a.launchable() && a.only_on.is_empty(), "{n}");
            assert!(a.recipe.as_ref().is_some_and(|r| r.verified), "{n} installs off TetronOS");
        }
        for n in ["tetronos-firmware", "tetronos-sound", "tetronos-desktop"] {
            let a = by(n);
            assert_eq!((a.deb_check(), a.only_on.as_str()), (Some(n), "tetronos"));
            assert!(!a.launchable());
        }
        let b = by("tetron-browser");
        assert!(b.in_category("TetronOS") && b.in_category("Web") && !b.in_category("Games"));
        let l = by("tetron-ladybird");
        assert!(l.in_category("TetronOS") && l.in_category("Web"));
        assert_eq!(by("tetron").deb_check(), None);
    }

    /// ASSTO-004: the folders of Go, cargo and Homebrew are searched, after
    /// the system's, and the variables that move them are followed.
    #[test]
    fn app_dirs_are_appended_once() {
        let h = std::path::Path::new("/home/u");
        let plain = app_dirs(h, |_| None);
        let p = path_with_dirs(Some(std::ffi::OsStr::new("/usr/bin:/bin")), &plain).unwrap();
        assert_eq!(
            p,
            "/usr/bin:/bin:/home/u/.local/bin:/home/u/go/bin:/home/u/.cargo/bin:/opt/homebrew/bin:/home/linuxbrew/.linuxbrew/bin:/home/u/.linuxbrew/bin"
        );
        assert_eq!(path_with_dirs(Some(&p), &plain), None, "nothing twice");
        let some = path_with_dirs(Some(std::ffi::OsStr::new("/home/u/go/bin:/usr/bin")), &plain).unwrap();
        assert!(some.to_str().unwrap().starts_with("/home/u/go/bin:/usr/bin:/home/u/.local/bin:/home/u/.cargo/bin"), "{some:?}");
        let moved = app_dirs(h, |k| match k {
            "GOPATH" => Some("/a:/b".into()),
            "CARGO_HOME" => Some("/c".into()),
            "GOBIN" => Some("relative".into()),
            _ => None,
        });
        let moved: Vec<_> = moved.iter().map(|d| d.to_str().unwrap()).collect();
        assert_eq!(moved[..4], ["/home/u/.local/bin", "/a/bin", "/b/bin", "/c/bin"]);
    }

    #[test]
    fn common_editors_are_catalogued_so_the_launcher_lists_them() {
        // Detection lists only catalogued apps: an installed vim, nano or
        // nvim must be in the catalog, in Editors, to reach Launcher > Editors.
        for bin in ["vim", "nvim", "nano"] {
            let c = catalog().iter().find(|c| c.bin == bin).unwrap_or_else(|| panic!("{bin} must be in the catalog"));
            assert_eq!(c.category, "Editors", "{bin}");
            assert!(!c.cli, "{bin} is a full-screen editor, not a command that prints and exits");
            assert!(c.pkg.any_distro(), "{bin} installs through the Store with the host package manager");
        }
    }

    /// The built-in catalog is the merged document: it passes the same checks
    /// a download must pass, recipes are folded in, and the suite list rides
    /// along (WMCAT-002, WMCAT-003).
    #[test]
    fn builtin_catalog_is_one_checked_document_with_recipes_tiers_and_sets() {
        let c = parse(CATALOG_JSON).expect("built-in passes");
        assert_eq!(c.schema, SCHEMA);
        assert!(c.apps.len() > 600);
        assert!(c.apps.iter().filter(|a| a.recipe.is_some()).count() > 600);
        assert!(c.apps.iter().all(|a| ["default", "recommended", "optional"].contains(&a.tier.as_str())), "tiers");
        let tmux = c.apps.iter().find(|a| a.bin == "tmux").expect("tmux");
        assert_eq!((tmux.set.as_deref(), tmux.tier.as_str()), (Some("essentials"), "default"));
        let lazygit = c.apps.iter().find(|a| a.bin == "lazygit").expect("lazygit");
        assert_eq!((lazygit.set.as_deref(), lazygit.tier.as_str()), (Some("recommended"), "recommended"));
        assert_eq!(c.suite_apps, include_str!("../../../assets/suite-apps.txt"));
        assert!(recipe("Claude Code").is_some_and(|r| r.requires_cwd));
    }

    /// A download is refused unless it is a catalog of the schema this binary
    /// reads, with apps and a suite list (WMCAT-004).
    #[test]
    fn parse_refuses_other_schemas_empty_lists_and_garbage() {
        let doc = |schema: u32, apps: &str, suite: &str| format!(r#"{{"schema":{schema},"apps":[{apps}],"suite_apps":"{suite}"}}"#);
        let app = r#"{"name":"x","bin":"x","category":"c","description":"d","homepage":"h"}"#;
        let suite = "desktop:apps:x:x:x:x:x\\n";
        assert_eq!(parse_count(&doc(SCHEMA, app, suite)), Ok(1));
        assert!(parse(&doc(SCHEMA + 1, app, suite)).unwrap_err().contains("schema"));
        assert_eq!(parse(&doc(SCHEMA, "", suite)).unwrap_err(), "no apps");
        assert_eq!(parse(&doc(SCHEMA, app, "# only a comment")).unwrap_err(), "no suite app list");
        assert!(parse("<html>404</html>").is_err());
        assert!(parse(r#"[{"name":"old bare list"}]"#).unwrap_err().contains("schema"));
        let c = parse(&doc(SCHEMA, app, suite)).unwrap();
        assert_eq!((c.apps[0].tier.as_str(), c.apps[0].set.is_none()), ("optional", true));
        assert!(c.collections.is_empty() && c.apps[0].status.is_none(), "older catalogs");
        let minor = doc(SCHEMA, app, suite).replacen("\"schema\":1", "\"schema\":\"1.3\"", 1);
        assert_eq!(parse(&minor).unwrap().schema, SCHEMA);
        assert_eq!(schema_major(&minor.replace("1.3", "2.0")), Some(2));
    }

    /// An older catalog's desktop collection is read as tetron-wm-tools,
    /// its includes chain as what each advises.
    #[test]
    fn older_catalog_desktop_is_tetron_wm_tools() {
        let text = r#"{"schema":1,"apps":[{"name":"x","bin":"x","category":"c","description":"d","homepage":"h","collection":"desktop"}],
            "collections":[{"name":"desktop","apps":["x"]},{"name":"essentials","includes":"desktop","apps":[]}],
            "suite_apps":"desktop:apps:x:x:x:x:x\n"}"#;
        let c = parse(text).unwrap();
        assert_eq!(c.collections[0].name, TOOLS);
        assert_eq!(c.collections[1].includes.as_deref(), Some(TOOLS));
        assert_eq!(c.apps[0].collection.as_deref(), Some(TOOLS));
        assert_eq!((collection_name("desktop"), collection_name("extras")), (TOOLS, "extras"));
    }

    /// ASCLI-003: the collections in order, each standing alone with what it
    /// advises, and an app's collection by id.
    #[test]
    fn collections_and_collection_of() {
        let names: Vec<&str> = collections().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["tetron-wm-tools", "essentials", "recommended", "extras"]);
        assert!(collections().iter().all(|c| c.includes.is_none()));
        assert_eq!(collection_of("lazygit").map(|c| c.name.as_str()), Some("recommended"));
        assert_eq!(collection_of("zed"), None);
        let lazygit = catalog().iter().find(|a| a.id == "lazygit").unwrap();
        assert_eq!(lazygit.collection.as_deref(), Some("recommended"));
        let all = collection_apps("recommended");
        assert!(all.contains(&"lazygit") && !all.contains(&"git"), "its own apps only");
        assert!(collection_apps("nope").is_empty());
        assert_eq!(collections()[2].advised(), ["essentials", "tetron-wm-tools"]);
        assert!(collections()[0].advised().is_empty());
        let c = Collection { name: "x".into(), advises: vec!["essentials".into()], includes: Some("tetron-wm-tools".into()), ..Default::default() };
        assert_eq!(c.advised(), ["essentials"]);
    }

    #[test]
    fn status_results_and_health() {
        let s: Status = serde_json::from_str(r#"{"debian-13":"ok","ubuntu-24.04":"fail","health":["archived"]}"#).unwrap();
        assert_eq!((s.passed(), s.failed(), s.health.clone()), (vec!["debian-13"], vec!["ubuntu-24.04"], vec!["archived".to_string()]));
    }

    /// WMCAT-010: imported lists by display name, deduplicated, in merge
    /// order; tetron only for an app no imported list has.
    #[test]
    fn listed_by_names_imported_lists_and_tetron_only_alone() {
        let app = |src: &str| -> CatalogApp {
            serde_json::from_str(&format!(r#"{{"name":"x","bin":"x","category":"c","description":"d","homepage":"h","sources":{src}}}"#)).unwrap()
        };
        assert_eq!(listed_by(&app(r#"["awesome-tuis","terminaltrove","tetron","tetron"]"#)), ["awesome-tuis", "Terminal Trove"]);
        assert_eq!(listed_by(&app(r#"["terminaltrove","tetron"]"#)), ["Terminal Trove"]);
        assert_eq!(listed_by(&app(r#"["tetron"]"#)), ["tetron"]);
        assert!(listed_by(&app("[]")).is_empty(), "older catalogs carry no sources");
        let n = catalog().iter().filter(|a| listed_by(a) == ["tetron"]).count();
        assert!(n > 10 && n < 250, "our own additions (collection members included): {n}");
    }
}