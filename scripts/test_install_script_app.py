"""assets/install-script-app.sh offline: a release asset served from file://
URLs, checked against its digest, lands in ~/.local/bin; a bad digest and an
unknown name fail with exit 1."""

import hashlib
import io
import json
import os
import platform
import shutil
import subprocess
import tarfile
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "assets" / "install-script-app.sh"


class InstallScriptApp(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp)
        self.home = self.tmp / "home"
        self.home.mkdir()

    def serve(self, digest=None, kind="tar.gz"):
        """A fake GitHub API for repo o/r with one asset holding `demo`:
        a .tar.gz, a .tar.xz, or (kind "bin") the bare executable."""
        data = b"#!/bin/sh\necho demo\n"
        if kind == "bin":
            asset = self.tmp / "demo-1-linux-musl"
            asset.write_bytes(data)
        else:
            buf = io.BytesIO()
            with tarfile.open(fileobj=buf, mode="w:" + kind.split(".")[1]) as t:
                info = tarfile.TarInfo("demo-1/demo")
                info.size, info.mode = len(data), 0o755
                t.addfile(info, io.BytesIO(data))
            asset = self.tmp / f"demo-1-linux.{kind}"
            asset.write_bytes(buf.getvalue())
        api = self.tmp / "api" / "repos" / "o" / "r" / "releases"
        api.mkdir(parents=True)
        sha = digest or hashlib.sha256(asset.read_bytes()).hexdigest()
        (api / "latest").write_text(json.dumps({"assets": [
            {"name": asset.name, "digest": f"sha256:{sha}", "browser_download_url": f"file://{asset}"}]}, indent=1))

    def run_script(self, *args, **extra):
        env = dict(os.environ, HOME=str(self.home), TETRON_GH_API=f"file://{self.tmp}/api", **extra)
        return subprocess.run(["bash", str(SCRIPT), *args], env=env, capture_output=True, text=True)

    @unittest.skipUnless(platform.system() == "Linux" and platform.machine() in ("x86_64", "aarch64"), "Linux release path")
    def test_release_checked_and_installed(self):
        self.serve()
        r = self.run_script("release", "demo", "o/r", "demo-*-linux.tar.gz", "demo-*-linux.tar.gz")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(os.access(self.home / ".local/bin/demo", os.X_OK))

    @unittest.skipUnless(platform.system() == "Linux" and platform.machine() in ("x86_64", "aarch64"), "Linux release path")
    def test_release_tar_xz_installed(self):
        self.serve(kind="tar.xz")
        r = self.run_script("release", "demo", "o/r", "demo-*-linux.tar.xz", "demo-*-linux.tar.xz")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(os.access(self.home / ".local/bin/demo", os.X_OK))

    @unittest.skipUnless(platform.system() == "Linux" and platform.machine() in ("x86_64", "aarch64"), "Linux release path")
    def test_release_tar_xz_brings_xz_when_missing(self):
        self.serve(kind="tar.xz")
        bindir = self.tmp / "bin"
        bindir.mkdir()
        for c in ("bash", "sh", "uname", "id", "curl", "sed", "tr", "awk", "mktemp", "sha256sum", "cut", "mkdir",
                  "tar", "find", "head", "install", "rm", "ln", "env"):
            (bindir / c).symlink_to(shutil.which(c))
        (bindir / "sudo").write_text('#!/bin/sh\nexec "$@"\n')
        (bindir / "apt-get").write_text(f'#!/bin/sh\necho "$*" >> {self.tmp}/apt\n'
                                        f'[ "$1" = install ] && ln -s {shutil.which("xz")} {bindir}/xz\nexit 0\n')
        for c in ("sudo", "apt-get"):
            (bindir / c).chmod(0o755)
        r = self.run_script("release", "demo", "o/r", "demo-*-linux.tar.xz", "demo-*-linux.tar.xz", PATH=str(bindir))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("install -y xz-utils", (self.tmp / "apt").read_text())
        self.assertTrue(os.access(self.home / ".local/bin/demo", os.X_OK))

    @unittest.skipUnless(platform.system() == "Linux" and platform.machine() in ("x86_64", "aarch64"), "Linux release path")
    def test_release_bare_executable_installed_as_check(self):
        self.serve(kind="bin")
        r = self.run_script("release", "demo", "o/r", "demo-*-linux-musl", "demo-*-linux-musl")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual((self.home / ".local/bin/demo").read_bytes(), b"#!/bin/sh\necho demo\n")
        self.assertTrue(os.access(self.home / ".local/bin/demo", os.X_OK))

    @unittest.skipUnless(platform.system() == "Linux" and platform.machine() in ("x86_64", "aarch64"), "Linux release path")
    def test_release_bad_digest_refused(self):
        self.serve(digest="0" * 64)
        r = self.run_script("release", "demo", "o/r", "demo-*-linux.tar.gz", "demo-*-linux.tar.gz")
        self.assertEqual(r.returncode, 1)
        self.assertIn("checksum mismatch", r.stderr)
        self.assertFalse((self.home / ".local/bin/demo").exists())

    def test_unknown_name_fails(self):
        r = self.run_script("no-such-app")
        self.assertEqual(r.returncode, 1)
        self.assertIn("unknown script app: no-such-app", r.stderr)

    def test_no_args_prints_usage(self):
        r = self.run_script()
        self.assertEqual(r.returncode, 2)
        self.assertIn("release CHECK REPO AMD64 ARM64", r.stdout)


if __name__ == "__main__":
    unittest.main()
