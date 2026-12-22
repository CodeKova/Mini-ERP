# Ponytail Oracle Review Rubric (`ponytail-oracle-rubric`)

> **On-demand loading only:** Load this rubric exclusively during `spec-verify` for **Class 3A / 3B** (`legitimate_candidate`) triage and closing verification. **Never** load or apply this rubric inside `spec-apply`.
>
> **Zero Laya authority:** Probabilistic Laya verdicts (`verify-guidelines`, `triage`, or any sidecar score) have **zero** deterministic authority here. Laya can never approve `unchained lock --reconcile`, replace this review, trigger `unchained tamper-revert`, or authorize `unchained unlock`.

## 1. Strict Priority Order

Evaluate every candidate oracle or test modification in this strict descending priority: **`Correct > Safe > Load > Tested > Fast > Lean`**.

1. **Correct** — Observable behavior matches `proposal.md`, `delta.yaml`, `.feature` scenarios, and business invariants.
2. **Safe** — Preserves fail-closed guarantees, path containment, lock integrity, and anti-tamper boundaries (no weakened assertions, `.skip`/`.only`, or unapproved mocks).
3. **Load** — Holds under boundary conditions, concurrency, retries, and realistic failure modes.
4. **Tested** — Exercised by deterministic assertions that would fail if the production behavior broke.
5. **Fast** — Avoids unnecessary I/O, redundant work, or slow setup in deterministic tests.
6. **Lean** — Minimal diff strictly traced to the change scope with zero dead code or speculative abstractions.

## 2. Connected Code Reading (Mandatory)

Never judge a diff hunk in isolation. Before emitting any finding or verdict, read the connected context:

- **Callers & callees:** Every function calling or invoked by the changed code or test helper.
- **Tests:** Existing assertions, fixtures, and step definitions sharing the same surface.
- **Spec artifacts:** `proposal.md` (`Non-goals`, `Falsified by`, `Risk Tier`), `delta.yaml`, and the relevant `.feature` scenarios.
- **Lock & audit context:** `.unchained/.apply-lock.json` (`base_commit`, `risk_tier`, `reconcile_count`) and `verify-audit.json`.

## 3. Evidence Rule: "No case, no finding"

- Do **not** raise speculative, stylistic, or hypothetical findings.
- Every finding must cite a concrete file, line or symbol, and reproducible failure mode or contract gap.
- If you cannot articulate a concrete failure case, drop the finding.

## 4. Finding Format (4 Required Fields)

For every finding, emit all 4 fields:

- **What this is:** Exact file, symbol, or hunk under review.
- **Problem:** Concrete failure case or oracle/contract violation with evidence.
- **Fix mínimo:** Smallest deterministic change that resolves the problem without weakening checks.
- **If we skip it:** Real consequence (false pass, missed regression, tamper escape, or unverified path).

## 5. Severity Levels

- **Must fix:** Blocks `Verdict: Ship.` — correctness bug, weakened assertion, safety/anti-tamper gap, or missing coverage of a `Must-Be-True` requirement.
- **Should fix:** Real maintainability, clarity, or edge-case risk that does not break correctness or safety; record explicitly without silently waiving a `Must fix`.
- **Nice to have:** Optional cleanup or polish outside the blocking surface.

## 6. Binary Closing Verdict

Close every review with **exactly one** binary verdict line followed by the mandatory `Not checked:` line:

- **`Verdict: Ship.`** — Use only when there are **zero** `Must fix` findings (`must_fix_count: 0`). Required for `unchained lock --reconcile` whenever `--reason` is not pure `rebase_drift`.
- **`Verdict: fix N first.`** — Use when `N >= 1` `Must fix` findings remain (`must_fix_count: N`). **Do not** run `unchained lock --reconcile`; route back to remediation.

Mandatory closing line (always present, never blank):

```text
Not checked: <explicit list of paths, scenarios, or runtime behaviors not inspected in this review>
```
