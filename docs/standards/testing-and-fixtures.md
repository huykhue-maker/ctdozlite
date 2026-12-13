# Testing & Fixture Standards

The [check matrix](#checks) separates edition tests from Windows evidence. Verify actual CI results for the candidate SHA.

---

## 1. Test Hierarchy

Prefer new public behavior regressions in `tests/`. Preserve existing module tests in `src/` for private behavior. [Repository invariants](../../scripts/check_invariants.py) check source hygiene and boundaries. They do not enforce a test directory.

| Level | Location | Naming |
| :--- | :--- | :--- |
| **Module / Regression Integration** | `tests/` directory (`tests/<area>_regressions.rs` or `tests/<area>_integration.rs`) | Descriptive `fn` names testing public APIs of `zalo_rust::*` |
| **Protocol Fixture** | `tests/` + sanitized `re-notes/` / `tests/fixtures/` | `tests/protocol_<topic>.rs` |

Naming pattern: `fn <behaviour>_when_<condition>()`.

```rust
// tests/store_integration.rs
#[test]
fn upsert_is_idempotent_for_same_msg_id() { /* INV-4 */ }
```

Rules:

- One behaviour per test; a failure must name the broken behaviour.
- No external network or live service calls. Isolated loopback servers may supply synthetic responses for transport tests.
- Tests must not read or write the user's real `session.json` or database.
- Tag assertions that verify a domain invariant with `// (INV-N)`.

---

## 2. Fixtures & Builders

There is no DB-backed factory system; use small builders and static fixtures.

| Pattern | Location | Rule |
| :--- | :--- | :--- |
| **Static JSON fixture** | `tests/fixtures/<name>.json` | Synthetic equivalent of the observed shape. Never include cookies, `zpw_sek`, `zpw_enk`, IMEI or phone numbers. |
| **Builder** | Local builder such as `group()` in [rc10_group_members](../../tests/rc10_group_members.rs) | Start with valid defaults and override only the field under test. |
| **Object mother** | `fn standard_thread()`, `fn group_thread()` | Named domain presets for readability. |
| **In-memory store** | `MessageStore::open(":memory:")` | Default for store tests. Use an isolated temporary file to test WAL, reopen, rollback or recovery. |

Rules:

- For protocol fixtures state the observation date and known `error_code` in a companion comment or filename (`get_last_msgs_2026-10-21.json`).
- No fixture may contain real user data.
- Builders return plain structs; no hidden global state.

---

## 3. SUT Isolation

- Test the module under test directly; do not route through GUI or worker unless the boundary is the SUT.
- GUI/worker tests assert on emitted `GuiEvent` variants and resulting state. Use synthetic screenshots for visual acceptance.
- Crypto tests are known-answer tests: fixed key + fixed plaintext → fixed ciphertext.
- Use synthetic frames to test parsing and protocol failures.

---

## 4. What Must Be Tested

| Area | Minimum coverage |
| :--- | :--- |
| `crypto.rs` | AES roundtrip, known-answer vectors, `md5_hex` vector, `sign_key` parameter set. |
| `param_cipher.rs` | Encode/decode roundtrip + known-answer vector. |
| `store.rs` | Upsert idempotency, delete-for-me, thread ordering (INV-4). |
| `socket.rs` | Frame encode/decode, unknown-frame survival, inflate path. |
| `session.rs` | `session.json` roundtrip, cookie attachment, expiry handling. |
| `chat.rs` | Response parsing for success + each documented `error_code`. |
| `endpoints.rs` | Service lookup for every key in `SERVICE_MAP_V3`. |

Protocol parsing changes require a fixture-backed test. If a case cannot be tested automatically, document manual verification steps in the handover or PR (device, flow, observed `error_code`).

---

## 5. Test Data & Secrets

- Never use a live session in tests.
- Never commit captured traffic that still contains credentials.
- Use obviously fake identifiers (`user-1`, `thread-1`, `msg-0001`).
- If an authorized device is essential, record safe manual steps and expected outcomes. Keep personal data and raw captures out of Git.

---

<a name="checks"></a>
## 6. Choose checks by impact

Run from the repository root. Start with the smallest test that could falsify the change. Check that a filter actually executed the intended test. Match the final feature set and target. Use `--offline` only with a populated cache. A blocked dependency or unavailable loopback socket is an environment gap.

| Change | Evidence |
| --- | --- |
| Documentation only | Inspect the staged paths, check links, anchors, commands and claims against current sources, run `git diff --cached --check`. For files embedded in a binary or package, also exercise the consuming build or test. |
| Application behavior | Failing example and control, then targeted suite, neighboring regressions and `python3 scripts/check_invariants.py`. Before handing off a shared-code or release candidate run both edition suites below. Run both for feature-boundary changes. |
| Rust | Check formatting of touched code and run Clippy with the affected feature flags. Compare failures or warnings with the same baseline flags. Resolve new warnings. Report strict `-- -D warnings` failures separately. Avoid unrelated formatting sweeps. |
| Runtime diagnostics | Test detection, normal and ambiguous cases, privacy, buffering and measured overhead. Follow the [feedback loop](../../DEVELOPMENT_REQUIREMENTS.md#feedback). |
| GUI, Windows, packaging | Exercise relevant synthetic fixture scenes and [design checks](../../DESIGN_SYSTEM.md), then the applicable [platform and installer cases](../../PROJECT_SPEC.md#delivery). Record what's still unobserved. |
| Dependencies or release | Inspect lockfile and target-specific feature tree. Run `cargo audit` for each affected lockfile, report advisory snapshot, outstanding warnings and unavailable checks. Use the [release rules](security-and-cryptography.md). |

Example for a shared chat fix, substituting the relevant suite for other tasks.

```bash
cargo test --locked --no-default-features --features lite --test rc10_group_members
cargo test --locked --no-default-features --features lite --no-fail-fast
cargo test --locked --no-fail-fast
cargo clippy --locked --no-default-features --features lite --all-targets
cargo clippy --locked --all-targets
```

The default feature is Full. For a local Lite build use `cargo build --locked --no-default-features --features lite --bin ctdozlite`. Use `cargo build --locked --bin ctdozlite` for Full. Windows CI uses Rust 1.100.1 with MSVC x64. See [Cloud setup](../lite/CODEX_CLOUD.md) for native prerequisites, including CMake compatibility. For changes to the separate TestKit run `cargo test --locked --manifest-path tools/windows-testkit/Cargo.toml` on the supported target. Keep its manifest and lockfile independent.

Record the exact command, revision or base plus diff, edition, target, exit status, totals, ignored tests and remaining manual steps. Rerun after relevant edits. Do not reduce coverage or discard intermittent failures. Track a reproducible case or a named quarantine with a follow-up.

## 7. Benchmarks & Performance Checks

- Any change to the polling loop, media cache or history pagination needs a before/after measurement in the evidence record.
- Benchmark output is a deterministic table or JSON: `task`, `iterations`, `min_ms`, `avg_ms`, `p50_ms`, `p95_ms`, `p99_ms`.
- No emojis or decorative banners in benchmark output.
- Report the hardware/OS and the dataset size alongside the numbers.

---

Before changing runtime defaults run Standard under comparable power, display, hardware and workload conditions. Recalculate from hardware JSON, sample CSV, benchmark JSON and diagnostics locally. Keep Private Bytes, Working Set and Private Working Set separate. Use complete steady windows for slopes. Label synthetic runs, real usage and estimates. Keep external attachment read-only, use Job Objects for launched benchmark processes and send Quit only to the owned temporary profile. See [measurement guidance](../lite/BENCHMARK_WINDOWS.md) and [historical evidence](../lite/phase-5-6.md).

## 8. Review Checklist

- [ ] Behavioral change has a failing example before the fix or a documented manual fallback.
- [ ] Fixtures are sanitized and dated.
- [ ] Store fixtures are isolated and disposable.
- [ ] Invariant assertions are tagged `(INV-N)`.
- [ ] No external network, no real `session.json`, no real user database in tests.
