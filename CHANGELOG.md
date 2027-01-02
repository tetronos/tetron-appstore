# Changelog

All notable changes to tetron-appstore. The version follows the tetron core minor (0.17.x).

## [Unreleased]

### Added
- tetron-camera, your webcam in the terminal, in the TetronOS category and in the tetron-wm-tools collection.

## [0.17.0] — 2027-01-01

### Changed
- The version follows tetron core 0.17. The app list of 0.17 is separate from the one of 0.16, which stays as it is.
- The tetron-wm-tools collection includes the tetron suite's terminal apps tetron-tui, tetron-bmctui, tetron-amttui, tetron-netboot and tetron-stt, and the casting tools casttui and catt, which were in recommended.
- dfdu, which shows what fills the disk and what is safe to remove, is in essentials (it was in extras).
- ai-mode is in extras (it was in recommended): Google's AI is easy to use in tetron-ladybird now.
- Caligula, which writes an ISO to a USB stick and checks the copy, is in recommended and installs from its release; before, it needed Homebrew.

### Fixed
- Apps installed with Go or cargo are found: they now go to `~/.local/bin`, as do npm ones where npm's own folder needs root. Before, they ended in `~/go/bin` or `~/.cargo/bin` and the Store said "not installed". Apps already there, and those of Homebrew, are found too. Your own shell finds them too: the Debian package sets the path for every login, and elsewhere the Store adds one line to your shell's file and says so (`TETRON_APPSTORE_NO_PATH=1` stops that).
- lazycut installs on Debian and Ubuntu without Homebrew, together with ffmpeg and chafa.
- An app whose release is a `.tar.xz`, such as dfdu, installs on a system without xz: the Store installs xz first.
- erdtree counts as installed: its command is `erd`.
- tewi installs with uv; before, the Store had no way to install it.

### Added
- Catalog: syncthingtui (Syncthing in the terminal) and EtchTUI (writes an ISO to a USB stick), both in extras.
- tui-firewall is in recommended.
- Catalog: tui-firewall, which shows and changes the rules of ufw, firewalld, iptables and nftables.

## [0.16.0] — 2026-12-27

### Changed
- The version follows tetron core 0.16. The app list of 0.16 is separate from the one of 0.15, which stays as it is.

### Added
- Catalog: tetron-amttui (Intel AMT machines) and tetron-netboot (small boot ISOs) in the TetronOS category.

## [0.15.9] — 2026-12-17

### Added
- Apps that only work as root (iftop, nethogs, powertop, cfdisk, termshark and 15 more) are marked with `needs_root`. The Store starts them with sudo, or doas, and keeps an error on the screen until Enter; before, they quit at once.

## [0.15.8] — 2026-12-17

### Removed
- helm, the timer. It has the command of Kubernetes Helm and can be in the same directory, so the launcher started the wrong program, and its recipe installed Kubernetes Helm. An installed copy keeps working; a `[[launcher]]` entry in tetron-wm brings it back to the launcher.

### Fixed
- Edit, mcat and play no longer count as installed because the system has another program of that name in `/usr/bin` (mailcap's `edit`, mtools' `mcat`, SoX's `play`). App files can say so with `not_in`.
- nping is now NBping with the command `nbping`, as upstream renamed it, and has an install recipe. nmap's `nping` no longer counts as it.
- moc is started with its real command, `mocp`; `moc` is a Qt tool.
- mosh, catt and fbi are marked as command-line tools: without arguments they print their usage and exit.
- tig asks for a folder first: outside a git repository it exits.

## [0.15.7] — 2026-12-12
### Fixed
- The Store no longer redraws four times a second while nothing happens. It rebuilt and compared the whole screen on every 250 ms wait, and each build filtered the catalog three times, each filter searching the catalog by name once per app. Idle CPU on an Atom N450 netbook: 29.5% of a core before, 0.1% after; 40 Down keys 3.4 s of CPU before, 0.05 s after.
- The catalog loader no longer builds a full JSON tree of the catalog twice to check it (a syntax check and the schema number). Store memory (RSS): 15.9 MB before, 9.6 MB after.

## [0.15.6] — 2026-12-12

### Fixed
- The daily catalog update creates the data directory before writing its check stamp. On a fresh account or image the stamp failed with a log line at every start and the check was not remembered.

## [0.15.5] — 2026-12-09

### Added
- `tetron-appstore collection list|state|plan|install|remove|migrate`, each with `--json`: the collections chosen here, what they lack, and their install and remove (the suite installer's script and release installers moved here from tetron-wm). `collection --help` prints its help.
- Release downloads take `.tar.xz` archives and bare executables besides `.tar.gz` and `.deb` (sha256 checked against GitHub's digest).
- The Store's Install tries the package manager, then on Linux the app's GitHub release (`tetron-appstore install --release APP`), then its recipe.
- Every collection member has a Store page; a check of `deb:NAME`, `font=NAME` or `consolefonts` tells the Store the app is installed.
- Every Store action is a command: `tetron-appstore search`, `categories`, `info`, `install`, `launch`, `open` and `update`, besides `collection`; the ones that report take `--json`. `tetron-appstore QUERY` still opens the Store unless QUERY is a command name, and the catalog checks keep app names off the command names.
- `tetron-appstore help` (the commands and the Store keys), `help COMMAND` and `COMMAND --help`; in the Store, F1, `?` with an empty search, or `[ Help ]` opens the same help.
- The Store sidebar lists the collections after TetronOS. One selected shows its apps and whether it is chosen and complete; the app menu installs or removes it with `tetron-appstore collection`.

### Changed
- The desktop collection is now tetron-wm-tools, a visible collection of its own. The suite list still names its lines `desktop`, so released suite installers read them as before; older catalogs and state files with `desktop` are read as tetron-wm-tools.
- Collections stand alone: `advises` replaces `includes`. recommended advises essentials and tetron-wm-tools; extras advises recommended, essentials and tetron-wm-tools. A picker ticks the advised ones too, and they can be unticked.
- The metapackages tetron-wm-essentials, -recommended and -extras no longer depend on each other or on tetron-wm-desktop. `tetron-appstore collection install` and `remove` first mark a collection metapackage apt installed as a dependency as manually installed (`collection migrate`), so apt does not offer to autoremove it.
- An app may sit in two collections; the build warns instead of failing. Its home collection is the first that lists it.
- The agreed lists: essentials (headless admin tools and neovim), recommended (daily apps, croft, sheets), tetron-wm-tools (adds bluetui, wlctl, jolt, pulsemixer), extras (specialist and second-pick apps). sc-im and cava left the collections (their Recommends pull GUI packages); they stay in the Store.

## [0.15.4] — 2026-12-06

### Changed
- The Web entry "Start Page" is now "Web Browser" (same id and script): it opens the best browser installed, tetron-ladybird else w3m. tetron-browser is no longer in its order (deprecated, old Chromium).

## [0.15.3] — 2026-11-30

### Changed
- The desktop collection's web browser is tetron-ladybird instead of tetron-browser, so tetron-wm-desktop recommends tetron-ladybird. tetron-browser stays in the Store (TetronOS and Web).
- The Store opens releases pages in tetron-ladybird first, then tetron-browser, then the text browsers (tetron-catalog 0.15.11).

### Added
- tetronos-sound (PipeWire, the volume control and sound card firmware) in the TetronOS category, TetronOS only, checked by its Debian package. tetron-wm's volume popover opens it from "Install sound support" when sound is missing.
- tetron-ladybird (terminal web browser on the Ladybird engine) in the TetronOS category, also in Web. It installs with apt from the tetronos repository; on other Linux from its latest release zip into `~/.local/share/tetron-ladybird`, linked from `~/.local/bin`. The Store opens releases pages in it first.
- tetron-bmctui (terminal UI for server BMCs) in the TetronOS category. It installs with apt from the tetronos repository; on other Linux from its latest release into `~/.local/bin`, installing ipmitool first if it is missing.

### Fixed
- tetron-stt is no longer flagged `cli`: the menu opens its TUI (`tetron-stt` with no arguments) instead of the help-then-shell wrapper.

## [0.15.2] — 2026-11-18

### Added
- A `TetronOS` category, right after All, with casttui, tetron, tetron-tui, tetron-appstore, tetron-browser, tetron-stt, tetronos-firmware and tetronos-desktop (ASCAT-031). tetron-browser is also in Web (`also_in`). tetronos-firmware and tetronos-desktop show only on TetronOS (`only_on`) and count as installed by their Debian package (`check = "deb:NAME"`), with nothing to launch. Off TetronOS the suite apps install through the tetronos apt repository on Debian and Ubuntu, else from their release downloads into `~/.local/bin`. The new catalog fields are optional; the schema stays 1.

## [0.15.1] — 2026-11-18

### Changed
- Changing a collection is one line in `collections/`: the catalog release builds the collection metapackages when their Depends or Recommends differ from the newest published ones (apt repository and catalog releases), at the next patch version (ASPUB-003). `packaging/VERSION` is only the floor (0.15.19, above the 0.15.18 tetron-wm built); CI no longer asks for a hand-raised version.
- Install tests: a collection member with no apt package on the platform and no release or script is `skipped` with that reason, not `fail` (newsboat on Ubuntu 24.04).
- The `reviewed-script` check counts only the script command and method; a script the catalog carried unchanged before the move to app files is not new.
- The catalog client (`crates/tetron-catalog`, ASCLI-001 to ASCLI-006): the catalog in use is the first usable of the download, the last good copy (`catalog.json.good`), the packaged copy (`/usr/share/tetron/catalog.json`) and the built-in one, each through one trust step (signatures later). Update list fetches the newest `catalog-*` release, else GitHub Pages, else the per-minor list of the apt repository; it writes a `.part`, reads it back and checks it, keeps the current copy as `.good`, then renames, so a bad download never replaces a good copy. A catalog with a newer schema major is left out and the Store says to update. The Store updates on its own at most once a day. `collections()`, `collection_of(id)` and `collection_apps(name)` read the catalog's collections; entries carry `id`, `collection` and `status`. The Store's detail line shows the install test result (tested on, or failed on) when the catalog has one, else the recipe's verified. Catalog releases are not marked latest on GitHub, which stays the Store binary's.
- Claude Code and Gemini CLI: Terminal Trove's copies (`claude-code-claude-code`, `gemini-cli-gemini-cli`, with commands that do not exist) are merged into them; the old ids are aliases.
- Catalog releases (ASPUB-001 to ASPUB-003): a tag `catalog-YYYY.MM.DD.N` on main publishes `catalog.json` (with `version`) and `suite-apps.txt` on the GitHub release and GitHub Pages, the new `tetron-catalog-data` deb, and the collection metapackages at `packaging/VERSION` when it is newer than the ones in the tetronos apt repository (an older one fails the release). CI fails when a metapackage's recommends change without raising `packaging/VERSION`.
- The collection metapackages' definitions (`packaging/essentials.toml`, `recommended.toml`, `extras.toml`, ASPUB-003) are here, copied from tetron-wm; `scripts/build_catalog.py` writes their recommends from the collections (the same lists tetron-wm builds today), and each collection in the catalog carries its `recommends`, so tetron-wm reads the desktop list from the catalog (ASPUB-004). They are built and published by the catalog release, once tetron-wm stops building them.
- Install tests (ASCAT-015 to ASCAT-017): weekly, every collection member and 20 other Store apps (rotating by week) install in Debian 13 and Ubuntu 24.04 containers through tetron-wm's suite installer, and the collection members' upstreams are checked (archived, no release for 18 months, gone). `status/<id>.json` changes only when a result or flag flips, by a bot pull request; the catalog entry carries `status` (result per platform, health flags). A failing or flagged member opens or updates an `install-test` issue. A pull request that adds a member or changes an app file must install it on both platforms.
- CI checks every change to the catalog (`scripts/check_catalog.py`, ASCAT-020 to ASCAT-025): schemas, unique ids, aliases and commands (two different apps with one command name each other in `shares_bin`: amp and ampcode, flow and flow-control, kanban and kanban-python, kilo and kilo-code, snake and micro-snake), collection references, generated files current, and on a pull request the release assets of the changed app files (GitHub API, cached a day) and the `reviewed-script` label for an added or changed script recipe. The Amp coding agent has the id `ampcode`.
- One file per app and one list per collection: every catalog app is `apps/<id>.toml` (1390 Store apps, plus 82 collection members that are not Store apps, `store = false`), and the collections `desktop`, `essentials`, `recommended` and `extras` are `collections/<name>.toml`, moved here from tetron-wm's app sets. `scripts/build_catalog.py` builds `assets/catalog.json` and `assets/suite-apps.txt` from them; the catalog gains `id`, `collection` and a `collections` list, and keeps its format otherwise. `lists/tetron.toml`, `scripts/merge_catalog.py` and `scripts/sync_suite_list.sh` are gone; the imported lists are in `sources/`. A test proves the built catalog equals the merged one, apart from these named changes: a collection member's package names are the ones its suite line used (bat, delta, fd, mtr, pandoc, curl, tcpdump, AI Mode, tetron-browser), `tier` follows the collection (AI Mode recommended, torrentTUI optional), and `bin` is the command for ripgrep (rg), tealdeer (tldr), aria2 (aria2c) and GitHub CLI (gh), which the Store never found installed before. The recipe tools write into the app files. Spec in `spec/` (libspec), gates in `reconcile.py`.
- The catalog lives here now, moved from tetron-wm: the `tetron-catalog` library (`crates/tetron-catalog`, which tetron-wm uses from this repository), the built-in `assets/catalog.json`, the imported lists, our corrections (`lists/tetron.toml`) and the import, merge and recipe scripts. The published catalog keeps its format, so installed versions see no change. The weekly check covers Terminal Trove too.

## [0.15.0]

### Added
- The Store as its own program, moved out of tetron-wm: categories, search, the app list with installed marks and CLI tags, and the details of the selected app.
- Install with the system's package manager first, else the app's upstream way (cargo, go, pipx, Homebrew), offering a missing toolchain first. Installed apps launch from the Store.
- App menu (Alt+O or a right click): Install or Launch, open or copy the project link and the prebuilt binaries (GitHub releases) link. A click on a link in the details offers Open and Copy for it.
- "Listed by" names the lists an app comes from (awesome-tuis, Terminal Trove, tetron); `from:NAME` in the search shows one list.
- Update list (F5) downloads the newest catalog into the file tetron-wm reads too.
- Inside tetron-wm, installs, apps and links open in tetron-wm windows, AI coding agents ask for a working folder first, and the colours follow the tetron-wm theme as it changes.
- Release binaries for Linux and macOS (x86_64, aarch64), a .deb for Debian and Ubuntu, and install.sh.
