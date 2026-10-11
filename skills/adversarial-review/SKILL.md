---
name: adversarial-review
description: >
  Adversarial architecture review of the system design and codebase evolution.
  Identifies structural risks, architectural drift, boundary violations, second
  sources of truth, unnecessary complexity, or performance hazards in hot paths.
  Use when the user asks for an adversarial review, architecture review, or
  /adversarial-review. This is not the diff or pull-request /review skill.
---

# Adversarial architecture review

Review the architecture and design integrity. Do not edit code. Do not launch graphical or interactive checks. Store the results into `docs/ADVERSARIAL_REVIEW.md`.

The standard `/review` skill handles local diffs, patch reviews, and pull requests. This skill acts as an adversarial architect: it evaluates whether the current design or proposed changes are structurally sound, cohesive, maintainable, and aligned with core architectural principles.

## Preparation

1. Review relevant high-level architecture documentation, design decisions, and subsystem specifications before inspecting changes.
2. Focus on structural design, contracts, and module boundaries rather than transient files or generated fixtures.
3. If a previous review exists in `docs/ADVERSARIAL_REVIEW.md`, verify cited findings against the current codebase before repeating them.

## What to inspect

Focus on structural cohesion, system boundaries, and critical execution paths:

- **Subsystem boundaries and ownership**: Separation of concerns, explicit ownership hierarchies, and strict isolation between core logic and presentation or external I/O.
- **State management and single source of truth**: Authoritative state models, avoiding duplicate registries, shadow states, or parallel representations.
- **Execution and invariant soundness**: Adherence to established scheduling models, update order invariants, and deterministic behavior.
- **Critical and hot paths**: Avoiding hidden runtime overhead, redundant allocations, unnecessary transformations, or unjustified complexity in performance-sensitive paths.
- **Architectural drift**: Identifying ad-hoc workarounds, leaky abstractions, or shortcuts that compromise long-term extensibility.

## Judge these questions

- **Architectural integrity vs. ad-hoc extensions**: Does the change introduce special-cased branches, auxiliary bypasses, or secondary state rather than integrating cleanly into the primary domain model?
- **Separation of concerns**: Do peripheral or presentation layers strictly observe domain state, or do they leak into or influence core logic?
- **Single source of truth**: Is there a single authoritative source for configurations and entities, or are data models duplicated across subsystems?
- **Execution invariants and determinism**: Does the design preserve required update order, reference invariants, and deterministic execution without competing control flows?
- **Hot-path efficiency**: Are hot paths free of unnecessary allocations, repeated lookups, redundant serializations, or heavy runtime overhead that belongs in initialization or diagnostics?
- **Simplicity vs. over-engineering**: Does the design introduce premature abstractions, unnecessary layers of indirection, or speculative generality where a straightforward, direct solution suffices?

Intentionally chosen baseline constraints (such as deliberate single-threaded execution, reference-accurate quirks and arithmetic, or avoidance of unsafe constructs) represent architectural decisions, not defects.

## Output

Report the highest-severity issues (typically five to eight items), ordered from highest to lowest severity. Format each issue using:

`Severity | Area | Why it matters | Evidence | Direction`

- **Severity**: `High`, `Medium`, or `Low`.
- **Area**: The affected subsystem or architectural boundary.
- **Why it matters**: The structural or operational risk introduced.
- **Evidence**: Specific file path, symbol, or interface inspected.
- **Direction**: A concise, actionable recommendation (one sentence).

Conclude with:
1. One short paragraph summarizing the **biggest structural risk**.
2. One short paragraph identifying the **highest-leverage improvement**.

Store the results into `docs/ADVERSARIAL_REVIEW.md`. Do not rewrite code in the review. Anchor every finding directly to concrete evidence in the codebase.
