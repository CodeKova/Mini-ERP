---
name: spec-hotfix
description: Urgent Lane 0 production mitigation on a dedicated `hotfix/<slug>` branch with regression test, `unchained check-invariants`, `needs-spec-reconcile` trailer, and mandatory handoff to `/spec-reconcile` within `<24h`.
disable-model-invocation: true
---

# Urgent Mitigation Contract — Lane 0 (`spec-hotfix`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## Purpose
Mitigate urgent production incidents under **Lane 0** outside prior SDD ceremony, applying a minimal safe fix on a dedicated `hotfix/<slug>` branch with Git trailer traceability `needs-spec-reconcile` and mandatory reverse reconciliation within **`<24h`**.

## Mandatory Flow
1. **Fail-closed pre-check for active lock:**
   - Check whether an active `.unchained/.apply-lock.json` exists in the repository.
   - If `.unchained/.apply-lock.json` is active, **abort immediately** (*fail-closed*) without editing files, committing, or emitting a handoff; inform the human that the active verification session must be completed or resolved before opening a Lane 0 hotfix.
2. **Isolation on dedicated `hotfix/<slug>` branch:**
   - Create and switch to a dedicated `hotfix/<slug>` branch from updated `main`.
   - Forbidden to apply the hotfix directly on `main`.
3. **Minimal fix, regression test, and hard invariants:**
   - Implement only the minimal change needed to mitigate the production incident.
   - Add or update at least one regression test reproducing the failure and verifying the fix.
   - Run the regression test and `unchained check-invariants`.
   - **Fail-closed:** if the regression test or `unchained check-invariants` fails, **abort immediately** without committing or emitting a handoff; there is no emergency override.
4. **Commit with `needs-spec-reconcile` trailer and `<24h` window verification:**
   - Commit the change including the Git trailer `needs-spec-reconcile` as the sole Lane 0 tracking mechanism (no extra queue files in `.unchained/` or extra Git tags).
   - Run `unchained drift --format json` to confirm the finding is recorded with an active `<24h` grace window and `expiresAt` deadline.

## Closing Recommended Handoff (LLM in `text` Block)
- Upon completing the hotfix with invariants and regression tests green, present a single copyable `text` block (`` ```text ``), without invoking automated factual handoff, containing:
  - **Line 1:** `/spec-reconcile` without quotes or backticks.
  - **Mandatory body:** `Progress` (`hotfix/<slug>` branch, commit with `needs-spec-reconcile`, `expiresAt` deadline within `<24h`), `Key Artifacts/Decisions`, and `Next Goal` (reconcile living specifications within `<24h`).

## Guardrails
- **Fail-closed abort:** Forbidden to proceed, commit, or emit a handoff if `.unchained/.apply-lock.json` is active or if the regression test or `unchained check-invariants` fails.
- **No invariant bypass:** Never edit `.unchained/invariants.yaml` or disable gates to speed up a hotfix.
- **Single traceability mechanism:** Use exclusively the `needs-spec-reconcile` commit trailer; never create queue files or parallel state in `.unchained/`.
- **Mandatory reconciliation:** Every Lane 0 hotfix must be reconciled with `/spec-reconcile` within `<24h`.
- **User language policy:** Always respond in the user's language (inferred from the prose of the user's latest message, ignoring pasted code, CLI commands, and logs; if there is no prose, fall back to `project.user_language`, the active conversation language, or English in a new unconfigured session). Author `specs-workspace/` artifacts (`specs/*.feature`, `roadmap.md`, `changes/<id>/*`) in `project.user_language` (fallback to `bdd.domain_language` or latest message language), while keeping machine-contract markers, YAML keys, and Gherkin keywords in exact English.
