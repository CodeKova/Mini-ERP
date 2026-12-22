---
name: auto-prompt-engineering
description: Transforms goals, tasks, or drafts into self-contained, high-signal prompts for another isolated session, subagent, or AI model. Use when delegating tasks to subagents, drafting clean-session handoffs, or refactoring system instructions.
disable-model-invocation: false
---

# Automatic Prompt Engineering (`auto-prompt-engineering`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to `project.user_language` in `.unchained/project-profile.yaml` (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (Progress, Key Artifacts/Decisions, Next Goal) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author `specs-workspace/` artifacts in `project.user_language` while preserving machine-contract markers, YAML keys, CLI commands, and Gherkin keywords in exact English.

## Purpose
Design, structure, and audit self-contained prompts destined for **another isolated session** or **another agent** that shares no memory of the current conversation.

## 1. Evidence-Based Principles
Apply these rules whenever drafting a handoff, delegation brief, or system instruction:

1. **Closed-Door Rule (Zero Implicit Context):** Assume the target session starts from zero. State all relevant files, prior decisions, constraints, exact paths, schemas, and acceptance criteria explicitly.
2. **Primacy and Recency (Avoid *Lost in the Middle*):** Models attend most strongly to the start and end of context. Place `<role>` and `<objective>` at the top, `<context>` and `<instructions>` in the middle, and critical `<constraints>` plus `<output_format>` (*Definition of Done*) at the end.
3. **Positive Framing over Negation:** Vague prohibitions activate the forbidden concept. Express rules positively (*"base every claim strictly on the files provided"*, *"lead directly with the result"*).
4. **Explain the "Why" (Motivation):** Attach a concise reason to critical rules so the target model generalizes accurately on edge cases (*"output is parsed as JSON, so emit only the raw JSON object"*).
5. **Model-Type Adaptation:**
   - **Reasoning models** (e.g., *Thinking Mode*, *Extended Thinking*, `o`-series, `neon`): Omit explicit Chain-of-Thought instructions (*"think step by step"*). Focus on clear objectives, boundaries, and verifiable acceptance criteria.
   - **Standard / fast models** (e.g., `helium`): When assigning diagnostics, debugging, or remediation, add 3 numbered observable verification steps inside `<instructions>` so the model grounds each step in real tool output.
6. **Semantic XML Delimitation:** Use semantic XML tags (`<role>`, `<objective>`, `<context>`, `<scope>`, `<instructions>`, `<examples>`, `<constraints>`, `<output_format>`) to separate instructions from data and prevent role confusion. Omit empty or unnecessary tags to maximize signal density.

## 2. Four-Step Workflow

### Step 1: Intent and Target Classification
Confirm mentally (ask the user **only** if a critical blocking input is missing):
- **Target:** Human opening a clean session, or automated subagent with tool access?
- **Complexity:** Simple execution, planning, implementation, diagnostic, or *ReAct* tool loop?
- **Output Contract:** Exact format required so the output is immediately actionable.

### Step 2: Select Prompt Architecture
Include **only** the blocks that carry real signal:

| Block | When to include | Purpose |
| :--- | :--- | :--- |
| `<role>` | Open-ended, design, or review tasks. | Sets perspective, rigor, and focus (1–2 lines). Omit for pure extraction. |
| `<objective>` | **Always.** | Concrete action verb + verifiable deliverable. |
| `<context>` | **Whenever prior state exists.** | Current state, exact file paths, inputs, and motivation. |
| `<scope>` | **Mandatory for subagent delegations.** | Exclusive allowed files/actions and explicit out-of-scope boundaries. |
| `<instructions>` | Multi-step or tool-driven tasks. | Ordered, verifiable execution steps (3 observable steps for fast models). |
| `<examples>` | Strict formats, classification, or edge cases. | 2–4 concise *few-shot* examples covering normal and edge cases. |
| `<constraints>` | **Always.** | Positive hard rules with brief rationale and explicit uncertainty handling. |
| `<output_format>` | **Always.** | Exact schema/template and verifiable *Definition of Done* checklist. |

### Step 3: Base XML Template
Adapt this compact skeleton by keeping only needed sections:

```xml
<role>
You are [specialist role] focused on [primary quality criterion].
</role>

<objective>
[Action verb] + [concrete deliverable] for [purpose/recipient].
</objective>

<context>
- State: [concise self-contained summary]
- Inputs: [exact file paths, specs, commands, or IDs]
- Why: [how the output will be used]
</context>

<scope>
- Allowed to edit: [exclusive file list or "read-only except report path"]
- Out of scope (leave intact): [other lanes, locked paths, SOURCE_OF_TRUTH.md]
</scope>

<instructions>
1. [Concrete verifiable step 1]
2. [Concrete verifiable step 2]
3. [Observable verification command before reporting]
</instructions>

<constraints>
- [Positive rule + brief "why"]
- When facing missing data or ambiguity, [report/escalate action] instead of guessing.
</constraints>

<output_format>
Return [exact format/template].
Success criteria:
- [ ] [Verifiable criterion 1]
- [ ] [Verifiable criterion 2]
</output_format>
```

### Step 4: Advisory *Self-Refine* Audit
Before delivering or dispatching the prompt, review it against these 5 checks and refine any weak item:
1. **Isolation Test:** Can an agent with zero memory of this chat execute it without guessing?
2. **Position Test:** Are critical rules at the start or end rather than buried in the middle?
3. **Concision Test:** Does every sentence carry signal? Cut redundant filler.
4. **Positivity Test:** Are vague prohibitions rewritten as positive instructions with rationale?
5. **Verifiability Test:** Can the target tell objectively when the work is done and passing?

> **Non-blocking Loop 1 Guardrail:** *Self-Refine* is strictly **advisory and non-blocking**. It is probabilistic judgment and **never** blocks, replaces, or gates deterministic Loop 1 checks (`pnpm test`, `tamper-check`, `check-invariants`, `guard-hook`, or `unchained unlock`).

## 3. Delivery Rules
- **For another human session:** Place the prompt inside a clean copyable code block (```` ```text ````), followed by a brief note (max 3 lines) flagging any `[placeholder]` values the user must fill in before sending.
- **For an automated subagent / swarm worker:** Emit the structured prompt directly without conversational filler around it, keeping routine board updates terse and pointing to contract files (`§N`) rather than duplicating static rules.
- **Hard invariant precedence:** `.unchained/invariants.yaml`, `.unchained/.apply-lock.json`, and active workflow skill guardrails always prevail over prompt-style suggestions.
