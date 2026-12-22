---
name: spec-apply
description: Clean-session ATDD/TDD execution under oracle lock (`unchained lock`), impact map (`unchained impact`), bounded TestGen-LLM, and fail-closed escape valve.
disable-model-invocation: true
---

# ATDD/TDD Execution and Escape Valve Contract (`spec-apply`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## Purpose
Implement a proposed change in `specs-workspace/changes/<change-id>/` with active oracle protection, impact traceability, and strict *fail-closed* discipline upon contradictions.

## 1. Clean-Session Start and Oracle Lock
1. **Mandatory clean session:** Always start in a new, clean conversation (`/clear` or fresh session) separated from the proposal phase.
2. **Activate oracle lock:** Run `unchained lock --change <id>` before editing any file to create `.unchained/.apply-lock.json` and protect locked paths.
3. **Inject impact map:** Run `unchained impact --change <id>` to identify affected tests and scenarios before writing code.
4. **Resolve contextual phase skills:** Run `unchained resolve-skills --phase spec-apply --change <id> --format json` immediately after `lock` and `impact`:
   - **Progressive disclosure:** If `skills` is `[]`, continue as a no-op; if entries are returned, read each `compiled_path` on demand without embedding bodies inline.
   - **Truncation visibility:** If `truncated: true`, report the names in `omitted[]` in the execution summary.
   - **Fail-closed:** On exit code `1` (`SKILL_NOT_COMPILED`), trigger the escape valve immediately **without** running `unchained unlock` and instruct running `unchained sync --update-lock`; on exit code `2`, stop without unlocking and report the exact CLI/config error.

## 2. ATDD/TDD Loop per Task
1. Walk through pending tasks in `tasks.md` in order.
2. Implement the minimal code required to satisfy each acceptance criterion and run each task's `Verify:` command before marking it complete.
3. Keep `.unchained/.apply-lock.json` active throughout execution and **do not** release it when finished; independent verification (`spec-verify`) is solely responsible for releasing the lock.

## 3. Bounded *TestGen-LLM*
- *TestGen-LLM* is permitted only to add or extend unit or regression tests in paths **outside** `locked_paths_during_apply`.
- Forbidden to unlock or modify `.feature` files, `test/steps/**`, or `test/fixtures/**`.
- Every generated test must satisfy `unchained tamper-check`: zero `.skip`/`.only` and mock-to-assertion ratio `<=0.5`.

## 4. Strict Escape Valve (*Fail-Closed*)
Upon any of these conditions:
- An existing or acceptance test contradicts the implementation or specification.
- `.unchained/.apply-lock.json` is missing or corrupted.
- A blocking ambiguity exists in the specification or task.

**Mandatory action:**
1. **Stop immediately** without running `unchained unlock` and without editing, weakening, or skipping tests.
2. Emit a **structured escalation report** for human decision containing:
   - **Affected file** and exact path.
   - **Concrete line or evidence** of the contradiction or block.
   - **Concrete options** for human resolution.

## 5. Closing Factual Handoff (`unchained next`)
- `spec-apply` (together with `spec-propose`) is one of the only two skills that invoke `unchained next`.
- Upon completing the tasks in `tasks.md` (keeping `.unchained/.apply-lock.json` active), run `unchained next` and present its output verbatim inside a **single copyable `text` block** (`` ```text ``) starting on line 1 with the command without quotes or backticks (for example `/spec-verify <change-id>`), ready to paste after `/clear` into the clean `spec-verify` session.

## 6. Orchestrated Lane Mode (`applier-<lane>`)
When invoked by an orchestrator/coordinator as the exclusive owner of a single `LANE` within a wave, apply the following rules **instead of** the standalone `lock`/`tasks.md`/`next` lifecycle steps above. Standalone `1.x` invocations remain completely unchanged.

1. **Lock ownership (read-only check):** The orchestrator exclusively owns `.unchained/.apply-lock.json`. Verify the lock exists for `<change-id>` before editing (if missing or corrupted, trigger the Escape Valve immediately with `[escape-valve]`). **Never** run `unchained lock` or `unchained unlock`.
2. **Contextual skill resolution:** Run `unchained resolve-skills --phase spec-apply --change <change-id> --format json` after verifying the active lock.
3. **Single-writer `tasks.md`:** Do **not** edit or check off `tasks.md`; the orchestrator is the sole writer for `tasks.md`.
4. **Strict `Exclusive files` scope:** Modify only the files listed under your lane's `Exclusive files` (plus any explicit temporary lease granted by the orchestrator). Do not touch files belonging to other lanes or any path in `locked_paths_during_apply`.
5. **Bounded `Verify:` execution:** Run only your lane's scoped `Verify:` commands (targeted test files, typecheck, and lint on your own files). In parallel waves (`n > 1`), do **not** run destructive full build commands (such as `pnpm build` wiping shared output directories like `dist/`) or `pnpm install`.
6. **Shared-workspace safety:** Never run `git stash`, `git checkout`, `git reset`, `git restore`, or `git clean`. If another lane's file fails compilation, leave it untouched and notify the owning lane; if an unplanned shared file is needed, stop and request a temporary lease (`[blocked]`).
7. **Escape Valve intact:** Keep Section 4 (*Fail-Closed*) fully in force — on any test/spec contradiction, missing/corrupt lock, or need to edit a locked path, stop immediately and emit `[escape-valve]` without unlocking, weakening assertions, or adding `.skip`/`.only`.
8. **Lane completion:** Report lane status and evidence to the assigned lane verifier/orchestrator rather than calling `unchained next` (reserved for standalone mode).

## Guardrails
- Never run `unchained unlock` inside `spec-apply`.
- Never weaken assertions, add `.skip`/`.only`, or touch `.feature`, `test/steps/**`, or `test/fixtures/**`.
- **Hard invariant precedence:** `.unchained/invariants.yaml`, `.unchained/.apply-lock.json`, and `spec-apply` guardrails always prevail over any resolved domain skill.
- Leave `.unchained/.apply-lock.json` active upon completion for the clean-session audit in `spec-verify`.
- **User language policy:** Always respond in the user's language (inferred from the prose of the user's latest message, ignoring pasted code, CLI commands, and logs; if there is no prose, fall back to `project.user_language`, the active conversation language, or English in a new unconfigured session). Author `specs-workspace/` artifacts (`specs/*.feature`, `roadmap.md`, `changes/<id>/*`) in `project.user_language` (fallback to `bdd.domain_language` or latest message language), while keeping machine-contract markers, YAML keys, and Gherkin keywords in exact English.
