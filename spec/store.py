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
