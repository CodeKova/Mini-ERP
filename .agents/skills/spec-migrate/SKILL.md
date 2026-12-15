---
name: spec-migrate
description: Non-destructive, fail-closed migration of Spec Kit (0.x/1.x) and OpenSpec repositories into dual governance (.unchained/) and living specifications (specs-workspace/).
disable-model-invocation: true
---

# Unified Migration Contract (`spec-migrate`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## Purpose
Migrate repositories using **Spec Kit** (`0.x` or `1.x` under `.specify/`) or **OpenSpec** (under `openspec/`) into dual-governance architecture (`.unchained/`) and living specifications (`specs-workspace/`) deterministically, non-destructively, and *fail-closed*.

## Mandatory Fail-Closed Guards (Before Writing)
1. **Fresh-init surgical merge vs. populated `.unchained/`:**
   - Allow surgical merge into `.unchained/` **only** when `.unchained/` is in *fresh-init* state: only the base files created by `unchained init` exist (`.unchained/project-profile.yaml`, `.unchained/hooks.yaml`, `.unchained/skills-registry.yaml`, `.unchained/skills/`), with **no** `.unchained/invariants.yaml`, **no** `.unchained/project-guidelines.md`, and **no** custom `.feature` files outside `specs-workspace/specs/example.feature`. In *fresh-init* mode, preserve existing `.unchained/project-profile.yaml`, `.unchained/hooks.yaml`, and `.unchained/skills-registry.yaml`.
   - If `.unchained/invariants.yaml`, `.unchained/project-guidelines.md`, or custom `.feature` files already exist and the user has not granted explicit overwrite/merge confirmation, **ABORT immediately** (*fail-closed*) without modifying any existing file.
2. **Coexistence of `.specify/` and `openspec/`:**
   - If both `.specify/` and `openspec/` exist simultaneously, require **explicit user selection** before migrating: Spec Kit only, OpenSpec only, or sequential execution with explicit conflict resolution. Never silently merge contradictory rules across sources.
3. **Strict source validation:**
   - **Spec Kit 1.x:** if `.specify/feature.json` is declared or expected by a 1.x layout and is missing or contains invalid/corrupted JSON, operate **fail-closed**: report the exact file path and parse error without writing partial state.
   - **OpenSpec:** validate `openspec/config.yaml` (if present); if it contains invalid/corrupted YAML or if no migratable artifacts exist under `openspec/`, operate **fail-closed** without writing partial state.
4. **Intact preservation:**
   - **Never** delete `.specify/` or `openspec/` automatically upon completing or aborting migration. Preserve both directories intact as read-only backups until the human decides to remove them manually.

## Layout Discovery
1. Run `unchained status --format json` to inspect current workspace state before proposing or writing changes.
2. Inspect detected legacy layouts without mutating them:
   - **Spec Kit 0.x:** `.specify/memory/constitution.md` and `specs/NNN-*/` directories.
   - **Spec Kit 1.x:** adds `.specify/feature.json`, `contracts/`, and `data-model.md`.
   - **OpenSpec:** `openspec/project.md`, `openspec/config.yaml`, `openspec/specs/`, `openspec/changes/`, and `openspec/changes/archive/`.

## Governance Bifurcation & OpenSpec Mapping
Classify every rule, axiom, or convention into strictly separated planes:

1. **Hard Plane -> `.unchained/invariants.yaml`:**
   - Migrate only mechanically verifiable rules that have an explicit executable command (`mode: binary` or `mode: metric`).
   - **Forbidden to invent heuristic shell commands** for ambiguous axioms or rules without explicit mechanical verification.
2. **Soft Plane -> `.unchained/project-guidelines.md` (`<100` lines):**
   - Migrate design heuristics, style preferences, and advisory criteria under `Prefer`, `Avoid`, and `Context-Dependent` sections.
3. **Unverifiable or ambiguous axioms:**
   - Route them to `.unchained/project-guidelines.md` or record them in `Open Questions` with explicit `owner` and `trigger`; never turn them into fabricated commands inside `.unchained/invariants.yaml`.
4. **Spec Kit (`0.x` / `1.x`) mapping:**
   - Bifurcate `.specify/memory/constitution.md` into `.unchained/invariants.yaml` and `.unchained/project-guidelines.md`.
   - Consolidate `specs/NNN-*/`, `contracts/`, and `data-model.md` into `specs-workspace/specs/*.feature` (`@sc-...` tags) and `specs-workspace/roadmap.md`.
5. **OpenSpec (`openspec/`) mapping:**
   - `openspec/project.md` and `openspec/config.yaml` -> update/augment `.unchained/project-profile.yaml` (preserving *fresh-init* settings unless confirmed), `.unchained/invariants.yaml` (verifiable commands only), and `.unchained/project-guidelines.md` (heuristics; unverifiable items in `Open Questions` with `owner` and `trigger`).
   - `openspec/specs/` -> declarative consolidation into `specs-workspace/specs/*.feature` with `@sc-...` tags.
   - `openspec/changes/archive/` -> preserve intact as read-only history (never duplicate into `specs-workspace/changes/archive/`).
   - `openspec/changes/<id>/` (active changes) -> inventory in `specs-workspace/roadmap.md` under `## Next Increment` or `Open Questions` without fabricating synthetic `delta.yaml` files.

## Specification Migration and Validation
1. Compile and pin the skills registry with `unchained sync --update-lock`.
2. Validate the generated corpus with `unchained lint specs-workspace/specs --corpus` and verify invariants with `unchained check-invariants`.

## Structured Migration Report (Mandatory)
Upon completion (or abort), emit a **structured migration report** with three explicit sections:
- **Migrated:** files created or updated in `.unchained/` and `specs-workspace/`, including bifurcated invariants and guidelines.
- **Non-migratable / Deferred:** axioms or active changes without verifiable commands routed to `.unchained/project-guidelines.md`, `specs-workspace/roadmap.md`, or `Open Questions` (`owner` + `trigger`).
- **Manual follow-up:** pending human steps and a reminder that `.specify/` / `openspec/` (including `openspec/changes/archive/`) remain intact as read-only backups.

## Closing Recommended Handoff (LLM in `text` Block)
- After emitting the structured report, present a single copyable `text` block (`` ```text ``) containing:
  - **Line 1:** `/spec-...` command without quotes or backticks (for example `/spec-roadmap` or `/spec-explore <topic>`) or `## Next Recommended Steps`.
  - **Body:** `Progress`, `Key Artifacts/Decisions`, and `Next Goal`.

## Guardrails
- Never delete `.specify/` or `openspec/`, and never overwrite populated `.unchained/` governance without explicit user confirmation.
- Never silently merge conflicting rules when `.specify/` and `openspec/` coexist.
- Never fabricate shell commands for unverifiable axioms in `.unchained/invariants.yaml`, and never fabricate synthetic `delta.yaml` files for active `openspec/changes/<id>/` entries.
- **User language policy:** Always respond in the user's language (inferred from the prose of the user's latest message, ignoring pasted code, CLI commands, and logs; if there is no prose, fall back to `project.user_language`, the active conversation language, or English in a new unconfigured session). Author `specs-workspace/` artifacts (`specs/*.feature`, `roadmap.md`, `changes/<id>/*`) in `project.user_language` (fallback to `bdd.domain_language` or latest message language), while keeping machine-contract markers, YAML keys, and Gherkin keywords in exact English.
