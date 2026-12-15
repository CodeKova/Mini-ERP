---
name: spec-reconcile
description: Reverse reconciliation for Lane 0 (`<24h`, `needs-spec-reconcile`) via `unchained drift --format json`, generating `.feature` and `delta.yaml` v2 validated with `unchained lint --corpus`.
disable-model-invocation: true
---

# Reverse Reconciliation Contract — Lane 0 (`spec-reconcile`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## Purpose
Reconcile production hotfixes applied under **Lane 0** (`<24h` grace window tagged with `needs-spec-reconcile` in the commit) against living specifications in `specs-workspace/specs/`.

## Mandatory Flow
1. **Detect pending drift:** Run `unchained drift --format json` to list commits and modified files pending reconciliation (`needs-spec-reconcile`).
2. **Guided fail-safe on multiple hotfixes:**
   - If `unchained drift --format json` reports **more than 1 pending hotfix** (`>1` unreconciled commit or change group), **PAUSE immediately** and require an **explicit scope selection** from the user (which hotfix or group to reconcile first) before generating any artifact.
   - Forbidden to automatically bundle unrelated hotfixes into a single change.
3. **Generate reconciliation artifacts in `specs-workspace/changes/<change-id>/`:**
   - Create or update `.feature` scenarios reflecting the actual behavior fixed in production.
   - Generate `delta.yaml` v2 (`schema_version: "2.0"`, `change_id`, `horizon: "now"`, `must_be_true`, `impact_map`, `targets[]`).
   - Generate a minimal `tasks.md` that includes the hotfix regression test verification (`Verify:`) and `Must-Be-True`.
   - **No prior living spec case:** If the hotfix modified source code with no prior `.feature` file in `specs-workspace/specs/`, create a new target `.feature` file and explicitly record `base_sha256: null` in `delta.yaml` v2.
4. **Validate Gherkin quality:** Run `unchained lint --corpus specs-workspace/changes/<change-id>` on generated `.feature` files until zero errors remain before proceeding to verification and archiving. Lane 0 drift remains active until the change is archived in `specs-workspace/changes/archive/`.

## Closing Recommended Handoff (LLM in `text` Block)
- Upon completing reconciliation, present a single copyable `text` block (`` ```text ``) containing:
  - **Line 1:** `/spec-verify <change-id>` without quotes or backticks (to audit and archive under the standard workflow, with auto-archive in Tier <= 2).
  - **Body:** `Progress`, `Key Artifacts/Decisions`, and `Next Goal`.

## Guardrails
- Do not skip the `<24h` window or remove the `needs-spec-reconcile` marker without having generated and validated `.feature` + `delta.yaml` v2.
- Never fabricate a non-existent `base_sha256` for new specifications; strictly use `base_sha256: null`.
- **User language policy:** Always respond in the user's language (inferred from the prose of the user's latest message, ignoring pasted code, CLI commands, and logs; if there is no prose, fall back to `project.user_language`, the active conversation language, or English in a new unconfigured session). Author `specs-workspace/` artifacts (`specs/*.feature`, `roadmap.md`, `changes/<id>/*`) in `project.user_language` (fallback to `bdd.domain_language` or latest message language), while keeping machine-contract markers, YAML keys, and Gherkin keywords in exact English.
