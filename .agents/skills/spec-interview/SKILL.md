---
name: spec-interview
description: Runs a structured clarification round (Grilling) in a single table of at most 5 A/B/C questions before authoring specifications, eliminating silent assumptions, anchoring bias, and premature over-specification of distant horizons.
disable-model-invocation: false
---

# Structured Interview Contract (`spec-interview`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## When to Activate
- Automatically during `/spec-init`, when creating or refining `specs-workspace/roadmap.md`, and in `/spec-explore` or `/spec-propose` whenever high-impact unknowns or risks of misaligned acceptance tests exist.
- Manually when the user invokes `/spec-interview`.
- **Skip** for Tier 1 changes (`<50` unambiguous lines) or when all material decisions are already resolved with verifiable evidence in the repository.

## Mandatory Rules
1. **Non-redundancy:** Before asking, inspect code, `.unchained/project-profile.yaml`, `.unchained/invariants.yaml`, `specs-workspace/specs/`, and the output of `unchained steps --format json`. Never ask facts inferable from the repository.
2. **Horizon awareness (`now` / `next` / `future`):** Calibrate question depth to the active horizon:
   - `now`: close exact decisions and verifiable criteria.
   - `next`: bound scope and record `Open Questions` with `owner` and `trigger`.
   - `future`: keep high-level intent; forbid premature over-specification of details.
3. **One single table per round, at most 5 questions:** If more than 5 open unknowns remain, strictly select the Top 5 by `(Impact × Uncertainty)` balancing critical categories (security, boundary contracts, data modeling, UX/behavior, compliance, and testing strategy).
4. **Exactly 3 mutually exclusive options (`A`, `B`, `C`):**
   - **Option A (Most recommended):** Aligned with `.unchained/invariants.yaml`, lowest rework risk, and Lean simplicity.
   - **Option B (Viable alternative):** Defensible trade-off with explicit compromises.
   - **Option C (Least recommended):** Higher friction or technical risk alternative.
5. **Separate research from commitment (anti-waterfall):** When a question depends on unproven uncertainty, include running a bounded experiment or deferring the capability to `Open Questions` instead of forcing premature specification.
6. **Example Mapping preparation (Tier 3):** Include at least one question about critical edge or negative cases (zero/negative quantities, concurrency, timeouts, permissions, or boundary failures).

## Output Format
1. Brief header (max 3 lines) summarizing facts already inferred from the repository and the active horizon (`now` / `next` / `future`).
2. Single Markdown table with exact columns:
   `| # | Category | Question | Option A (Most recommended) | Option B (Viable alternative) | Option C (Least recommended) |`
3. Brief closing inviting compact answers (e.g., `1A 2B 3A`) or declaring which unknowns move to `Open Questions` with **owner (`owner`)** and **resolution trigger (`trigger`)**.

## Closing Recommended Handoff (LLM in `text` Block)
- Once interview answers are settled, present a single copyable `text` block (`` ```text ``) containing:
  - **Line 1:** `/spec-...` command without quotes or backticks (for example `/spec-propose <change-id>` or `/spec-roadmap`) or `## Next Recommended Steps`.
  - **Body:** `Progress`, `Key Artifacts/Decisions`, and `Next Goal`.

## Guardrails
- Never exceed 5 questions per round or ask facts already verifiable in the repository.
- **User language policy:** Always respond in the user's language (inferred from the prose of the user's latest message, ignoring pasted code, CLI commands, and logs; if there is no prose, fall back to `project.user_language`, the active conversation language, or English in a new unconfigured session). Author `specs-workspace/` artifacts (`specs/*.feature`, `roadmap.md`, `changes/<id>/*`) in `project.user_language` (fallback to `bdd.domain_language` or latest message language), while keeping machine-contract markers, YAML keys, and Gherkin keywords in exact English.
