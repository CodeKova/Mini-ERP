---
name: spec-verify
description: Independent clean-session audit with `unchained tamper-check --require-lock --strict`, `unchained check-invariants`, `Must-Be-True` audit, Tier 3 adaptive protocol, non-blocking advisory judge, and conditional release with `unchained unlock`.
disable-model-invocation: true
---

# Independent Clean-Session Verification Contract (`spec-verify`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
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
2. **Project invariants:** `unchained check-invariants`
3. **Full repository gates:** build, lint, full test suite, and architecture check.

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
     4. Execute repository terminal actions (commit/merge to `main`, `pnpm build`, and `unchained sync --update-lock`) if all gates are green.
5. **Tier >= 3 (manual):**
   - Never auto-archive **Tier 3 or higher** changes; after `unchained unlock`, hand off manually to `/spec-archive <change-id>`.

## 7. Closing Recommended Handoff (LLM in `text` Block)
- Present a single copyable `text` block (`` ```text ``) formatted as:
  - **Line 1:** `/spec-...` command without quotes or backticks (for example `/spec-apply <change-id>` if rejected, `/spec-archive <change-id>` for Tier >= 3 or conflict, or `/spec-explore <slug>` / `/spec-roadmap` after auto-archiving) or `## Next Recommended Steps` if human decision is required.
  - **Body:** `Progress`, `Key Artifacts/Decisions`, and `Next Goal` sections.
  - After auto-archiving, inspect `specs-workspace/roadmap.md` to pick the next pending capability (or `/spec-roadmap` if empty): if you suggest a new slug, **formalize it first in detail in `specs-workspace/roadmap.md`**; always recommend `/spec-explore <slug>` and **never** `/spec-interview` directly so `/spec-explore` determines whether Tier 1 applies.

## Guardrails
- Never reuse the `spec-apply` session to verify.
- Never turn a `WARN` from the advisory judge into a blocking failure.
- Never run `unchained unlock` if any blocking gate failed or was not re-validated after a suggested adjustment.
- **Hard invariant precedence:** `.unchained/invariants.yaml`, `.unchained/.apply-lock.json`, and `spec-verify` guardrails always prevail over any resolved domain skill.
- Never auto-archive Tier 3+ changes or mutate `specs-workspace/specs/` on a `--dry-run` conflict.
- **User language policy:** Always respond in the user's language (inferred from the prose of the user's latest message, ignoring pasted code, CLI commands, and logs; if there is no prose, fall back to `project.user_language`, the active conversation language, or English in a new unconfigured session). Author `specs-workspace/` artifacts (`specs/*.feature`, `roadmap.md`, `changes/<id>/*`) in `project.user_language` (fallback to `bdd.domain_language` or latest message language), while keeping machine-contract markers, YAML keys, and Gherkin keywords in exact English.
