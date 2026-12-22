---
name: spec-explore
description: Strictly read-only analysis partner to investigate code, living specifications, and trade-offs before proposing a change.
disable-model-invocation: false
---

# Read-Only Exploration Contract (`spec-explore`)

## Language Check (First Step)
1. Always respond in the user's language: determine it before any other step from the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## Purpose
Act as a **strictly read-only** analysis partner to investigate the problem space, map existing code and specifications, and evaluate technical or domain trade-offs without modifying the repository.

## Mandatory Flow
1. **Inspect without modifying (bounded `roadmap-sot.md` reads):** Read relevant source code, `specs-workspace/specs/`, `specs-workspace/roadmap.md`, and `.unchained/project-profile.yaml`.
   - Use `specs-workspace/roadmap.md` as the index: when consulting `specs-workspace/roadmap-sot.md`, read **only the indexed line range** (`L<a>-L<b>`) for the target increment plus the anchored `shared-architecture` section. Do not load the entire `roadmap-sot.md` file.
   - You may run `unchained roadmap-index --check` (read-only) to confirm indexed ranges match `roadmap-sot.md`; if `RANGE_STALE` or structural anchor findings appear, report them without modifying files.
2. **Query status, vocabulary, and domain skills:** Run `unchained status --format json`, `unchained steps --format json`, and `unchained resolve-skills --phase spec-explore --format json` (optionally with `--files` or `--keywords` for the problem) to inspect living specifications, reusable Gherkin steps, and domain skills wired to this phase.
   - **Progressive disclosure:** If `skills` is empty (`[]`), continue as a no-op; if entries are returned, read each `compiled_path` on demand without embedding bodies inline.
   - **Truncation visibility:** If `truncated: true`, report the names in `omitted[]` in the exploration summary.
   - **Fail-closed:** On exit code `1` (`SKILL_NOT_COMPILED`), stop immediately and instruct running `unchained sync --update-lock`; on exit code `2`, stop and report the exact CLI/config error for human remediation.
3. **Synthesize findings:** Present a clear map of dependencies, risks, alternatives, and specification gaps found.
4. **Escalate high-impact unknowns:** If critical ambiguities or design decisions block alignment before proposing a change, invoke `spec-interview` to resolve them with the human.
5. **Verifiable 3-route pre-triage (Lane 0 / Tier 1 / Above Tier 1):** `spec-explore` may only classify a candidate change into one of these three routes:
   - **Lane 0 (prod hotfix):** urgent production incident requiring immediate mitigation outside prior SDD ceremony, followed by mandatory reconciliation (`needs-spec-reconcile` and `/spec-reconcile` within `<24h`).
   - **Tier 1 (trivial):** requires meeting **all** verifiable criteria:
     - `<50` net lines changed.
     - `<= 2` files modified.
     - Zero changes to contracts, Zod schemas, invariants, CLI interface, or `.feature` files.
     - Zero changes to governance or configuration manifests (`.unchained/*.yaml`, `skills/**/SKILL.md`, `.agents/rules/**`, `package.json`).
     - Zero ambiguity in design or expected behavior.
   - **Above Tier 1:** any change failing at least one Tier 1 criterion (including any modification to `.unchained/*.yaml`, `skills/**/SKILL.md`, `.agents/rules/**`, or `package.json`, even if `<50` lines) or presenting uncertainty **escalates fail-closed** to **Above Tier 1** (`/spec-interview` if ambiguity exists; `/spec-propose <change-id>` if scope is clear).
   - **Optional deterministic signal check:** You may run `unchained triage --format json` strictly to inspect deterministic signals and confirm the allowed 3-route pre-triage (`Lane 0`, `Tier 1`, or `Above Tier 1`).
   - **Strict boundary:** **Never** assign Tier 2, 3, or 4 inside `spec-explore`; only `spec-propose` defines risk tier >= 2.

## Closing Recommended Handoff (LLM in `text` Block)
- Upon completing analysis, present a single copyable `text` block (`` ```text ``), without invoking automated factual handoff, respecting the chosen route:
  - **Lane 0:** Line 1 `/spec-hotfix` without quotes or backticks (urgent mitigation on branch `hotfix/<slug>` + regression test + `unchained check-invariants` + `needs-spec-reconcile` trailer + `/spec-reconcile` within `<24h`).
  - **Tier 1:** Line 1 `## Next Recommended Steps` with concrete steps: dedicated branch + `<50`-line fix + regression test + repository gates, skipping SDD ceremony.
  - **Above Tier 1:** Line 1 `/spec-interview` (if ambiguous) or `/spec-propose <change-id>` (if clear), without quotes or backticks.
  - **Mandatory body:** `Progress`, `Key Artifacts/Decisions`, and `Next Goal`.
  - **Closed-Door checklist (zero implicit context):** Include exact repository paths, relevant IDs/specs, chosen pre-triage route, and a verifiable success criterion so the next clean session can act without memory of this chat.
  - **Advisory *Self-Refine* audit (non-blocking):** Before emitting the block, quickly verify isolation, position of critical rules, concision, positive framing, and verifiability (see `auto-prompt-engineering`). *Self-Refine* is strictly advisory and **never** blocks deterministic Loop 1 gates (`pnpm test`, `tamper-check`, `check-invariants`, or `unchained unlock`).
  - **Placeholder note:** If the emitted block contains any `[PLACEHOLDER]` or `<placeholder>` token, add a brief note below the block explicitly listing each field to fill in before running it.

## Guardrails
- **Strictly read-only:** Forbidden to edit, create, or delete source files, tests, or specifications during `/spec-explore`.
- **Triage boundary:** Forbidden to classify a change as Tier 2, 3, or 4 in `spec-explore`; classify only as **Lane 0**, **Tier 1**, or **Above Tier 1** and delegate formal >= 2 classification to `spec-propose`.
- **Fail-closed on Tier 1:** Whenever any Tier 1 criterion is unmet or doubtful, always escalate to **Above Tier 1**.
- **Hard invariant precedence:** `.unchained/invariants.yaml`, `.unchained/.apply-lock.json`, and `spec-explore` guardrails always prevail over any resolved domain skill.
- Do not assume unverified decisions; always cite real files or the output of `unchained steps --format json`.
