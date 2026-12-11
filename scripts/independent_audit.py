#!/usr/bin/env python3
"""Plan and report independent checks for an immutable Git revision."""

import argparse
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

APP = ["--no-default-features", "--features", "lite"]
KIT = ["--manifest-path", "tools/windows-testkit/Cargo.toml"]
PROFILES = {
    "store": ("backup_store_regressions", "history_pagination_regressions", "startup_history_regressions"),
    "socket": ("sync_protocol_regressions", "message_identity_integration"),
    "history_sync": ("history_pagination_regressions", "startup_history_regressions", "sync_protocol_regressions", "sync_v1_key_regressions"),
    "session_vault": ("session_vault_regressions", "data_directory_cli"),
    "media_resources": ("media_resources_regressions", "streaming_and_sync_limits_regressions"),
    "media": ("media_resources_regressions", "ui_media_issue_regressions"),
    "performance": ("nhevio_performance_regressions", "mem_compact_regressions"),
    "lifecycle_diagnostics": ("nhevio_diagnostics_regressions",),
}
WORKFLOW = ".github/workflows/independent-audit.yml"
SCRIPT = "scripts/independent_audit.py"


def command(args):
    return subprocess.run(args, capture_output=True, check=False)


def revision(value):
    return bool(re.fullmatch(r"[a-f0-9]{40}", value)) and command(
        ["git", "cat-file", "-e", f"{value}^{{commit}}"]
    ).returncode == 0


def classify(paths, full=False):
    app = full
    toolkit = full
    full_suite = full
    full_edition = full
    audit_app = audit_kit = full
    suites = set()
    for path in paths:
        if path in (WORKFLOW, SCRIPT):
            audit_app = audit_kit = True
            continue
        if path.startswith("tools/windows-testkit/"):
            toolkit = True
            audit_kit |= path.endswith(("Cargo.toml", "Cargo.lock"))
            continue
        if path in ("Cargo.lock", "Cargo.toml", "build.rs") or path.startswith((".cargo/", "vendor/")):
            app = full_suite = full_edition = audit_app = True
            continue
        if path == ".github/workflows/windows-lite.yml":
            toolkit = True
            continue
        if path.startswith("src/assets/"):
            app = full_suite = True
            continue
        if path.endswith(".rs") and path.startswith(("src/", "tests/")):
            app = True
            stem = Path(path).stem
            if path.startswith("tests/") and "/" not in path.removeprefix("tests/") and Path(path).is_file():
                suites.add(stem)
                full_edition |= any(part in stem for part in ("mcp", "sched", "tui", "updater"))
            elif path == f"src/{stem}.rs" and stem in PROFILES:
                suites.update(PROFILES[stem])
                if stem == "store":
                    suites.add("independent_store_regressions")
            else:
                full_suite = True
                full_edition |= not path.startswith(("src/gui", "tests/"))
    return {
        "app": app,
        "toolkit": toolkit,
        "audit_app": audit_app,
        "audit_kit": audit_kit,
        "full_suite": full_suite,
        "full_edition": full_edition,
        "suites": sorted(name for name in suites if Path(f"tests/{name}.rs").is_file()),
    }


def make_plan(args):
    head = command(["git", "rev-parse", "HEAD"]).stdout.decode().strip()
    base = args.base if revision(args.base) and args.base != head else None
    full = args.full or not base
    range_args = [base, head] if base else [head]
    diff_args = ["git", "diff", "--no-ext-diff", "--name-only", "-z", "--no-renames"]
    diff = command(diff_args + range_args)
    diff.check_returncode()
    paths = sorted(os.fsdecode(path) for path in diff.stdout.split(b"\0") if path)
    plan = {
        "sha": head,
        "base": base,
        "selection": "full" if full else "push_range",
        "changed_paths": paths,
        **classify(paths, full),
    }
    args.plan.write_text(json.dumps(plan, indent=2) + "\n")
    if output := os.environ.get("GITHUB_OUTPUT"):
        with open(output, "a", encoding="utf-8") as handle:
            for key in ("app", "toolkit", "audit_app", "audit_kit"):
                handle.write(f"{key}={str(plan[key]).lower()}\n")


def cargo_step(action, flags):
    return ["cargo", action, "--locked", *flags]


def checks(plan):
    if plan["base"]:
        yield "diff whitespace", "P3", ["git", "diff", "--check", plan["base"], plan["sha"]]
    yield "repository invariants", "P2", ["python3", "scripts/check_invariants.py"]
    if plan["selection"] == "full" or any(
        path in (WORKFLOW, SCRIPT, "tests/test_independent_audit.py") for path in plan["changed_paths"]
    ):
        yield "audit selection scenarios", "P2", ["python3", "-m", "unittest", "discover", "-s", "tests", "-p", "test_independent_audit.py"]
    if plan["app"]:
        yield "Lite Clippy", "P2", cargo_step("clippy", APP + ["--lib", "--bin", "ctdozlite", "--message-format=json"])
        test_flags = ["--no-fail-fast"] if plan["full_suite"] else [
            item for suite in plan["suites"] for item in ("--test", suite)
        ]
        if test_flags:
            yield "Lite regression", "P1", cargo_step("test", APP + test_flags)
        if plan["full_edition"]:
            yield "Full regression", "P1", cargo_step("test", test_flags or ["--no-fail-fast"])
    if plan["toolkit"]:
        yield "TestKit portable tests", "P1", cargo_step("test", KIT)
        yield "TestKit MSVC Clippy (cross-check)", "P2", cargo_step(
            "clippy", KIT + ["--target", "x86_64-pc-windows-msvc", "--all-targets", "--message-format=json", "--", "-D", "warnings"]
        )


def run_check(name, priority, args, changed_paths=None):
    result = command(args)
    output = (result.stdout + result.stderr).decode(errors="replace")
    row = {
        "name": name,
        "command": args,
        "status": "fail" if result.returncode else "pass",
        "exit_code": result.returncode,
    }
    if result.returncode:
        row["priority"] = priority
    if name == "repository invariants":
        rules = sorted(set(re.findall(r"^- \[(R\d:[a-z-]+)\]", output, re.M)))
        row["rules"] = rules
        if "R5:no-tracked-secrets" in rules:
            row["priority"] = "P0"
        elif any(rule.startswith("R5:") for rule in rules):
            row["priority"] = "P1"
    if name.endswith(("regression", "tests")):
        row["suites"] = re.findall(r"^test result: [^.]+\. \d+ passed; \d+ failed; \d+ ignored", output, re.M)
        row["failed_tests"] = re.findall(r"^test ([\w:]+) \.\.\. FAILED$", output, re.M)
    if "--message-format=json" in args:
        diagnostics = []
        for line in result.stdout.splitlines():
            try:
                event = json.loads(line)
            except ValueError:
                continue
            if event.get("reason") != "compiler-message":
                continue
            message = event["message"]
            level = message["level"]
            if level not in ("error", "warning"):
                continue
            for span in message["spans"]:
                file = span["file_name"]
                if name.startswith("TestKit") and file.startswith("src/"):
                    file = "tools/windows-testkit/" + file
                if span["is_primary"] and (level == "error" or changed_paths is None or file in changed_paths):
                    diagnostics.append({"level": level, "file": file, "line": span["line_start"],
                                        "code": (message.get("code") or {}).get("code")})
        row["diagnostics"] = diagnostics
        if diagnostics and result.returncode == 0:
            row["priority"] = "P3"
    return row


def audit(lockfile, args):
    result = command([
        args.audit_binary, "audit", "--file", lockfile, "--db", args.advisory_db,
        "--no-fetch", "--no-yanked", "--json",
    ])
    row = {"name": f"RustSec {lockfile}", "status": "fail", "priority": "P2"}
    try:
        data = json.loads(result.stdout)
        def advisory(item):
            return {key: value for key, value in (
                ("id", item["advisory"]["id"]),
                ("crate", item["package"]["name"]),
                ("version", item["package"]["version"]),
            )}
        row["advisories"] = [advisory(item) for item in data["vulnerabilities"]["list"]]
        row["warnings"] = {key: [advisory(item) for item in items] for key, items in data.get("warnings", {}).items()}
    except (ValueError, KeyError, TypeError):
        row["reason"] = "audit_tool_failure"
        return row
    if row["advisories"]:
        row["priority"] = "P1"
    elif result.returncode == 0:
        row["status"] = "pass"
        row["priority"] = "P3" if row["warnings"] else None
    return row


def execute(args):
    plan = json.loads(args.plan.read_text())
    if command(["git", "rev-parse", "HEAD"]).stdout.decode().strip() != plan["sha"]:
        raise SystemExit("Audit plan SHA does not match the checkout")
    args.report.mkdir(parents=True, exist_ok=True)
    rows = []
    report = {"plan": plan, "checks": rows}
    output = args.report / "audit.json"

    def record(row):
        rows.append(row)
        print(f"{row.get('priority') or '-'} {row['status'].upper()} {row['name']}", flush=True)
        output.write_text(json.dumps(report, indent=2) + "\n")

    if plan["audit_app"] or plan["audit_kit"]:
        report["rustsec_db_sha"] = command(["git", "-C", args.advisory_db, "rev-parse", "HEAD"]).stdout.decode().strip()
        report["rustsec_scope"] = "lockfile, without yanked checks"
    for enabled, lockfile in ((plan["audit_app"], "Cargo.lock"), (plan["audit_kit"], "tools/windows-testkit/Cargo.lock")):
        if enabled:
            record(audit(lockfile, args))
        else:
            record({"name": f"RustSec {lockfile}", "status": "skip", "reason": "lockfile_and_manifest_unchanged"})

    # Build and fixture output can contain paths or data. Publish structured outcomes only.
    for name, priority, cmd in checks(plan):
        changed = None if plan["selection"] == "full" else set(plan["changed_paths"])
        record(run_check(name, priority, cmd, changed))
    lines = [f"# Audit `{plan['sha']}`", "", "| Priority | Status | Check |", "| --- | --- | --- |"]
    lines += [f"| {row.get('priority') or '—'} | {row['status']} | {row['name']} |" for row in rows]
    (args.report / "SUMMARY.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    return int(any(row["status"] == "fail" for row in rows))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("plan", "run"))
    parser.add_argument("--base", default="")
    parser.add_argument("--full", action="store_true")
    parser.add_argument("--plan", required=True, type=Path)
    parser.add_argument("--report", type=Path, default=Path(tempfile.gettempdir()) / "independent-audit")
    parser.add_argument("--audit-binary", default="cargo-audit")
    parser.add_argument("--advisory-db", default="")
    args = parser.parse_args()
    if args.action == "plan":
        make_plan(args)
        return 0
    return execute(args)


if __name__ == "__main__":
    raise SystemExit(main())
