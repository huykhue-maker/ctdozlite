"""Offline test cases for audit selection and report sanitization."""

import importlib.util
from pathlib import Path
import subprocess
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "independent_audit.py"
SPEC = importlib.util.spec_from_file_location("independent_audit", SCRIPT)
audit = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(audit)


class AuditSelection(unittest.TestCase):
    def test_documentation_skips_compilation_and_advisory_fetch(self):
        selection = audit.classify(["docs/lite/README.md"])
        for flag in ("app", "toolkit", "audit_app", "audit_kit"):
            self.assertFalse(selection[flag])

    def test_store_changes_select_history_and_backup_regressions(self):
        selection = audit.classify(["src/store.rs"])
        self.assertIn("backup_store_regressions", selection["suites"])
        self.assertIn("history_pagination_regressions", selection["suites"])
        self.assertFalse(selection["full_suite"])
        self.assertFalse(selection["audit_app"])

    def test_shared_module_falls_back_to_both_editions(self):
        selection = audit.classify(["src/lib.rs"])
        self.assertTrue(selection["full_suite"])
        self.assertTrue(selection["full_edition"])

    def test_each_manifest_triggers_only_its_advisory_scan(self):
        kit = audit.classify(["tools/windows-testkit/Cargo.lock"])
        self.assertTrue(kit["toolkit"])
        self.assertTrue(kit["audit_kit"])
        self.assertFalse(kit["audit_app"])
        self.assertFalse(kit["app"])
        app = audit.classify(["Cargo.lock"])
        self.assertTrue(app["audit_app"])
        self.assertFalse(app["audit_kit"])

    def test_missing_base_fallback_runs_all_checks(self):
        selection = audit.classify([], full=True)
        for flag in ("app", "toolkit", "audit_app", "audit_kit", "full_suite", "full_edition"):
            self.assertTrue(selection[flag])

    def test_security_violation_summary_does_not_copy_source_snippets(self):
        result = subprocess.CompletedProcess(
            args=[], returncode=1,
            stdout=b"- [R5:no-tracked-secrets] example\n    code: PRIVATE FIXTURE TEXT\n", stderr=b"",
        )
        with patch.object(audit, "command", return_value=result):
            row = audit.run_check("repository invariants", "P2", [])
        self.assertEqual(row["priority"], "P0")
        self.assertNotIn("PRIVATE FIXTURE TEXT", str(row))


if __name__ == "__main__":
    unittest.main()
