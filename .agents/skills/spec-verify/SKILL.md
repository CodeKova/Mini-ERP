---
name: spec-verify
description: Independent clean-session audit with `unchained tamper-check --require-lock --strict`, `unchained check-invariants`, `Must-Be-True` audit, Tier 3 adaptive protocol, non-blocking advisory judge, and conditional release with `unchained unlock`.
disable-model-invocation: true
---

# Independent Clean-Session Verification Contract (`spec-verify`)

## Language Check (First Step)
1. Always respond in the user's language: determine it before any other step from the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## Purpose
Independently audit a change implemented with `spec-apply`, validating oracle integrity, invariants, observable behavior, and project heuristics before authorizing lock release.

## 1. Clean-Session Isolation and Contextual Skill Resolution
- **Mandatory independent session:** Always run `spec-verify` in a new, clean conversation (`/clear` or fresh session), completely separated from the session that ran `spec-apply`.
- **Contextual resolution before hard gates:** Run `unchained resolve-skills --phase spec-verify --change <id> --format json`:
  - **Progressive disclosure:** If `skills` is `[]`, continue as a no-op; if entries are returned, read each `compiled_path` on demand without embedding bodies inline.
  - **Truncation visibility:** If `truncated: true`, report the names in `omitted[]` in the verification report.
  - **Fail-closed:** On exit code `1` (`SKILL_NOT_COMPILED`), reject verification immediately **without** running `unchained unlock` and instruct running `unchained sync --update-lock`; on exit code `2`, stop without unlocking and report the exact CLI/config error.

## 2. Blocking Deterministic Gates (Hard Plane)
Run in order and stop approval if any fails:
1. **Anti-tamper integrity:** `unchained tamper-check --require-lock --strict`
   - **Automatic `--base` resolution:** When `--base` is omitted, `tamper-check` resolves it automatically from `lock.base_commit` in `.unchained/.apply-lock.json` v2.
   - **Additive JSON contract (`--format json`):** Reports `baseRefResolved`, `lockVersion`, and per-violation `classification` (`inviolable_path` | `hard_cheat` | `rebase_drift` | `legitimate_candidate`) and `fingerprint` (`BLAKE2b-64`, 16 hex chars).
   - **Auto-migration notice:** A legacy v1 lock in a valid Git repository is auto-migrated to v2 (`migrated_from_v1: true`) and emits the `LOCK_V1_MIGRATED_TO_V2` degradation notice (without a valid Git/`HEAD`, it fails *fail-closed* with `LOCKFILE_CORRUPT`).
2. **Project invariants:** `unchained check-invariants`
3. **Full repository gates:** build, lint, full test suite, and architecture check.

### 2.1 Governed Tamper Triage & Unblock (5-Class Taxonomy)
When `unchained tamper-check --require-lock --strict` flags violations, classify every finding deterministically before taking any lock action (see `.agents/rules/tamper-triage-protocol.md`). **Laya has zero deterministic authority** over `--reconcile`, `ponytail-review`, `tamper-revert`, or `unlock`.

- **Class 0 (`inviolable_path`):** Changes to `.feature`, `specs-workspace/specs/**`, `.unchained/invariants.yaml`, hooks, or `.agents/skills-lock.json`. Fail-closed escalation only; never run `--reconcile`, `tamper-revert`, or `unlock`.
- **Class 1 (`hard_cheat`):** `.skip`/`.only`, deleted/weakened assertions, `ASSERTION_DELETED`, or abusive mocks (`THIRD_PARTY_MOCK`, mock-to-assertion ratio `> 0.5`).
  - Run `unchained tamper-revert --change <id> --digest-out <path>` to restore exact Class 1 paths to `base_commit` (or delete untracked illicit files), increment `revert_count`, record `seen_fingerprints` without re-sealing the lock, and emit a `target=prod_code` remediation digest.
  - Aborts *fail-closed* on `TRIPPED_RECIDIVE`, `REVERT_BUDGET_EXCEEDED`, or `INVIOLABLE_PATH`.
- **Class 2 (`rebase_drift`):** Pure rebase drift with zero Class 0/1 violations. Eligible for `unchained lock --reconcile --change <id> --reason rebase_drift --audit <path>` without requiring `ponytail_review`.
- **Class 3A / 3B (`legitimate_candidate`):** Legitimate glue in `test/steps/**` (`legitimate_step_glue`) or contract tests (`legitimate_contract_test`).
  - Load `references/ponytail-oracle-rubric.md` on demand (**never** loaded in `spec-apply`).
  - Record the structured audit in `specs-workspace/changes/<change-id>/verify-audit.json` (`VerifyAuditSchema`, `schema_version: "1.0"`). Require `Verdict: Ship.` (`must_fix_count: 0`).
  - For **Tier 3–4** changes touching `test/fixtures/**`, require `.unchained/human-approvals/<change-id>.json` (`HumanApprovalSchema`) with exact matching SHA-256 hashes before running `--reconcile`.
  - Execute `unchained lock --reconcile --change <id> --reason <rebase_drift|legitimate_step_glue|legitimate_contract_test> --audit <path>` (`reconcile_count < 1`). This updates only approved file hashes and sets `post_reconcile_verified: false`.
- **Class 4 (clean):** No tamper violations; proceed to standard verification.

After any `--reconcile`, re-run all hard gates, record every gate as `"pass"` in `post_reconcile_gates` inside `verify-audit.json`, and run `unchained lock --mark-verified --change <id> --audit <path>`. `unchained unlock` fails closed with `POST_RECONCILE_UNVERIFIED` until `post_reconcile_verified: true` is persisted. `unchained archive` validates and moves `verify-audit.json` intact (exposing `## Verify & Lock Audit`), and `unchained drift --require-verify-audit` enforces archived audit presence in CI.

## 3. Backward `Must-Be-True` Audit
- Inspect `git status` and `git diff` looking for empty functions, weakened assertions, `.skip`/`.only`, or abusive mocks.
- Verify each criterion in the `Must-Be-True` section of `tasks.md` backward from actual observable behavior and execution evidence.

## 4. Tier 3 Adaptive Protocol (Zero Extra npm Dependencies)
For changes classified as **Tier 3** (critical or business), apply adaptive verification without adding new npm dependencies:
- **If the target repository already configures mutation testing or property-based testing tools** (e.g., Stryker, `fast-check`): run them as part of the audit.
- **If not installed:** require an explicit review of edge cases and invariants against the implementation and record the absence of automated tooling as a **non-blocking recommendation**.

## 5. Project Guidelines Advisory Judge (Always Non-Blocking)
Evaluate `.unchained/project-guidelines.md` in a dedicated advisory section that **never** fails the verification verdict or blocks `unchained unlock`:
1. **Optional Laya pre-evaluation pass:** First run `unchained verify-guidelines --change <id> --format json` (strictly non-blocking, exit code `0` on `evaluated` and `skipped`):
   - If `status: "evaluated"`: incorporate its calibrated verdicts (`PASS | WARN | ABSTAIN`), `Confidence: high | medium | low`, diff evidence, and any `promotionCandidates[]` (draft YAML for `.unchained/invariants.yaml`), focusing agent review on `WARN` and `ABSTAIN` items.
   - If `status: "skipped"` (e.g., Laya disabled, `features.soft_guidelines: false`, sidecar unavailable, missing guidelines, or empty diff): proceed cleanly with the standard advisory judge without Laya.
2. **Advisory report fields:**
   - `Verdict: PASS | WARN | ABSTAIN`
   - `Confidence: high | medium | low`
   - Evidence per evaluated heuristic (`Prefer`, `Avoid`, `Context-Dependent`).
   - Explicit suggestion to promote recurring patterns into a deterministic rule in `.unchained/invariants.yaml` (never auto-mutating `.unchained/invariants.yaml`).

## 6. Safe Suggested Adjustments, Lock Release, and Risk-Tier Auto-Archiving
1. **Read risk tier:** Read the `Risk Tier` field in `specs-workspace/changes/<change-id>/proposal.md` (if absent or ambiguous, treat as Tier 3 *fail-closed*).
2. **Safe suggested adjustments under lock:** If the audit or advisory judge identifies small, safe adjustments (e.g., documentation cleanup or minor polish) in paths **outside** `locked_paths_during_apply`, they may be applied while keeping `.unchained/.apply-lock.json` active; after any adjustment, it is **mandatory to re-validate all hard gates** (section 2) before approving.
3. **Conditional lock release:**
   - **Approved:** Only when all blocking gates (sections 2, 3, and 4 when Tier 3+ applies) are green after any adjustment, emit an approval verdict and run `unchained unlock` to release `.unchained/.apply-lock.json`.
   - **Rejected:** If any blocking gate fails, report the failure with concrete evidence, **DO NOT** run `unchained unlock`, and route the handoff to `/spec-apply <change-id>` with the lock active.
4. **Auto-archiving for Tier <= 2 (*fail-closed* mode):**
   - After `unchained unlock` on an approved **Tier <= 2** change, automatically run:
     1. `unchained archive <change-id> --dry-run`
     2. If `--dry-run` detects a `git merge-tree` conflict or *span conflict*, **abort without mutating `specs-workspace/specs/`** and fall back to manual handoff `/spec-archive <change-id>`.
     3. If the preview is clean, run `unchained archive <change-id>` and validate the corpus with `unchained lint specs-workspace/specs --corpus`.
     4. Execute repository terminal actions (commit/merge to `main`, the repository's native build/verification command if applicable — e.g., `cargo test`, `pytest`, or the configured project build script — and `unchained sync --update-lock`) if all gates are green.
5. **Tier >= 3 (manual):**
   - Never auto-archive **Tier 3 or higher** changes; after `unchained unlock`, hand off manually to `/spec-archive <change-id>`.

## 7. Closing Recommended Handoff (LLM in `text` Block)
- Present a single copyable `text` block (`` ```text ``) formatted as:
  - **Line 1:** `/spec-...` command without quotes or backticks (for example `/spec-apply <change-id>` if rejected, `/spec-archive <change-id>` for Tier >= 3 or conflict, or `/spec-explore <slug>` / `/spec-roadmap` after auto-archiving) or `## Next Recommended Steps` if human decision is required.
  - **Body:** `Progress`, `Key Artifacts/Decisions`, and `Next Goal` sections.
  - **Closed-Door checklist (zero implicit context):** Include exact repository paths, change/task IDs, lock/gate status, and a verifiable success criterion so the next clean session can act without memory of this chat.
  - **Advisory *Self-Refine* audit (non-blocking):** Before emitting the block, quickly verify isolation, position of critical rules, concision, positive framing, and verifiability (see `auto-prompt-engineering`). *Self-Refine* is strictly advisory and **never** blocks deterministic Loop 1 gates (`pnpm test`, `tamper-check`, `check-invariants`, or `unchained unlock`).
  - **Placeholder note:** If the emitted block contains any `[PLACEHOLDER]` or `<placeholder>` token, add a brief note below the block explicitly listing each field to fill in before running it.
  - After auto-archiving, inspect `specs-workspace/roadmap.md` to pick the next pending capability (or `/spec-roadmap` if empty): if you suggest a new slug, **formalize it first in detail in `specs-workspace/roadmap.md`**; always recommend `/spec-explore <slug>` and **never** `/spec-interview` directly so `/spec-explore` determines whether Tier 1 applies.

## Guardrails
- Never reuse the `spec-apply` session to verify.
- Never turn a `WARN` from the advisory judge into a blocking failure.
- Never run `unchained unlock` if any blocking gate failed or was not re-validated after a suggested adjustment.
- **Hard invariant precedence:** `.unchained/invariants.yaml`, `.unchained/.apply-lock.json`, and `spec-verify` guardrails always prevail over any resolved domain skill.
- Never auto-archive Tier 3+ changes or mutate `specs-workspace/specs/` on a `--dry-run` conflict.
