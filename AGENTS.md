# Nhevio engineering entry point

Use this file for Codex Cloud, Codex Local, Google Antigravity and other agents. If the client does not discover it, open it explicitly. No framework, shared chat or local memory is required.

## Resume from GitHub

1. Check `git status -sb`, `git remote -v` and `git rev-parse HEAD`. Verify [huykhue-maker/ctdozlite](https://github.com/huykhue-maker/ctdozlite) and compare with `git ls-remote origin refs/heads/lite/implementation`. Fetch and fast-forward a clean checkout if behind. Preserve local work and reconcile divergence before publishing. If offline, label the base unverified and recheck before push. Keep `main` and `lite/windows-baseline` untouched.
2. Read the [current handover](HANDOVER.md#checkpoint) and [product scope](PROJECT_SPEC.md#scope). These and AGENTS are the minimum context. Keep HANDOVER short. Open [archived evidence](HANDOVER_HISTORY.md) only for the relevant milestone. GitHub's branch, committed tests and evidence are shared state. PROJECT_SPEC defines intended behavior. Verify observed behavior against the tested revision, which may precede HEAD. Follow only relevant links to [open issues](KNOWN_ISSUES.md), [detailed requirements](DEVELOPMENT_REQUIREMENTS.md) or history.
3. Continue the approved scope immediately. Resolve routine choices locally. Ask only for material ambiguity, missing authority or a decision that changes risk or scope. Do not repeat accepted investigations without conflicting evidence.

## Work to observable outcomes

Use the [risk tiers and review rules](docs/standards/git-flow-and-pr-matrix.md). Keep small tasks inline. For architecture changes review the design before implementation.

1. State the user outcome, boundaries and measurable pass conditions. Trace the affected data flow, owners, error paths and tests. Reuse verified findings and look for counterexamples. Check relevant standards below.
2. For a defect, reproduce the original symptom on the affected revision with an isolated fixture. Record expected vs actual, find the first incorrect transition, test one hypothesis against a working case. If blocked, record the gap and test independently verifiable local behavior. Avoid speculative fixes.
3. Choose the smallest safe change. Add a failing regression where feasible, verify why it fails, implement, rerun, then refactor while green. Include negative and unaffected cases. For each confirmed production defect keep the test or document the obstacle and repeatable manual check.
4. Review the diff against the original criteria. Check data correctness, privacy, security, resource bounds, cancellation, failure recovery and maintainability. Run [relevant checks](docs/standards/testing-and-fixtures.md#checks) on the final changes. Inspect exit codes, failures, skips and warnings. Map each criterion to observed evidence or a remaining gap.
5. Update the affected contract and [handover](HANDOVER.md#checkpoint) at meaningful milestones. Commit and push validated changes when authorized, verify remote SHA and report in Vietnamese. Use [validation levels](PROJECT_SPEC.md#validation). Leave device checks open when needed.

## Find the boundary

- Native Rust 2021, derived from [ctdozlite](https://github.com/ctdoteam1110/ctdozlite). Preserve attribution and licenses. `src/main.rs` and `src/lib.rs` are entry points. Lite uses egui in `src/gui.rs` and `src/gui/`. `WorkerCmd` → Tokio in `src/gui/worker.rs` → `GuiEvent`. Keep network, disk, SQLite and crypto off the UI thread. Full also has `src/tui.rs` and `src/ui.rs`.
- `src/chat.rs`, `src/socket.rs`, `src/history_sync.rs` and its submodules handle conversations, transport and sync. `src/store.rs` owns SQLite. See `src/media.rs`, `src/call.rs` and `src/audio.rs` for media. Preserve account isolation and idempotency.
- Preserve service limits, user confirmation and authentication in `src/session.rs`, `src/login.rs` and `src/qr.rs`. Hosts belong in `src/endpoints.rs`. Preserve ParamCipher v2 and signkey in `src/param_cipher.rs` and `src/crypto.rs`. Protocol changes need authorized evidence, sanitized notes in `re-notes/` and regression coverage.
- Use synthetic fixtures and isolated profiles in development and CI. No live accounts in Cloud. Keep personal data, logs, QR, databases, credentials and captures out of Git. Follow [session safety](SESSION_SECURITY.md). For field reports use the [feedback loop](DEVELOPMENT_REQUIREMENTS.md#feedback), [log schema](RUNTIME_LOG_SPEC.md) and [event map](OBSERVABILITY_MAP.md). Trace runtime events in `src/lifecycle_diagnostics.rs`. Review `src/logger.rs` and `src/voip_log.rs` separately for legacy diagnostics.

## Read by task

Read applicable standards before editing. Use English for code comments and standards, Vietnamese for product documentation and UI.

- [API and IPC](docs/standards/api-design-and-error-handling.md) · [Concurrency](docs/standards/concurrency-and-locking.md) · [SQLite](docs/standards/database-and-migrations.md) · [Security](docs/standards/security-and-cryptography.md)
- [Tests](docs/standards/testing-and-fixtures.md) · [Comments](docs/standards/code-comment-taxonomy.md) · [Domain and ADRs](docs/standards/domain-docs.md) · [Issues](docs/standards/issue-tracker.md)
- [Cloud setup](docs/lite/CODEX_CLOUD.md) · [Windows setup](docs/lite/setup-windows.ps1) · [Design](DESIGN_SYSTEM.md) · [Benchmarks](PERFORMANCE_BASELINE.md) · [Windows deliverables](PROJECT_SPEC.md#delivery)
