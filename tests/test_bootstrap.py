"""Executed tests for bootstrap tooling; product acceptance lives in bootstrap/."""
import importlib.util
import json
from pathlib import Path
import stat
import sys
import tempfile
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from packlib import contained, dependency_errors, manifest_for, markdown_link_errors, pack_files, read_json
from diagnostics_lib import inspect_bundle, MAX_LINE_BYTES


class ManifestTests(unittest.TestCase):
    def test_manifest_detects_content_tampering_without_size_change(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "a.txt").write_text("good")
            before = manifest_for(root)
            (root / "a.txt").write_text("evil")
            after = manifest_for(root)
            self.assertEqual(before["files"][0]["bytes"], after["files"][0]["bytes"])
            self.assertNotEqual(before["files"][0]["sha256"], after["files"][0]["sha256"])

    def test_outputs_and_self_are_excluded(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ["README.md", "reports/test.json", "target/debug/a", "bootstrap/manifest.json"]:
                p = root / name
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_text("test")
            self.assertEqual([x.relative_to(root).as_posix() for x in pack_files(root)], ["README.md"])

    def test_symlink_is_not_silently_hashed(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "link").symlink_to(root / "missing")
            with self.assertRaises(ValueError):
                pack_files(root)

    def test_paths_cannot_escape(self):
        root = Path("/tmp/weave-test")
        for name in ["../secrets", "/etc/passwd", "a/../secrets", "a\\..\\secrets"]:
            with self.subTest(name=name), self.assertRaises(ValueError):
                contained(root, name)

    def test_duplicate_json_keys_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "fixture.json"
            p.write_text('{"status":"safe", "status":"unsafe"}')
            with self.assertRaises(ValueError):
                read_json(p)

    def test_nonfinite_json_numbers_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "fixture.json"
            for number in ["NaN", "Infinity", "-Infinity"]:
                p.write_text('{"count":' + number + '}')
                with self.subTest(number=number), self.assertRaises(ValueError):
                    read_json(p)

    def test_roadmap_cycles_and_unknown_predecessors(self):
        self.assertTrue(dependency_errors([{"id":"a", "depends_on":["b"]}, {"id":"b", "depends_on":["a"]}], "tasks"))
        self.assertTrue(dependency_errors([{"id":"a", "depends_on":["missing"]}], "tasks"))
        self.assertEqual(dependency_errors([{"id":"a"}, {"id":"b", "depends_on":["a"]}], "tasks"), [])

    def test_links_are_resolved_relative_to_document(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "docs").mkdir()
            p = root / "docs/guide.md"
            p.write_text("[good](../README.md)\n[bad](missing.md)\n[web](https://example.com/x)")
            (root / "README.md").write_text("# Read me")
            errors = markdown_link_errors(root, [p])
            self.assertEqual(len(errors), 1)
            self.assertIn("missing.md", errors[0])


class DiagnosticTests(unittest.TestCase):
    def bundle(self, entries):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        p = Path(tmp.name) / "diagnostics.zip"
        with zipfile.ZipFile(p, "w") as z:
            for name, value in entries:
                z.writestr(name, value)
        return p

    def test_valid_logs_aggregate_without_echoing_secrets(self):
        events = [
            {"run_id":"r1","level":"info","stage":"start","timestamp":"2026-12-01T09:00:00Z","message":"SECRET-CANARY"},
            {"run_id":"r1","level":"error","stage":"parse","timestamp":"2026-12-01T09:00:01Z"},
        ]
        p = self.bundle([("logs/run.jsonl", "\n".join(json.dumps(x) for x in events))])
        report = inspect_bundle(p)
        self.assertEqual(report["runs"]["r1"]["errors"], 1)
        self.assertEqual(report["events"], 2)
        self.assertNotIn("SECRET-CANARY", json.dumps(report))
        self.assertEqual(sorted(x.name for x in p.parent.iterdir()), ["diagnostics.zip"])

    def test_archive_traversal_is_rejected(self):
        for name in ["../x.jsonl", "/x.jsonl", "C:/x.jsonl", "a\\b.jsonl"]:
            with self.subTest(name=name), self.assertRaises(ValueError):
                inspect_bundle(self.bundle([(name, "{}")]))

    def test_duplicate_casefolded_paths_rejected(self):
        with self.assertRaises(ValueError):
            inspect_bundle(self.bundle([("logs/a.jsonl", "{}"), ("LOGS/a.jsonl", "{}")]))

    def test_symlinks_rejected(self):
        link = zipfile.ZipInfo("logs/link.jsonl")
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        with self.assertRaises(ValueError):
            inspect_bundle(self.bundle([(link, "../x")]))

    def test_long_log_line_rejected(self):
        with self.assertRaises(ValueError):
            inspect_bundle(self.bundle([("logs/a.jsonl", "x" * (MAX_LINE_BYTES + 1))]))

    def test_corrupt_json_and_non_object_records_are_counted(self):
        result = inspect_bundle(self.bundle([("logs/a.jsonl", "not-json\n[]\n{}\n")]))
        self.assertEqual(result["malformed_records"], 2)
        self.assertEqual(result["events"], 1)

    def test_untrusted_field_types_do_not_crash_analysis(self):
        result = inspect_bundle(self.bundle([("a.jsonl", '{"level":[],"run_id":{},"stage":[]}')]))
        self.assertEqual(result["events"], 1)
        self.assertIn("unknown", result["runs"])


if __name__ == "__main__":
    unittest.main()
