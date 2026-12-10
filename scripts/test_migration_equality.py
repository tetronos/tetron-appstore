"""ASCAT-029: the catalog built from apps/ and collections/ equals the catalog
merged before the move (commit BEFORE, the last merge on main), apart from
the added fields and the named changes below. Kept until phase 1 is merged.

Needs the git history (CI checks out with fetch-depth 0).

    python3 -m unittest scripts/test_migration_equality.py
"""
import json
import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_catalog  # noqa: E402

ROOT = build_catalog.ROOT
BEFORE = "2e4072d"
ADDED = {"id", "collection", "status"}
# Named changes, each with its reason.
# A collection member's package names are the ones its suite line used,
# checked in containers (they were two lists before, now one).
PKG_FROM_SUITE = {"AI Mode", "bat", "curl", "delta", "fd", "mtr", "pandoc", "tcpdump",
                  "tetron-browser"}
# tier follows the collection: these carried a hand-written tier that
# disagreed with their set (or had none).
TIER_FROM_COLLECTION = {"AI Mode", "torrentTUI"}
# bin is the command the app runs: these named the package, so the Store
# never found them installed and the launcher never listed them.
BIN_FIXED = {"ripgrep": "rg", "tealdeer": "tldr", "aria2": "aria2c", "GitHub CLI": "gh"}
# Terminal Trove copies of these, with a command that does not exist, were
# merged into them (the copy's id is an alias; the app is also from trove).
MERGED = {"claude-code": "Claude Code", "gemini-cli": "Gemini CLI"}
# ASCAT-031: the TetronOS category. These suite apps were not Store apps
# before (no file, or store = false); tetron-browser moved to TetronOS (also
# listed in Web) and gained an install recipe for systems without TetronOS.
SUITE_NEW = {"casttui", "tetron", "tetron-bmctui", "tetron-ladybird", "tetron-tui", "tetron-stt", "tetron-appstore", "tetronos-firmware", "tetronos-sound",
             "tetronos-desktop"}
# The desktop collection's web browser is tetron-ladybird:
# tetron-browser left the collection (no set, tier optional).
SUITE_MOVED = {"tetron-browser": ("category", "also_in", "recipe", "set", "tier", "collection")}
# The Web entry "Start Page" is "Web Browser" (new name, description and tip).
RENAMED = {"Web Browser": "Start Page"}
DESKTOP_BROWSER = ("essentials:apps:tetron-browser:tetron-browser:::", "essentials:apps:tetron-ladybird:tetron-ladybird:::")


def before():
    text = subprocess.run(["git", "show", f"{BEFORE}:assets/catalog.json"], cwd=ROOT, capture_output=True,
                          text=True, check=True).stdout
    return json.loads(text)


def suite_by_size(text):
    out = {}
    for line in text.splitlines():
        if line and not line.startswith("#"):
            size, rest = line.split(":", 1)
            # desktop lines read as essentials in every suite installer.
            size = "essentials" if size == "desktop" else size
            out.setdefault(size, []).append(f"{size}:{rest}")
    return {k: sorted(v) for k, v in out.items()}


@unittest.skip("ASCAT-029 held for the first catalog (phase 1, on main); the collections "
               "have since changed apps, releases and suite lines on purpose")
class MigrationKeepsTheCatalog(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.old = before()
        cls.new = json.loads(build_catalog.build()["assets/catalog.json"])

    def test_same_apps(self):
        was = {v: k for k, v in RENAMED.items()}
        old = [was.get(a["name"], a["name"]) for a in self.old["apps"] if a["name"] not in MERGED]
        self.assertEqual(sorted(old), sorted(a["name"] for a in self.new["apps"] if a["name"] not in SUITE_NEW))

    def test_same_fields_apart_from_the_named_changes(self):
        old = {a["name"]: a for a in self.old["apps"]}
        diffs = []
        for n in self.new["apps"]:
            if n["name"] in SUITE_NEW:
                continue
            o = dict(old[RENAMED.get(n["name"], n["name"])])
            if n["name"] in RENAMED:
                o["name"], o["description"] = n["name"], n["description"]
                o["recipe"] = {k: v for k, v in o["recipe"].items() if k != "tip"}
                n["recipe"] = {k: v for k, v in n["recipe"].items() if k != "tip"}
            for k in SUITE_MOVED.get(n["name"], ()):
                o.pop(k, None), n.pop(k, None)
            n = {k: v for k, v in n.items() if k not in ADDED}
            o["sources"] = list(dict.fromkeys(o["sources"]))
            if n["name"] in PKG_FROM_SUITE:
                o.pop("pkg", None), n.pop("pkg", None)
            if n["name"] in TIER_FROM_COLLECTION:
                o.pop("tier"), n.pop("tier")
            if n["name"] in MERGED.values():
                self.assertEqual(n["sources"], ["terminaltrove", "tetron"])
                o.pop("sources"), n.pop("sources")
            if n["name"] in BIN_FIXED:
                self.assertEqual(n["bin"], BIN_FIXED[n["name"]])
                o.pop("bin"), n.pop("bin")
            for k in sorted(set(o) | set(n)):
                if o.get(k) != n.get(k):
                    diffs.append(f"{n['name']}.{k}: {o.get(k)!r} -> {n.get(k)!r}")
        self.assertEqual(diffs, [])

    def test_named_changes_are_still_changes(self):
        """A name listed above whose field no longer differs is dropped from the list."""
        old = {a["name"]: a for a in self.old["apps"]}
        new = {a["name"]: a for a in self.new["apps"]}
        self.assertEqual([x for x in sorted(PKG_FROM_SUITE) if old[x].get("pkg") == new[x].get("pkg")], [])
        self.assertEqual([x for x in sorted(TIER_FROM_COLLECTION) if old[x]["tier"] == new[x]["tier"]], [])

    def test_same_suite_lines_per_size(self):
        old = self.old["suite_apps"].replace(*DESKTOP_BROWSER)
        self.assertEqual(suite_by_size(old), suite_by_size(self.new["suite_apps"]))

    def test_schema_unchanged(self):
        self.assertEqual(self.old["schema"], self.new["schema"])


if __name__ == "__main__":
    unittest.main()
