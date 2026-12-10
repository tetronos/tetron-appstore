//! What of a collection is on this machine: the suite list's lines parsed,
//! each line's check run, the missing apps listed. Moved from tetron-wm
//! (`packaging.rs`) so the Store, Settings and the CLI share one answer.

use std::path::{Path, PathBuf};

/// One line of the suite list (`assets/suite-apps.txt`).
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// `collection:group:check:apt:dnf:pacman:brew`: a package per manager.
    Pkg { collection: String, group: String, check: String, apt: String, dnf: String, pacman: String, brew: String },
    /// `collection:script:name`: an app with its own install steps.
    Script { collection: String, name: String },
    /// `collection:release:check:repo:amd64:arm64`: a GitHub release asset.
    Release { collection: String, check: String, repo: String, amd64: String, arm64: String },
}

impl Line {
    pub fn collection(&self) -> &str {
        match self {
            Line::Pkg { collection, .. } | Line::Script { collection, .. } | Line::Release { collection, .. } => collection,
        }
    }
}

/// The lines of a suite list; comments, blanks and short lines are skipped.
/// The first field is the collection (suite installers read desktop as
/// essentials; here it is tetron-wm-tools, its own collection).
pub fn parse(list: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for l in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let f: Vec<&str> = l.split(':').collect();
        let c = crate::collection_name(f[0]).to_string();
        let s = |i: usize| f.get(i).unwrap_or(&"").to_string();
        match f.get(1).copied() {
            Some("script") if f.len() >= 3 => out.push(Line::Script { collection: c, name: s(2) }),
            Some("release") if f.len() >= 6 => {
                out.push(Line::Release { collection: c, check: s(2), repo: s(3), amd64: s(4), arm64: s(5) })
            }
            Some(_) if f.len() >= 7 => {
                out.push(Line::Pkg { collection: c, group: s(1), check: s(2), apt: s(3), dnf: s(4), pacman: s(5), brew: s(6) })
            }
            _ => {}
        }
    }
    out
}

/// What applies on this machine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Host {
    pub linux: bool,
    /// A desktop session (X11 or Wayland): the gui lines apply.
    pub graphical: bool,
    /// A mouse device: gpm applies.
    pub mouse: bool,
    /// tetron-wm is the deb, which ships the helper scripts.
    pub packaged: bool,
    /// The package manager: `apt`, `dnf`, `pacman`, `brew`, or empty.
    pub pm: &'static str,
}

impl Host {
    pub fn probe() -> Host {
        let set = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
        Host {
            linux: cfg!(target_os = "linux"),
            graphical: set("DISPLAY") || set("WAYLAND_DISPLAY"),
            mouse: Path::new("/dev/input/mice").exists(),
            packaged: crate::deb_installed("tetron-wm"),
            pm: if cfg!(target_os = "macos") {
                if crate::is_installed("brew") { "brew" } else { "" }
            } else {
                ["apt-get", "dnf", "pacman"].into_iter().find(|c| crate::is_installed(c)).map_or("", |c| c.trim_end_matches("-get"))
            },
        }
    }
}

/// How an app of a collection installs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// With the host's package manager (`pkg`).
    Package,
    /// With its own steps (install-script-app.sh NAME).
    Script,
    /// From its GitHub release (install-script-app.sh release ...).
    Release,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Package => "package",
            Kind::Script => "script",
            Kind::Release => "release",
        }
    }
}

/// One app of a collection on this host: its name, the package to install
/// with the host's manager (empty when it has none or for scripts and
/// releases), how it installs, its collection and whether it is present.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// The collection member's id (the catalog's app id); the key until
    /// [`rows_here`] resolves it.
    pub id: String,
    /// Its key in the suite list: the check command or the script name.
    pub name: String,
    pub pkg: String,
    pub kind: Kind,
    pub collection: String,
    pub present: bool,
}

/// The apps of `lines` in one of `collections` that apply on `host`, each
/// with what `present` says. Services never count: they are a separate,
/// default-no choice; gui lines need a desktop session, gpm a mouse. A
/// package line whose app also has a release line comes once, as the
/// package, with the release as its fallback.
pub fn rows(lines: &[Line], collections: &[&str], host: &Host, present: &dyn Fn(&str) -> bool) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for line in lines.iter().filter(|l| collections.contains(&l.collection())) {
        let collection = line.collection().to_string();
        match line {
            Line::Script { name, .. } => {
                let (name, check) = match name.as_str() {
                    "helpers" if host.packaged => continue,
                    "helpers" => ("helpers", "tetron-wm-startpage"),
                    n => (n, n),
                };
                out.push(Row { id: name.to_string(), name: name.to_string(), pkg: String::new(), kind: Kind::Script, collection, present: present(check) });
            }
            Line::Release { check, .. } => {
                if !host.linux || out.iter().any(|r| r.name == *check && r.collection == collection) {
                    continue;
                }
                out.push(Row { id: check.clone(), name: check.clone(), pkg: String::new(), kind: Kind::Release, collection, present: present(check) });
            }
            Line::Pkg { group, check, apt, dnf, pacman, brew, .. } => {
                if group == "services" || (group == "gui" && !host.graphical) || (check == "gpm" && !host.mouse) {
                    continue;
                }
                let pkg = match host.pm {
                    "apt" => apt,
                    "dnf" => dnf,
                    "pacman" => pacman,
                    "brew" => brew,
                    _ => "",
                };
                // No name on this platform and no release: nothing installs it here.
                let names = if host.linux { [apt, dnf, pacman] } else { [brew, brew, brew] };
                let has_release = lines.iter().any(|l| matches!(l, Line::Release { check: c, collection: lc, .. } if c == check && *lc == collection));
                if names.iter().all(|n| n.is_empty()) && !has_release {
                    continue;
                }
                out.push(Row { id: check.clone(), name: check.clone(), pkg: pkg.to_string(), kind: Kind::Package, collection, present: present(check) });
            }
        }
    }
    out
}

/// The apps of `lines` in one of `collections` that are missing on `host`.
pub fn missing(lines: &[Line], collections: &[&str], host: &Host, present: &dyn Fn(&str) -> bool) -> Vec<Row> {
    rows(lines, collections, host, present).into_iter().filter(|r| !r.present).collect()
}

/// [`rows`] for this machine and the catalog in use (runs the checks, so
/// not per frame).
pub fn rows_here(collections: &[&str]) -> Vec<Row> {
    let mut r = rows(&parse(crate::suite_apps()), collections, &Host::probe(), &check_present);
    for row in &mut r {
        if let Some(c) = crate::collections().iter().find(|c| c.name == row.collection) {
            row.id = c.id_of(&row.name).to_string();
        }
    }
    r
}

/// The XDG data directories (`XDG_DATA_DIRS`, its default when unset).
fn data_dirs() -> Vec<PathBuf> {
    let v = std::env::var_os("XDG_DATA_DIRS").filter(|v| !v.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::env::split_paths(&v).filter(|d| d.is_absolute()).collect()
}

/// Whether a file whose name starts with `prefix` is in one of `dirs` or
/// their subdirectories, at most `depth` levels down.
fn has_file_with_prefix(dirs: &[PathBuf], prefix: &str, depth: u8) -> bool {
    dirs.iter().any(|d| {
        std::fs::read_dir(d).is_ok_and(|rd| {
            rd.flatten().any(|e| {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    depth > 0 && has_file_with_prefix(&[e.path()], prefix, depth - 1)
                } else {
                    e.file_name().to_string_lossy().starts_with(prefix)
                }
            })
        })
    })
}

/// Whether a check of the suite list holds here: a command on PATH, in
/// ~/.local/bin, /usr/sbin or /sbin, alternatives with `|`, `font=NAME`,
/// `consolefonts`, `nerd-font`, or `deb=NAME` (the Debian package is
/// installed; `deb:NAME` in an app file, `:` separating the list's fields).
pub fn check_present(check: &str) -> bool {
    if check.contains('|') {
        return check.split('|').any(check_present);
    }
    let fonts = |pattern: &str| {
        std::process::Command::new("fc-list")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&pattern.to_lowercase()))
    };
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let font_dirs = || data_dirs().into_iter().map(|d| d.join("fonts")).collect::<Vec<_>>();
    match check {
        "consolefonts" => {
            let mut d: Vec<PathBuf> = data_dirs().into_iter().map(|d| d.join("consolefonts")).collect();
            d.push(PathBuf::from("/usr/lib/kbd/consolefonts"));
            has_file_with_prefix(&d, "", 0)
        }
        "nerd-font" => fonts("nerd font").unwrap_or_else(|| {
            has_file_with_prefix(&[home.join(".local/share/fonts")], "SymbolsNerdFont", 0)
                || has_file_with_prefix(&font_dirs(), "SymbolsNerdFont", 3)
        }),
        c if c.starts_with("deb=") || c.starts_with("deb:") => crate::deb_installed(&c[4..]),
        c if c.starts_with("font=") => fonts(&c[5..]).unwrap_or_else(|| has_file_with_prefix(&font_dirs(), "DejaVuSansMono", 3)),
        // The suite's yt-dlp is the uv one: a distribution's copy falls behind the sites.
        "yt-dlp" => home.join(".local/bin/yt-dlp").is_file(),
        // /usr/sbin and /sbin: a normal user's PATH lacks them on Debian and Ubuntu.
        c => {
            crate::is_installed(c)
                || [home.join(".local/bin"), PathBuf::from("/usr/sbin"), PathBuf::from("/sbin")].iter().any(|d| d.join(c).is_file())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "# comment\n\
essentials:apps:mpv:mpv:mpv:mpv:mpv\n\
essentials:gui:xclip:xclip:xclip:xclip:\n\
essentials:apps:gpm:gpm:gpm:gpm:\n\
essentials:services:sshd:openssh-server:openssh-server:openssh:\n\
desktop:apps:htop:htop:htop:htop:htop\n\
essentials:script:helpers\n\
essentials:script:fresh\n\
recommended:release:glow:charmbracelet/glow:glow_*_amd64.deb:glow_*_arm64.deb\n\
recommended:apps:jq:jq:jq:jq:jq\n\
recommended:apps:fastfetch:fastfetch:::fastfetch\n\
recommended:release:fastfetch:fastfetch-cli/fastfetch:ff-amd64.deb:ff-aarch64.deb\n\
short:line\n";

    fn names(m: Vec<Row>) -> Vec<String> {
        m.into_iter().map(|m| m.name).collect()
    }

    #[test]
    fn parse_reads_three_formats() {
        let l = parse(LIST);
        assert_eq!(l.len(), 11);
        assert_eq!(l[4].collection(), "tetron-wm-tools");
        assert_eq!(l[6], Line::Script { collection: "essentials".into(), name: "fresh".into() });
        assert!(matches!(&l[7], Line::Release { check, repo, .. } if check == "glow" && repo == "charmbracelet/glow"));
    }

    #[test]
    fn nothing_present_lists_per_collection_and_host() {
        let l = parse(LIST);
        let h = Host { linux: true, graphical: false, mouse: false, packaged: true, pm: "apt" };
        assert_eq!(names(missing(&l, &["essentials"], &h, &|_| false)), ["mpv", "fresh"]);
        let h = Host { linux: true, graphical: true, mouse: true, packaged: false, pm: "apt" };
        assert_eq!(names(missing(&l, &["essentials", "tetron-wm-tools"], &h, &|_| false)), ["mpv", "xclip", "gpm", "htop", "helpers", "fresh"]);
    }

    #[test]
    fn release_lines_count() {
        let l = parse(LIST);
        let h = Host { linux: true, ..Host::default() };
        let m = missing(&l, &["recommended"], &h, &|c| c != "glow");
        assert_eq!(m, [Row { id: "glow".into(), name: "glow".into(), pkg: String::new(), kind: Kind::Release, collection: "recommended".into(), present: false }]);
        // A package with a release fallback comes once, as the package; on
        // dnf it has no package name, only the release.
        let h = Host { linux: true, pm: "dnf", ..Host::default() };
        let r = rows(&l, &["recommended"], &h, &|_| true);
        let ff: Vec<_> = r.iter().filter(|r| r.name == "fastfetch").collect();
        assert_eq!((ff.len(), ff[0].kind, ff[0].pkg.as_str()), (1, Kind::Package, ""));
    }

    #[test]
    fn brew_names_off_linux() {
        let l = parse(LIST);
        assert_eq!(names(missing(&l, &["essentials"], &Host::default(), &|_| false)), ["mpv", "helpers", "fresh"]);
    }

    #[test]
    fn alternatives_and_sbin() {
        assert!(check_present("no-such-cmd-x|sh"));
        assert!(!check_present("no-such-cmd-x|no-such-cmd-y"));
    }

    #[test]
    fn deb_check_reads_the_package_state() {
        assert!(!check_present("deb=no-such-package-x"));
        assert!(!check_present("deb:no-such-package-x"));
        assert_eq!(check_present("deb=coreutils"), crate::deb_installed("coreutils"));
    }
}
