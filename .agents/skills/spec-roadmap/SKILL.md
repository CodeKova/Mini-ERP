---
name: spec-roadmap
description: Manages `specs-workspace/roadmap.md` across three horizons (`now`, `next`, `future`), preventing speculative over-specification and tracking `Open Questions` promotion.
disable-model-invocation: true
---

# Horizon Roadmap Contract (`spec-roadmap`)

## Language Check (First Step)
1. Always respond in the user's language: determine it before any other step from the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## Purpose
Keep `specs-workspace/roadmap.md` (thin index) and `specs-workspace/roadmap-sot.md` (1:1 Source of Truth) aligned with the real state of the repository using three strict time horizons (`now`, `next`, `future`).

## Mandatory Flow
1. **Verify workspace state:** Run `unchained status --format json` and read `specs-workspace/roadmap.md` along with active changes in `specs-workspace/changes/`. Run `unchained roadmap-index --check` to confirm existing `roadmap-sot.md` line ranges are synchronized.
2. **Run two-round interview before consolidating a roadmap:** Before creating or substantially reworking a roadmap, invoke `spec-interview` in **two fixed rounds of 5 `A/B/C` questions** (Round 1: scope, horizon, architecture, risks; Round 2: contracts, edge cases, success criteria, priority).
3. **Classify each capability into exactly one horizon:**
   - **`now` (Active increment):** Exact specification, closed scope, and executable acceptance criteria ready for `/spec-propose`.
   - **`next` (Upcoming increment):** Bounded scope with an explicit list of `Open Questions` assigned with **owner (`owner`)** and **resolution trigger (`trigger`)**.
   - **`future` (Future possibilities):** High-level intent only (1–2 lines per capability). **Forbidden** to create speculative `.feature` files, detailed contracts, or architectural abstractions in `future` until the capability is promoted to `next` or `now`.
4. **Promotion and `Open Questions`:**
   - Before promoting an item from `future` to `next`, define its bounded scope and `Open Questions` (owner + trigger).
   - Before promoting from `next` to `now`, resolve blocking `Open Questions`; if high-impact ambiguities remain, invoke `spec-interview`.
5. **Maintain `specs-workspace/roadmap-sot.md` 1:1 with explicit HTML anchors:**
   - Wrap each active/next increment block in `<!-- sot:increment id="<id>" -->` ... `<!-- /sot:increment -->`.
   - Wrap the shared architecture section in `<!-- sot:section id="shared-architecture" -->` ... `<!-- /sot:section -->`.
   - Keep `specs-workspace/roadmap.md` concise as an index referencing each anchor with exact 1-based inclusive line ranges: `SoT: [roadmap-sot.md#L<a>-L<b>](roadmap-sot.md#L<a>-L<b>) \`L<a>-L<b>\`` under `## Active Increment` / `## Next Increment`, plus the `shared-architecture` range in the header.
6. **Reindex and verify fail-closed:** After editing `roadmap-sot.md` or `roadmap.md`, run `unchained roadmap-index --reindex` (updates only `roadmap.md`; never writes if `ANCHOR_MISSING`, `ANCHOR_DUPLICATE`, or `ANCHOR_UNCLOSED` findings exist) and confirm exit code `0` with `unchained roadmap-index --check`.

## Closing Recommended Handoff (LLM in `text` Block)
- Upon updating the roadmap, present a single copyable `text` block (`` ```text ``) containing:
  - **Line 1:** `/spec-...` command without quotes or backticks (for example `/spec-explore <next-item>` or `/spec-propose <change-id>`) or `## Next Recommended Steps`.
  - **Body:** `Progress`, `Key Artifacts/Decisions`, and `Next Goal`.
  - **Closed-Door checklist (zero implicit context):** Include exact repository paths (`specs-workspace/roadmap.md`, `specs-workspace/roadmap-sot.md` ranges), increment/item IDs, horizon status, and a verifiable success criterion so the next clean session can act without memory of this chat.
  - **Advisory *Self-Refine* audit (non-blocking):** Before emitting the block, quickly verify isolation, position of critical rules, concision, positive framing, and verifiability (see `auto-prompt-engineering`). *Self-Refine* is strictly advisory and **never** blocks deterministic Loop 1 gates (`pnpm test`, `tamper-check`, `check-invariants`, or `unchained unlock`).
  - **Placeholder note:** If the emitted block contains any `[PLACEHOLDER]` or `<placeholder>` token, add a brief note below the block explicitly listing each field to fill in before running it.

## Guardrails
- Never author `.feature` scenarios or `delta.yaml` for items classified in `future`.
- Never hand-edit `roadmap-sot.md` line numbers in `roadmap.md` without verifying via `unchained roadmap-index --reindex` and `unchained roadmap-index --check`.
- Never bypass structural anchor findings (`ANCHOR_MISSING`, `ANCHOR_DUPLICATE`, `ANCHOR_UNCLOSED`); fix the anchors in `roadmap-sot.md` first.
- Every `Open Question` in `next` must have explicit `owner` and `trigger`.
