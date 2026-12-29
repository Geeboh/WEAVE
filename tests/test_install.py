"""Execute the installer against synthetic local release artifacts, without network."""
from __future__ import annotations

import hashlib
import io
import json
import os
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INSTALLER = ROOT / "scripts/install.sh"
PACKAGER = ROOT / "scripts/package-release.py"


class InstallerTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="weave-installer-test-")
        self.base = Path(self.temp.name)
        self.prefix = self.base / "app"
        self.bin_dir = self.base / "bin"

    def tearDown(self):
        self.temp.cleanup()

    def release(self, version: str) -> Path:
        binary = self.base / ("binary-" + version)
        binary.write_text("#!/bin/sh\nif [ \"$1\" = --version ]; then printf '%s\\n' '" + version + "'; else printf '%s\\n' 'Synthetic test binary'; fi\n")
        binary.chmod(0o755)
        directory = self.base / ("release-" + version)
        done = subprocess.run([sys.executable, str(PACKAGER), "--binary", str(binary), "--version", version, "--output", str(directory), "--allow-script-fixture"], capture_output=True, text=True, timeout=30)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertTrue(json.loads((directory / "release-metadata.json").read_text())["fixture_only"])
        return directory

    def test_repeated_packaging_reuses_exact_artifacts_and_preserves_conflicts(self):
        version = "0.1.0"
        directory = self.release(version)
        binary = self.base / ("binary-" + version)
        command = [sys.executable, str(PACKAGER), "--binary", str(binary), "--version", version,
                   "--output", str(directory), "--allow-script-fixture"]
        hashes = {p.name: (p.stat().st_mtime_ns, hashlib.sha256(p.read_bytes()).hexdigest()) for p in directory.iterdir()}
        repeated = subprocess.run(command, capture_output=True, text=True, timeout=30)
        self.assert_ok(repeated)
        self.assertIn("no compression or output writes", repeated.stderr)
        self.assertEqual(hashes, {p.name: (p.stat().st_mtime_ns, hashlib.sha256(p.read_bytes()).hexdigest()) for p in directory.iterdir()})
        binary.write_text(binary.read_text() + "# Changed input\n")
        changed = subprocess.run(command, capture_output=True, text=True, timeout=30)
        self.assertNotEqual(changed.returncode, 0)
        self.assertEqual(hashes, {p.name: (p.stat().st_mtime_ns, hashlib.sha256(p.read_bytes()).hexdigest()) for p in directory.iterdir()})

    def run_installer(self, action: str, version: str | None = None, artifacts: Path | None = None, script: Path | None = None):
        command = ["sh", str(script or INSTALLER), action, "--prefix", str(self.prefix), "--bin-dir", str(self.bin_dir)]
        if version is not None:
            command += ["--version", version]
        if artifacts is not None:
            command += ["--artifact-dir", str(artifacts)]
        return subprocess.run(command, capture_output=True, text=True, timeout=45)

    def assert_ok(self, done):
        self.assertEqual(done.returncode, 0, done.stdout + "\n" + done.stderr)

    def current(self):
        return os.readlink(self.prefix / "current")

    def install(self, version="0.1.0"):
        artifacts = self.release(version)
        done = self.run_installer("install", version, artifacts)
        self.assert_ok(done)
        return artifacts

    def malicious_archive(self, version, entries):
        directory = self.base / ("malicious-" + version)
        directory.mkdir()
        filename = f"weave-v{version}-linux-x86_64.tar.gz"
        archive = directory / filename
        with tarfile.open(archive, "w:gz") as tar:
            for name, kind in entries:
                info = tarfile.TarInfo(name)
                if kind == "symlink":
                    info.type = tarfile.SYMTYPE
                    info.linkname = "../../outside"
                    tar.addfile(info)
                else:
                    data = b"#!/bin/sh\nprintf '%s\\n' '0.2.0'\n"
                    info.size = len(data)
                    info.mode = 0o755
                    tar.addfile(info, io.BytesIO(data))
        (directory / "SHA256SUMS").write_text(hashlib.sha256(archive.read_bytes()).hexdigest() + "  " + filename + "\n")
        return directory

    def test_install_idempotence_status_and_embedded_version(self):
        release = self.release("0.1.0")
        self.assert_ok(self.run_installer("install", artifacts=release, script=release / "install.sh"))
        self.assertEqual(self.current(), "releases/0.1.0")
        self.assertEqual(os.readlink(self.bin_dir / "weave"), str(self.prefix / "current/weave"))
        self.assertEqual(subprocess.check_output([str(self.bin_dir / "weave"), "--version"], text=True).strip(), "0.1.0")
        before = (self.prefix / "install-receipt.tsv").read_bytes()
        self.assert_ok(self.run_installer("install", "0.1.0", release))
        self.assertEqual(before, (self.prefix / "install-receipt.tsv").read_bytes())
        self.assertIn("Installed v0.1.0", self.run_installer("status").stdout)

    def test_update_rollback_and_uninstall_preserve_data_and_unknown_files(self):
        self.install()
        data = self.prefix / "data"
        data.mkdir()
        (data / "library.sqlite").write_bytes(b"USER LIBRARY")
        (self.prefix / "unmanaged.txt").write_text("Keep me")
        release = self.release("0.2.0")
        self.assert_ok(self.run_installer("update", "0.2.0", release))
        self.assertEqual(self.current(), "releases/0.2.0")
        self.assertEqual(os.readlink(self.prefix / "previous"), "releases/0.1.0")
        self.assert_ok(self.run_installer("rollback"))
        self.assertEqual(self.current(), "releases/0.1.0")
        self.assertEqual(os.readlink(self.prefix / "previous"), "releases/0.2.0")
        self.assert_ok(self.run_installer("uninstall"))
        self.assertFalse((self.bin_dir / "weave").is_symlink())
        self.assertEqual((data / "library.sqlite").read_bytes(), b"USER LIBRARY")
        self.assertEqual((self.prefix / "unmanaged.txt").read_text(), "Keep me")
        self.assertFalse((self.prefix / "install-receipt.tsv").exists())
        self.assert_ok(self.run_installer("uninstall"))

    def test_bad_checksum_keeps_old_installation(self):
        self.install()
        release = self.release("0.2.0")
        (release / "weave-v0.2.0-linux-x86_64.tar.gz").write_bytes(b"CORRUPT")
        result = self.run_installer("update", "0.2.0", release)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("checksum mismatch", result.stderr)
        self.assertEqual(self.current(), "releases/0.1.0")
        self.assertFalse((self.prefix / "releases/0.2.0").exists())

    def test_late_switch_failure_cleans_only_new_release_and_allows_retry(self):
        self.install()
        artifacts = self.release("0.2.0")
        (self.bin_dir / "weave").unlink()
        self.bin_dir.rmdir()
        self.bin_dir.write_text("A new unrelated file occupies this directory path")
        result = self.run_installer("update", "0.2.0", artifacts)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.current(), "releases/0.1.0")
        self.assertFalse((self.prefix / "releases/0.2.0").exists())
        self.assertTrue(self.bin_dir.is_file())
        self.bin_dir.unlink()
        self.assert_ok(self.run_installer("update", "0.2.0", artifacts))
        self.assertEqual(self.current(), "releases/0.2.0")

    def test_version_probe_mismatch_keeps_current(self):
        self.install()
        artifacts = self.malicious_archive("0.3.0", [("weave", "file")])
        result = self.run_installer("update", "0.3.0", artifacts)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("version does not match", result.stderr)
        self.assertEqual(self.current(), "releases/0.1.0")

    def test_archive_traversal_links_duplicates_and_extra_files_rejected(self):
        self.install()
        attacks = [
            [("../outside", "file")],
            [("weave", "symlink")],
            [("weave", "file"), ("weave", "file")],
            [("weave", "file"), ("config", "file")],
        ]
        for number, entries in enumerate(attacks):
            version = f"0.2.{number}"
            with self.subTest(entries=entries):
                artifacts = self.malicious_archive(version, entries)
                self.assertNotEqual(self.run_installer("update", version, artifacts).returncode, 0)
                self.assertEqual(self.current(), "releases/0.1.0")
                self.assertFalse((self.base / "outside").exists())

    def test_refuses_foreign_command_and_unowned_prefix(self):
        self.bin_dir.mkdir()
        foreign = self.bin_dir / "weave"
        foreign.write_text("Existing unrelated program")
        release = self.release("0.1.0")
        self.assertNotEqual(self.run_installer("install", "0.1.0", release).returncode, 0)
        self.assertEqual(foreign.read_text(), "Existing unrelated program")
        foreign.unlink()
        foreign.symlink_to("/some/other/program")
        self.assertNotEqual(self.run_installer("install", "0.1.0", release).returncode, 0)
        self.assertEqual(os.readlink(foreign), "/some/other/program")
        foreign.unlink()
        (self.prefix / "user.txt").write_text("Unowned")
        self.assertNotEqual(self.run_installer("install", "0.1.0", release).returncode, 0)
        self.assertEqual((self.prefix / "user.txt").read_text(), "Unowned")

    def test_version_path_escape_and_source_placeholder_rejected(self):
        for version in ["../outside", "v0.1.0", "0.1.0\nmalice", "0.1.0/../../outside"]:
            with self.subTest(version=version):
                self.assertNotEqual(self.run_installer("install", version).returncode, 0)
        result = self.run_installer("install")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("version-pinned", result.stderr)
        self.assertFalse(self.prefix.exists())

    def test_modified_release_preserved_on_uninstall(self):
        self.install()
        binary = self.prefix / "releases/0.1.0/weave"
        binary.write_text("USER CHANGED THIS FILE")
        done = self.run_installer("uninstall")
        self.assert_ok(done)
        self.assertEqual(binary.read_text(), "USER CHANGED THIS FILE")
        self.assertIn("Preserved modified", done.stdout)

    def test_corrupt_receipt_never_traverses_to_another_file(self):
        self.install()
        receipt = self.prefix / "install-receipt.tsv"
        receipt.write_text(receipt.read_text() + "release\t../../outside\t" + "a" * 64 + "\n")
        result = self.run_installer("uninstall")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.current(), "releases/0.1.0")
        self.assertTrue((self.bin_dir / "weave").is_symlink())

    def test_packaging_is_deterministic_and_refuses_bootstrap_version(self):
        original = self.release("0.1.0")
        repeated = self.base / "repeat"
        binary = self.base / "binary-0.1.0"
        command = [sys.executable, str(PACKAGER), "--binary", str(binary), "--version", "0.1.0", "--output", str(repeated), "--allow-script-fixture"]
        done = subprocess.run(command, capture_output=True, text=True, timeout=20)
        self.assertEqual(done.returncode, 0, done.stderr)
        for name in ["install.sh", "weave-v0.1.0-linux-x86_64.tar.gz", "SHA256SUMS", "release-metadata.json"]:
            self.assertEqual((original / name).read_bytes(), (repeated / name).read_bytes())
        command[command.index("0.1.0")] = "0.0.0"
        self.assertNotEqual(subprocess.run(command, capture_output=True, timeout=20).returncode, 0)


if __name__ == "__main__":
    unittest.main()

