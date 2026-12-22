---
name: spec-init
description: Initializes a greenfield or brownfield repository with Unchained, performing read-only inspection, bounded onboarding interview, dual-governance setup, optional migration, and clean retirement.
disable-model-invocation: true
---

# Initialization Contract (`spec-init`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## Purpose
Initialize or normalize a **greenfield** or **brownfield** repository to operate with `unchained`, completing Phase 2 conversational onboarding across `.unchained/`, `specs-workspace/`, and `.agents/rules/` without inventing unverified commands or overwriting existing rules without confirmation.

## Mandatory Flow
1. **Read-Only Repository Inspection:**
   - Run `unchained status --format json` (and `unchained init` if the workspace is not yet initialized) to collect `detectedMigrations`, selected `agents`, `scriptType`, and the `laya` summary (`enabled`, `model`, `endpoint`).
   - Inspect `.unchained/project-profile.yaml` (if present) and the repository in read-only mode before mutating any governance or rule file: stack manifests (`package.json`, `pyproject.toml`, `go.mod`, `Cargo.toml`, etc.), real build/lint/test scripts, BDD runner/harness configuration (e.g., `tests/bdd.rs` in Rust with `cucumber-rs`, or equivalent), existing `AGENTS.md`, `.agents/rules/`, CI workflows, `CODEOWNERS`, and legacy directories (`.specify/`, `openspec/`).
2. **Bounded Onboarding Interview (1 Round, Max 5 A/B/C Questions):**
   - Present a single table of at most 5 A/B/C questions following the `spec-interview` format, pre-filled with real repository findings:
     1. Preferred `project.user_language` and `bdd.domain_language` (valid BCP-47 tag, e.g., `"en"`, `"es"`, `"es-AR"`).
     2. Branch and PR workflow strategy.
     3. Confirmation of real verified commands for invariants and BDD runner alignment toward `specs-workspace/specs/` (if applicable, e.g., `tests/bdd.rs` in Rust/`cucumber-rs`).
     4. Opt-in selection for Laya sidecar activation (if `laya.enabled` is `false` or absent), stack/docs rules, `.unchained/wires/`, `.unchained/overrides/`, CI templates, and `CODEOWNERS`.
     5. Confirmation to run `spec-migrate` when `detectedMigrations` is non-empty (`.specify/` or `openspec/`).
   - Escalate to an additional `/spec-interview` round only if critical architectural or domain unknowns remain unresolved.
3. **Dual Governance, Universal Rules Core, and Opt-In Artifacts:**
   - **Hard Plane (`.unchained/`):**
     - `.unchained/project-profile.yaml`: `project.name`, `project.repo_type`, `project.user_language`, `bdd.domain_language` (matching `project.user_language` by default), `bdd.gherkin_keywords_language: "en"` (**never recommend changing Gherkin keywords**), `ubiquitous_glossary`, and `step_definitions_globs`. Preserve any existing `laya:` block (including `use_calibrated_defaults: true`) when updating the profile.
     - **BDD Runner Alignment:** Document/align the project's BDD harness (e.g., `tests/bdd.rs` in Rust with `cucumber-rs`, or equivalent in other stacks) so it reads directly from `specs-workspace/specs/` instead of a parallel desynchronized `features/` folder.
     - **Guided Laya Sidecar Setup & Calibration (when `laya.enabled` is `true`):**
       1. Inspect sidecar installation with `unchained laya status --format json`; if not installed, run `unchained laya setup`.
       2. Verify active calibration (`use_calibrated_defaults: true` in `.unchained/project-profile.yaml` and `unchained laya heads list --format json`, installing a local head only if provided by the user). Explicitly clarify that local fine-tuning (`pnpm laya:calibrate --finetune`) requires sufficient prior history in `specs-workspace/changes/archive/` and must not be forced on an empty repository.
       3. Start the sidecar with `unchained laya start --daemon` and validate with `unchained laya status --format json` and `unchained laya doctor --format json`.
       4. If compatible Python (`3.10–3.13`) or GPU is unavailable, degrade cleanly by reporting the `unchained laya doctor` diagnostic without blocking the rest of onboarding.
     - `.unchained/invariants.yaml`: register **only** real commands verified in the repository (`mode: binary` or `mode: metric`), plus `locked_paths_during_apply` and `tamper_detection`. **Forbidden to fabricate heuristic commands**; if no verifiable scripts exist, set `invariants: []` with an explicit follow-up note.
     - `.unchained/hooks.yaml`: `targets`, `guard_command`, and `events` aligned with `scriptType` and selected agents.
   - **Soft Plane (`.unchained/`):**
     - `.unchained/project-guidelines.md`: `<100` lines organized into `Prefer`, `Avoid`, and `Context-Dependent`.
   - **Universal Minimal Rules Core (`.agents/rules/`):**
     - Create `user-language.md`, `git-branch-workflow.md`, and `gherkin-semantics.md` only if missing (never overwrite existing files without confirmation).
   - **`AGENTS.md`:**
     - If `AGENTS.md` already exists, append an additive Unchained section without overwriting prior instructions; if missing, create a concise guide.
   - **Strict Opt-In Artifacts (Never Overwrite Without Confirmation):**
     - Stack-specific or documentation-sync rules (`post-verify-docs-sync.md`, etc.), `.unchained/wires/`, `.unchained/overrides/`, CI workflow templates, and `CODEOWNERS`.
   - Author `specs-workspace/roadmap.md` in `project.user_language`.
4. **Conditional Migration (`spec-migrate`):**
   - If `.specify/` or `openspec/` exists and the user confirmed migration, execute the `spec-migrate` contract before compiling skills.
5. **Compile and Verify:**
   - Run `unchained sync --update-lock`, `unchained check-invariants`, `unchained lint specs-workspace/specs --corpus`, and `unchained doctor --format json` until all gates exit `0`.
6. **Retirement / Retention Lifecycle:**
   - Once all gates are green, explicitly offer the user to **retire** (`rm`) `spec-init/SKILL.md` from each selected agent directory (e.g., `.agents/skills/spec-init/SKILL.md`, `.claude/skills/spec-init/SKILL.md`, `.cursor/skills/spec-init/SKILL.md`) or **keep** it, noting that `unchained init --force` always reinstalls `spec-init/SKILL.md` for future re-onboarding.

## Closing Recommended Handoff (LLM in `text` Block)
- Upon completing initialization, present a single copyable `text` block (`` ```text ``) containing:
  - **Line 1:** `/spec-...` command without quotes or backticks (for example `/spec-roadmap` or `/spec-explore <topic>`) or `## Next Recommended Steps`.
  - **Body:** `Progress`, `Key Artifacts/Decisions`, and `Next Goal`.

## Guardrails
- Do not overwrite existing configurations, `AGENTS.md`, or `.agents/rules/` files without explicit user confirmation.
- Never fabricate shell commands in `.unchained/invariants.yaml`; use `invariants: []` when no verifiable scripts exist.
- Keep `.unchained/invariants.yaml` and `.unchained/project-profile.yaml` valid according to their strict Zod schemas.
- Keep `bdd.gherkin_keywords_language: "en"` and never recommend changing Gherkin keywords (`Feature`, `Rule`, `Scenario`, `Given`, `When`, `Then`, `And`).
- **User language policy:** Always respond in the user's language (inferred from the prose of the user's latest message, ignoring pasted code, CLI commands, and logs; if there is no prose, fall back to `project.user_language`, the active conversation language, or English in a new unconfigured session). Author `specs-workspace/` artifacts (`specs/*.feature`, `roadmap.md`, `changes/<id>/*`) in `project.user_language` (fallback to `bdd.domain_language` or latest message language), while keeping machine-contract markers, YAML keys, and Gherkin keywords in exact English.
