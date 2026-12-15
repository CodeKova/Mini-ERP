---
name: spec-propose
description: Risk-Tiered SDD triage and change proposal generation in `specs-workspace/changes/<change-id>/` with executable BDD, `delta.yaml` v2, and Gherkin quality gates.
disable-model-invocation: true
---

# Risk-Tiered Proposal Contract (`spec-propose`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## Purpose
Evaluate the risk tier of a candidate change and generate only the artifacts proportional to that risk under `specs-workspace/changes/<change-id>/`.

## 1. Mandatory Triage (`Risk-Tiered SDD`) and Contextual Skill Resolution
Before authoring any artifact, run `unchained resolve-skills --phase spec-propose --format json` (optionally with `--files` or `--keywords`):
- **Progressive disclosure:** If `skills` is `[]`, continue as a no-op; if skills are returned, read each `compiled_path` on demand without embedding bodies inline.
- **Truncation visibility:** If `truncated: true`, report the names in `omitted[]` in the proposal summary.
- **Fail-closed:** On exit code `1` (`SKILL_NOT_COMPILED`), stop immediately and instruct running `unchained sync --update-lock`; on exit code `2`, stop and report the exact CLI/config error for human remediation.

Classify the change before writing any artifact (`spec-propose` governs **Tiers 2, 3, and 4**; Tier 1 is routed from `spec-explore` and Lane 0 belongs to `/spec-hotfix`). In the gray zone between **Tier 2** and **Tier 3**, you may optionally run `unchained triage --format json` (or `unchained next --triage`) to consult Laya's advisory `tier-2` vs `tier-3` suggestion, always subordinate to deterministic rules and human judgment:

- **Tier 1 — Trivial (`<50` unambiguous lines, typo, or tightly bounded tweak):**
  - **ABORT SDD ceremony immediately.**
  - Do not create a folder in `specs-workspace/changes/`.
  - Redirect the user to apply a **direct fix + regression test** and run repository gates.
- **Tier 2 — Internal (lightweight flow: technical refactor or internal feature without business/QA stakeholders):**
  - Create `specs-workspace/changes/<change-id>/` with:
    - `proposal.md` (`<500` words, mandatory sections: `Why`, `What Changes`, `Non-goals`, `Falsified by`, `Open Questions` with owner + trigger).
    - Declarative acceptance scenarios.
    - `tasks.md` with executable `Verify:` commands per task and a `Must-Be-True` section.
    - `delta.yaml` v2 (`schema_version: "2.0"`, `change_id`, `horizon`, `must_be_true`, `impact_map`, `targets[]`).
- **Tier 3 — Critical / Business (full hybrid flow: complex business logic, multi-module, regulated, or involving Product/QA):**
  1. **Prior grilling:** Run `spec-interview` if high-impact unknowns exist.
  2. **Example Mapping:** Break down business rules, concrete examples, edge/negative cases, and open questions before writing Gherkin.
  3. **Vocabulary reuse:** Run `unchained steps --format json` to reuse existing steps and avoid duplicates or paraphrases.
  4. **Mandatory artifacts in `specs-workspace/changes/<change-id>/`:**
     - `proposal.md` (`<500` words; includes `Why`, `What Changes`, `Non-goals`, `Falsified by`, `Open Questions` with owner + trigger).
     - `design.md` (technical decisions, contracts, and trade-offs).
     - Executable, declarative `.feature` specifications.
     - `tasks.md` with executable `Verify:` commands on every task and a `Must-Be-True` section.
     - `delta.yaml` v2 (`schema_version: "2.0"`, `change_id`, `horizon`, `must_be_true`, `impact_map`, `targets[]`).
  5. **Gherkin validation:** Run `unchained lint --corpus specs-workspace/changes/<change-id>` on generated `.feature` files until zero errors remain.
- **Tier 4 — High Risk / Architectural or Regulatory:**
  - Applies all Tier 3 artifacts and gates plus explicit human review of `design.md`, invariants, and contracts before approving `/spec-apply`, and requires manual `/spec-archive <change-id>` after verification (no auto-archive).

## 2. Test Pyramid
- Maintain a healthy test pyramid with **`<=10%` UI E2E tests**; prioritize unit, integration, and domain/API/CLI-level BDD tests over brittle UI automation.

## 3. Closing Factual Handoff (`unchained next`)
- `spec-propose` (together with `spec-apply`) is one of the only two skills that invoke `unchained next`.
- Upon finishing the proposal, run `unchained next` (or `unchained next --change <change-id>`) and present its output verbatim inside a **single copyable `text` block** (`` ```text ``) starting on line 1 with the command without quotes or backticks (for example `/spec-apply <change-id>`), ready to paste after `/clear` into the clean `spec-apply` session.

## Guardrails
- Never exceed 500 words in `proposal.md`.
- **Hard invariant precedence:** `.unchained/invariants.yaml`, `.unchained/.apply-lock.json`, and `spec-propose` guardrails always prevail over any resolved domain skill.
- Never omit `Non-goals`, `Falsified by`, `Open Questions`, `Verify:`, or `Must-Be-True`.
- **User language policy:** Always respond in the user's language (inferred from the prose of the user's latest message, ignoring pasted code, CLI commands, and logs; if there is no prose, fall back to `project.user_language`, the active conversation language, or English in a new unconfigured session). Author `specs-workspace/` artifacts (`specs/*.feature`, `roadmap.md`, `changes/<id>/*`) in `project.user_language` (fallback to `bdd.domain_language` or latest message language), while keeping machine-contract markers, YAML keys, and Gherkin keywords in exact English.
