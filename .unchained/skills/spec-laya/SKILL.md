---
name: spec-laya
description: Idempotent setup, health diagnostics, historical spec-driven calibration/fine-tuning (`--review-dataset`), and head promotion for the optional Laya local semantic sidecar.
disable-model-invocation: true
---

# Optional Laya Sidecar Setup & Calibration Contract (`spec-laya`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to project.user_language in .unchained/project-profile.yaml (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author specs-workspace/ artifacts in project.user_language while preserving machine-contract markers, YAML keys, and Gherkin keywords in exact English.

## Purpose
Provision, diagnose, calibrate, or fine-tune the optional **Laya** local semantic sidecar (`laya-serve`) in an idempotent, *fail-safe* workflow using historical `.feature` specifications, `project-guidelines.md`, and archived proposals as ground truth—without ever blocking Loop 1 or `unchained unlock`.

## 1. Idempotent Startup & Diagnostics
1. Check sidecar state:
   - Run `unchained laya status --format json`.
2. Install if missing:
   - If `installed` is `false`, run `unchained laya setup`.
3. Start daemon if stopped:
   - If `running` is `false`, run `unchained laya start --daemon`.
4. Run deep diagnostics:
   - Run `unchained laya doctor --format json` and `unchained doctor --format json`.
   - **Clean degradation:** If Python `3.10–3.13`, `laya[serve]`, or GPU is unavailable, report the exact `unchained laya doctor --format json` diagnostics and remediation, and stop cleanly without blocking Loop 1, `tamper-check`, `check-invariants`, or `unchained unlock`.

## 2. Historical Corpus Validation & Balanced Dataset Synthesis
1. Validate the living specification corpus first:
   - Run `unchained lint specs-workspace/specs --corpus`.
2. Inspect historical workspace artifacts:
   - `specs-workspace/specs/*.feature`
   - `specs-workspace/changes/archive/*/features/*.feature`
   - `specs-workspace/changes/archive/*/proposal.md`
   - `.unchained/project-guidelines.md` (if present)
3. Check for an existing review dataset (`evals/datasets/laya-calibration-review.jsonl` or a user-supplied `--review-dataset <path>`):
   - If absent or lacking contrastive negative examples (`tier-2` vs `tier-3`, `PASS` vs `WARN`, `PASS` vs `FAIL`), synthesize a balanced JSONL dataset at a local workspace path (for example `.unchained/laya-calibration/review-dataset.jsonl`) with one JSON object per line:
     `{"id": "...", "use_case": "risk_triage|soft_guidelines|loop2_evals", "labels": [...], "instruction": "...", "text": "...", "expected_label": "...", "change_id": "..."}`
   - Ensure both positive and contrastive negative samples across `risk_triage`, `soft_guidelines`, and `loop2_evals` so every split (`train`, `calibration`, `holdout`) meets `MIN_TYPE_N >= 10`.
   - Never include unredacted secrets or exceed UTF-8 byte caps (`16 KiB` for triage/evals, `64 KiB` for guidelines).

## 3. Dry-Run Validation, Calibration / Fine-Tuning & Head Promotion
1. Validate dataset splits before touching the sidecar:
   - Run `unchained laya calibrate --review-dataset <path> --dry-run --format json`.
   - If exit code is `2` (insufficient samples `<10` per split or schema error), inspect the error, enrich the balanced dataset (or report insufficient historical ground truth cleanly), and re-verify `--dry-run`.
2. Execute calibration or fine-tuning:
   - Default (CPU/lightweight): `unchained laya calibrate --review-dataset <path> --mode calibrate --format json`
   - Fine-tuning (when explicitly requested and sufficient history/hardware exist): `unchained laya calibrate --review-dataset <path> --mode finetune --format json`
   - Use `unchained laya heads list --format json` to inspect existing local heads.
3. Promote `ACCEPT` reports:
   - Only when `decision.decision === "ACCEPT"`, promote the resulting head:
     `unchained laya heads promote --from-report <report.json>`
   - Verify integrity:
     `unchained laya heads verify`
   - Restart the sidecar daemon so the promoted head is loaded:
     `unchained laya stop` then `unchained laya start --daemon`
   - For `ITERATE` or `REJECT`, keep existing packaged defaults or active heads intact and report the quantitative reasons.

## Closing Recommended Handoff (LLM in `text` Block)
- Do **not** invoke automated CLI handoff generation (reserved exclusively for `spec-propose` and `spec-apply`).
- Present a single copyable `text` block (`` ```text ``) starting on line 1 with the recommended next command (for example `/spec-propose <next-change>` or `unchained laya status --format json`), followed by `Progress`, `Key Artifacts/Decisions`, and `Next Goal`.

## Guardrails
- **Never block Loop 1 or anti-tamper:** Probabilistic Laya outputs or calibration failures (`ITERATE`/`REJECT`/missing Python or GPU) must never block native build/verification commands, `tamper-check`, `check-invariants`, `guard-hook`, or `unchained unlock`.
- **Clean degradation:** Always degrade cleanly to `use_calibrated_defaults: true` or deterministic rules when the sidecar is unavailable.
- **Valid CLI surface only:** Only invoke documented `unchained` subcommands (`laya status|setup|start|stop|doctor|heads|calibrate`, `lint`, `doctor`).
- **User language policy:** Always respond in the user's language (inferred from the prose of the user's latest message, ignoring pasted code, CLI commands, and logs; if there is no prose, fall back to `project.user_language`, the active conversation language, or English in a new unconfigured session). Author `specs-workspace/` artifacts (`specs/*.feature`, `roadmap.md`, `changes/<id>/*`) in `project.user_language` (fallback to `bdd.domain_language` or latest message language), while keeping machine-contract markers, YAML keys, and Gherkin keywords in exact English.
