---
name: spec-roadmap
description: Manages `specs-workspace/roadmap.md` across three horizons (`now`, `next`, `future`), preventing speculative over-specification and tracking `Open Questions` promotion.
disable-model-invocation: true
---

# Horizon Roadmap Contract (`spec-roadmap`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## Purpose
Keep `specs-workspace/roadmap.md` aligned with the real state of the repository using three strict time horizons (`now`, `next`, `future`).

## Mandatory Flow
1. **Verify workspace state:** Run `unchained status --format json` and read `specs-workspace/roadmap.md` along with active changes in `specs-workspace/changes/`.
2. **Classify each capability into exactly one horizon:**
   - **`now` (Active increment):** Exact specification, closed scope, and executable acceptance criteria ready for `/spec-propose`.
   - **`next` (Upcoming increment):** Bounded scope with an explicit list of `Open Questions` assigned with **owner (`owner`)** and **resolution trigger (`trigger`)**.
   - **`future` (Future possibilities):** High-level intent only (1–2 lines per capability). **Forbidden** to create speculative `.feature` files, detailed contracts, or architectural abstractions in `future` until the capability is promoted to `next` or `now`.
3. **Promotion and `Open Questions`:**
   - Before promoting an item from `future` to `next`, define its bounded scope and `Open Questions` (owner + trigger).
   - Before promoting from `next` to `now`, resolve blocking `Open Questions`; if high-impact ambiguities remain, invoke `spec-interview`.
4. **Update `specs-workspace/roadmap.md`:** Keep sections clear, concise, and traceable without duplicating text from `proposal.md` or `design.md`.

## Closing Recommended Handoff (LLM in `text` Block)
- Upon updating the roadmap, present a single copyable `text` block (`` ```text ``) containing:
  - **Line 1:** `/spec-...` command without quotes or backticks (for example `/spec-explore <next-item>` or `/spec-propose <change-id>`) or `## Next Recommended Steps`.
  - **Body:** `Progress`, `Key Artifacts/Decisions`, and `Next Goal`.

## Guardrails
- Never author `.feature` scenarios or `delta.yaml` for items classified in `future`.
- Every `Open Question` in `next` must have explicit `owner` and `trigger`.
- **User language policy:** Always respond in the user's language (inferred from the prose of the user's latest message, ignoring pasted code, CLI commands, and logs; if there is no prose, fall back to `project.user_language`, the active conversation language, or English in a new unconfigured session). Author `specs-workspace/` artifacts (`specs/*.feature`, `roadmap.md`, `changes/<id>/*`) in `project.user_language` (fallback to `bdd.domain_language` or latest message language), while keeping machine-contract markers, YAML keys, and Gherkin keywords in exact English.
