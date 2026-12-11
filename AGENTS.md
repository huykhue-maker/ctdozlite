# AGENTS.md

Operating guide for AI agents and humans working in this repository.

## Project

`ctdozlite` (`zalo-rust`) is a native Zalo desktop client written in Rust: `egui` GUI, `ratatui` TUI, a Tokio worker for network I/O, and a local SQLite message store. No Node.js, no Electron, no Chromium.

- Working fork: <https://github.com/huykhue-maker/ctdozlite>
- Upstream: <https://github.com/ctdoteam1110/ctdozlite>
- Rust 1.100.1 for Windows Lite CI / edition 2021
- Product docs are Vietnamese (`docs/`, `README.md`); engineering standards are English (`docs/standards/`)

## Commands

| Task | Command |
| :--- | :--- |
| Build (debug) | `cargo build --locked` |
| Build (release binary) | `cargo build --release --locked --bin ctdozlite` |
| Test | `cargo test --locked` |
| Format | `cargo fmt --all` |
| Lint | `cargo clippy --all-targets -- -D warnings` |
| Run GUI | `cargo run -- --gui` |
| Run TUI | `cargo run -- --tui --qr` |

`CMAKE_POLICY_VERSION_MINIMUM=3.5` is required when building against CMake 4.x (see `docs/KHAC_PHUC_SU_CO.md`).

## Nhevio Windows Lite

- Continue from `lite/implementation`. Preserve `lite/windows-baseline` as measurement history. Keep `main` untouched during Lite work.
- Read [PROJECT_SPEC.md](PROJECT_SPEC.md) and [HANDOVER.md](HANDOVER.md) before choosing the next milestone.
- Use `--no-default-features --features lite` for the Lite edition. Keep Sync V2, GUI chat, attachments, calling and notifications in scope.
- On Windows x64, use [the setup script](docs/lite/setup-windows.ps1) and the [portable test guide](docs/lite/RUN_LITE_WINDOWS.md). The workflow named **Nhevio Windows x64** produces the portable artifact.
- The standalone Windows TestKit lives in [tools/windows-testkit](tools/windows-testkit/README_VI.md). Use its separate manifest and lockfile. Keep TestKit dependencies out of the app.
- Use isolated temporary profiles and synthetic fixtures. Keep real Zalo accounts, sessions and personal data out of development and CI.
- Each Cloud task has an isolated workspace. Reuse its checkout and the saved environment when present. [Cloud setup](docs/lite/CODEX_CLOUD.md)

## Architecture Map

| Path | Responsibility |
| :--- | :--- |
| `src/main.rs` | CLI entry; selects GUI or TUI mode |
| `src/lib.rs` | Library surface shared by binaries and tests |
| `src/gui.rs`, `src/gui/` | egui app shell, worker bridge, messages, modals, theme, stickers, workspace |
| `src/gui/worker.rs` | Tokio runtime; `WorkerCmd` / `WorkerEvent` boundary between UI and network |
| `src/tui.rs`, `src/ui.rs` | ratatui terminal client |
| `src/chat.rs` | Message and thread operations against the Zalo chat API |
| `src/session.rs` | `session.json`, cookies, service map, request signing and params |
| `src/login.rs`, `src/qr.rs` | QR and password login flows |
| `src/socket.rs` | WebSocket transport, frame codec, push/pull command IDs |
| `src/param_cipher.rs` | `ParamCipher v2` request encoding |
| `src/crypto.rs` | AES-CBC/GCM helpers, MD5 `signkey` |
| `src/media.rs` | Attachments, images, stickers, voice payloads |
| `src/call.rs`, `src/audio.rs` | VoIP signalling and audio capture/playback |
| `src/store.rs` | SQLite persistence (`messages`, `threads`) |
| `src/endpoints.rs` | Single source of truth for service hosts |
| `src/logger.rs`, `src/voip_log.rs` | Diagnostic logging and call tracing |

## Non-Negotiables

- **Never commit secrets.** `session.json`, `*.db`, cookies, `zpw_sek`, `zpw_enk`, IMEI and capture dumps stay out of Git (`.gitignore`, `SESSION_SECURITY.md`).
- **No blocking work on the UI thread.** Network, disk and crypto go through `WorkerCmd`; the UI only renders and sends commands.
- **All hosts live in `src/endpoints.rs`.** Never hardcode a Zalo host elsewhere.
- **Every outbound request goes through the standard path:** params → `ParamCipher v2` → `signkey` → session cookie attachment.
- **Comments in English, user-facing strings in Vietnamese.** See the comment taxonomy below.
- **Do not silently change protocol behaviour.** Any change to params, signing, frame IDs or cipher flow requires evidence (capture, note in `re-notes/`) and a test or documented manual verification.

## Engineering Standards

MUST read the corresponding standard file under `docs/standards/` before modifying related code or tests:

- **Issue tracking & tickets** → `docs/standards/issue-tracker.md`
- **Domain glossary & ADRs** → `docs/standards/domain-docs.md`
- **Comments & docstrings** → `docs/standards/code-comment-taxonomy.md`
- **API calls, IPC, and error handling** → `docs/standards/api-design-and-error-handling.md`
- **SQLite schema and migrations** → `docs/standards/database-and-migrations.md`
- **Threads, channels, locks, and races** → `docs/standards/concurrency-and-locking.md`
- **Tests, fixtures, and benchmarks** → `docs/standards/testing-and-fixtures.md`
- **Secrets, crypto, and session handling** → `docs/standards/security-and-cryptography.md`
- **Branches, commits, and PRs** → `docs/standards/git-flow-and-pr-matrix.md`

## Phase 5–6 measurement rules

- Recalculate machine results from hardware JSON, sample CSV, benchmark JSON and run diagnostics. Keep user exports and temporary profiles out of Git.
- Keep Private Bytes, Working Set and Private Working Set separate. Use complete, steady-state observations for memory slopes and use matching power, display and workload conditions for comparisons.
- Keep Windows TestKit and its offline fixture out of production dependencies. External process attachment uses query-only handles. TestKit can request Quit through private stdin for an explicitly launched temporary Lite profile.
- TestKit 1.1 markers describe user observations. Do not report functional validation or real hardware improvements from CI fixtures. [Phase 5–6 evidence](docs/lite/phase-5-6.md)

## Phase 6.1 automatic benchmark

- Standard is the default plan. Exercise the Windows ZIP checks for a full synthetic run, cancellation before start and cancellation after package validation. Preserve finished stage evidence in partial handoffs.
- Label headless fixture output, interactive Windows observations and authenticated usage separately. Use Job Object ownership for launched processes and read-only handles for external comparisons.

## Nhevio release candidate

- The Windows Lite package stages the built `ctdozlite.exe` as `App/Nhevio.exe`. Preserve the internal app ID, profile paths, session protection and SQLite schema when changing branding. Verify PE metadata, app-local DLLs, the daily ZIP and the Developer TestKit ZIP on the Windows runner.
- Use the same silhouette and theme tokens for the app and TestKit. Inspect startup with a temporary profile and fixture UI at narrow widths, and verify Windows DPI and keyboard input on-device. [Design system](DESIGN_SYSTEM.md)
- Benchmark Standard before changing runtime defaults. Keep Windows observations distinct from Linux and fixture results. Record the exact artifact commit and ZIP SHA-256 in `HANDOVER.md`. [Performance baseline](PERFORMANCE_BASELINE.md)

- Phạm vi phát triển mới nhất và checklist tiếp quản được lưu trong [DEVELOPMENT_REQUIREMENTS.md](DEVELOPMENT_REQUIREMENTS.md).
