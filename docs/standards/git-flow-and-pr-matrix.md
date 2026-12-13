# Git and review for Nhevio

Use the fork and branch in [AGENTS](../../AGENTS.md). Direct commits to `lite/implementation` are supported. A review branch or PR is optional unless requested. Base it on the verified working branch and target that same branch. Upstream branch, PR and tagging conventions do not authorize merging, publishing or running releases here.

## Scale by the highest affected risk

| Tier | Examples | Minimum evidence |
| --- | --- | --- |
| 1. Small | Typo, documentation, narrow presentation change | One observable criterion, focused diff review, relevant link, fixture or visual check. No separate plan. |
| 2. Standard | Local defect, feature, refactor | Short outcome and non-goals, affected boundaries, regression and neighboring cases, focused review and results. Include a rollback note if state or behavior changes. |
| 3. High | Architecture, protocol, crypto, account isolation, migrations, deletion, installer or release | Before coding, document alternatives, contracts, failure modes, migration and rollback. Use the [ADR index](../adr/README.md) for durable decisions. Review design and final diff independently. Require relevant platform evidence and human review before release or irreversible rollout. |

Escalate by impact even for a one-line patch. Split a broad change by independently testable user outcomes. Map each requirement to a change and a check. Identify conflicts, uncovered criteria and unnecessary work before implementation. Keep unresolved checks visible. Reuse an existing decision or handover. A new specification file per task is unnecessary.

## Review and verification

- Self-review each diff. For high risk or disputed behavior, give an authorized independent reviewer the acceptance criteria, base and candidate SHAs or exact patch, evidence and unresolved risks. Ask for correctness against scope first, then security, performance, failure paths and maintainability. Reviewers should inspect the source and challenge assumptions.
- Record findings with severity, file or function, observable consequence and reproduction. Verify feedback against code. Fix blockers, rerun affected checks and request re-review of material changes. Document any disagreement with evidence. If independent review is unavailable, record it as pending, continue safe work and keep the relevant release gate open. Self-review and automated audit are distinct from independent review.
- Use the [test matrix](testing-and-fixtures.md#checks). Record actual commands, platform, revision, results and remaining risks. A failed, skipped, stale or unavailable check cannot establish a pass. A PR, when used, can summarize what, why, how, verification and rollback with links to existing evidence.

## Publish a checkpoint

1. Inspect status and diff. Stage only intended files. Review `git diff --cached` and run `git diff --cached --check`. Exclude private data, dumps, logs and build artifacts. Keep unrelated formatting separate.
2. Make each validated change atomic. Use `<type>(<scope>): <imperative summary>` in English, at most 72 characters, no final period. Types include feat, fix, refactor, perf, test, docs, chore, ci and style. Use a module scope such as chat, store, gui, docs or ci. Explain why in short bullets. Mark breaking changes with `!` and link the decision.
3. Existing authorization to implement, commit and push covers routine milestones in that scope. Do not demand another plan or confirmation. If publication is outside scope, keep the local result and state what remains. Never force-push over another contributor.
4. Recheck the remote. If it advanced, reconcile without discarding work and revalidate the combined change. Push with `git push origin HEAD:refs/heads/lite/implementation` and compare the remote SHA to `git rev-parse HEAD`. Report local, pushed and CI status separately. Tagging, public release and destructive actions need their own authority.

For optional topic branches use `feature/`, `fix/`, `hotfix/`, `core/`, `docs/` or `chore/` and a short kebab-case name. Public distribution follows the [product gates](../../PROJECT_SPEC.md#validation) and [security standard](security-and-cryptography.md). Upstream `v*` tags can trigger release automation.
