"""The Store program requirements (ASSTO-*): the `tetron-appstore` command,
its full-screen Store and its help."""
from libspec import Requirement


class CliParity(Requirement):
    """REQUIREMENT-ID: ASSTO-001

    Every Store action has a command, so scripts, tetron-wm and a user
    without the full-screen Store can do all of it: `search [WORDS]
    [--category NAME]` (the Store's list, `from:NAME` included),
    `categories`, `info APP` (the details pane: description, setup tip,
    lists, tested line, project and releases links, installed), `install
    APP` (the host's package manager when it has the app; else, on Linux,
    the app's GitHub release asset through the same installer the
    collections use, `install --release APP`, sha256 checked; else the
    upstream recipe), `launch APP`, `open APP [project|releases]` (a terminal web
    browser), `update` (Update list) and `collection ...` (the collections,
    ASCLI-003). Each command that reports takes `--json` and prints one
    JSON document on stdout. `tetron-appstore [SEARCH]` opens the Store, as
    before, unless the first word is a command name; the catalog build
    rejects an app whose name or id is a command name (CON-AS02).
    """


class Help(Requirement):
    """REQUIREMENT-ID: ASSTO-002

    `tetron-appstore help` lists the commands and the Store keys; `help
    COMMAND` and `COMMAND --help` give one command's help. The Store shows
    the same keys text in a help view (F1, `?` with an empty search, or a
    click on `[ Help ]`); Esc closes it. All help comes from one table in
    the program.
    """


class CollectionsInStore(Requirement):
    """REQUIREMENT-ID: ASSTO-003

    The Store sidebar lists the collections after All and TetronOS. One
    selected shows its apps, and the top row says whether it is chosen and
    how many apps are missing here. The app menu (Alt+O) then also offers
    to install or remove that collection, which runs `tetron-appstore
    collection install|remove NAME`, the same command as Settings > App
    Collections, in a tetron-wm window or in this terminal.
    """


class WhereAppsInstall(Requirement):
    """REQUIREMENT-ID: ASSTO-004

    Depends on ASSTO-001. An app the Store installs is found afterwards,
    by the Store, by tetron-wm and by the user's shell. The install command
    sends Go and cargo recipes to `~/.local/bin` (`GOBIN`,
    `CARGO_INSTALL_ROOT`; one the user set stays), and npm only
    when its own global folder is not writable, since nvm refuses a changed
    one; uv, pipx and the release installer use that folder already, and
    Homebrew keeps its own. At start both programs append to their PATH,
    never before the system's folders: `~/.local/bin`, `$GOBIN`, Go's
    (`$GOPATH`, else `~/go`) and cargo's (`$CARGO_HOME`, else `~/.cargo`)
    `bin`, and Homebrew's, so apps installed before are found too.
    The user's shell is set up without a question. The Debian package ships
    `/etc/profile.d/tetron-apps-path.sh`, which appends the same folders (the
    Go, cargo and Homebrew ones when they exist) for every sh and bash login;
    it sorts before the file that starts tetron-wm on the TetronOS console.
    Elsewhere, and for zsh and fish, which do not read that file, an install
    into `~/.local/bin` adds one marked line to the shell's own file, once,
    only when the shell the program was started from lacks the folder and the
    file does not name it, and says so. A link, a read-only file or
    `TETRON_APPSTORE_NO_PATH` leaves the file alone and prints the line.
    """
