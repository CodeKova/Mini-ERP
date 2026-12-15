---
name: spec-wire
description: Explicit, phase-isolated management of external skill wires in `.unchained/wires/<phase>.yaml` (`wire`, `unwire`, `list`) with deterministic verification.
disable-model-invocation: true
---

# Explicit Phase-Isolated Wiring Contract (`spec-wire`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## Purpose
Connect, disconnect, or list external skills in phase-isolated manifests under `.unchained/wires/<phase>.yaml` only upon explicit human request, preventing implicit injection or cross-phase leakage.

## Allowed Wirable Phases
Only the 4 wirable phases (`WIRABLE_SKILL_PHASES`) accept manifests under `.unchained/wires/`:
- `spec-explore` → `.unchained/wires/spec-explore.yaml`
- `spec-propose` → `.unchained/wires/spec-propose.yaml`
- `spec-apply` → `.unchained/wires/spec-apply.yaml`
- `spec-verify` → `.unchained/wires/spec-verify.yaml`

Any other phase (`spec-init`, `spec-interview`, `spec-roadmap`, `spec-reconcile`, `spec-archive`, `spec-migrate`, `spec-wire`) is **non-wirable** and must be rejected *fail-closed*.

## Supported Operations
1. **`wire <skill> --to <phase>` or `wire <skill> --to all`:**
   - For a single phase, edit only `.unchained/wires/<phase>.yaml`.
   - For `--to all`, explicitly update all 4 `.unchained/wires/<phase>.yaml` files (never write wildcards `*`).
   - Verify that `<skill>` exists in `.unchained/skills-registry.yaml` and that its local `SKILL.md` exists before wiring; if missing from the registry, add it first with its local `source`.
   - Idempotent on duplicate `(skill, phase)`: update optional signals (`paths`, `tags`, `keywords`) or leave unchanged without duplicating the entry.
2. **`unwire <skill> --from <phase|all>`:**
   - Remove the `<skill>` entry from the target manifest `.unchained/wires/<phase>.yaml` (or all 4 files if `--from all`).
3. **`list`:**
   - Inspect all 4 `.unchained/wires/<phase>.yaml` files and present a summary of active wires per phase (and their optional signals).

## Mandatory Post-Mutation Verification
After any `wire` or `unwire` operation, always run:
1. `unchained sync --update-lock`
2. `unchained resolve-skills --phase <target> --format json` (for each modified phase)

## Closing Recommended Handoff (LLM in `text` Block)
- Present a single copyable `text` block (`` ```text ``) formatted as:
  - **Line 1:** `/spec-...` command without quotes or backticks (for example `/spec-explore <slug>` or `/spec-propose <change-id>`) or `## Next Recommended Steps`.
  - **Body:** `Progress`, `Key Artifacts/Decisions`, and `Next Goal`.
- This skill emits a recommended LLM handoff; it does not delegate closing to external handoff automation.

## Guardrails
- **Active lock (`apply-lock`):** If `.unchained/.apply-lock.json` exists and is active, **abort immediately** any mutation (`wire` or `unwire`) without touching files.
- **Fail-closed rejection:** Reject non-wirable phases, missing local `SKILL.md` files, and self-wiring (`skill === phase`).
- **No wildcards or remote sources:** Never write `*` in `.unchained/wires/` or download skills from remote URLs.
- **Hard invariant precedence:** `.unchained/invariants.yaml` and `.unchained/.apply-lock.json` always prevail over any wired skill.
- **User language policy:** Always respond in the user's language (inferred from the prose of the user's latest message, ignoring pasted code, CLI commands, and logs; if there is no prose, fall back to `project.user_language`, the active conversation language, or English in a new unconfigured session). Author `specs-workspace/` artifacts (`specs/*.feature`, `roadmap.md`, `changes/<id>/*`) in `project.user_language` (fallback to `bdd.domain_language` or latest message language), while keeping machine-contract markers, YAML keys, and Gherkin keywords in exact English.
