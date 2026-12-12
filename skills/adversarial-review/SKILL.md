---
name: adversarial-review
description: >
  Adversarial review of the repository's tools, documentation and agent
  workflow. Questions whether each file, script, check and rule is needed,
  finds unnecessary or legacy material to delete, and proposes process changes
  that let agents verify work cheaply and make faster progress on the port.
  Use when the user asks for an adversarial review, workflow review, or
  /adversarial-review. This is not the diff or pull-request /review skill.
---

# Adversarial workflow review

Act as a skeptic of everything that is not the port itself. Nothing is required
just because it exists, is referenced by instructions, or is enforced by a check.
Every tool, document, rule, test, generated file and workflow step must justify
its maintenance and context cost by making agents faster or verification more
reliable. Default to deletion; the burden of proof is on keeping.

Do not edit code, docs or tools during the review, except for writing the result. Do not launch graphical, GPU
or interactive checks. Do not run expensive full verification just for the
review; prefer timings and results that already exist.

## Preparation

1. Read the repository's agent instructions and workflow documentation the way a
   new agent would, noting each step that costs time or context.
2. If a previous review exists in `artifacts/`, re-check each finding against the current tree.
   Drop resolved ones; repeat only what is still true, with fresh evidence.
3. Inventory instead of reading everything: list every document, tool, script,
   test suite, generated artifact and instruction file with its size.
4. Measure cheaply: recent commit history (what share of changes goes to docs and
   tooling versus port functionality; which files every task is forced to touch),
   test and scenario run times (`cargo test` reports per-binary times; time one
   scenario run),
   and reference searches showing what each file is actually used by.

## Question every file

For each document, tool, script, test or generated artifact, ask:

- What would break or be lost if it were deleted today? If the answer is
  "nothing" or "only references to it", it should go.
- Is it the single owner of its content, or does it overlap with another file,
  the code itself, version-control history or generated output?
- Was it written for a past state of the project (a migration, a removed
  feature, a superseded runner, a historical measurement)?
- Does an agent read or run it on most tasks? If so, is it as short and direct
  as possible? If not, why is it maintained?
- Could it be generated, merged into a neighbour, or replaced by a simpler
  command or an existing tool?
- Is it tested or enforced for its own sake rather than for port correctness?

## What to inspect

- **Dead and legacy material**: unreferenced or superseded scripts, flags, demos,
  fixtures, modules, tests and docs; prose narrating history instead of current
  behavior.
- **Duplication**: overlapping documents, rules repeated across instruction files,
  parallel wrappers running the same checks, hand-written tables that could be
  generated from source.
- **Documentation tax**: docs every task must update, structure or budget checks
  that force churn, documents too long to read selectively, evidence journals
  that belong in generated reports.
- **Verification cost and signal**: slow or repeated steps, check selections that
  miss affected code or include unrelated suites, tests pinning opaque values
  instead of behavior, failures that do not point at the first difference.
- **Agent friction**: reads needed before a first useful edit; instructions that
  are vague, contradictory, unenforced, or cost more than they protect; context
  tooling that does not actually shorten lookups.
- **Progress orientation**: whether the process keeps agents on usable port
  functionality or invites diagnostics, presentation work and doc polish.

## Judge these questions

- What can be deleted today with no loss of correctness evidence or capability?
- Which check gives the most confidence per second, and is it the default?
- Which instruction would a new agent misread, skip, or follow at needless cost?
- Does each proposed addition remove more than it adds? Prefer deleting a rule,
  document or script over adding one; never propose new frameworks.

Fidelity to the original game, exact-arithmetic reference checks, headless-only
agent verification, read-only reference content and explicitly settled decisions
are constraints, not defects. Recommend making them cheaper, never weaker.

## Output

1. A findings table, highest impact first (typically six to ten rows):
   `Impact | Kind | Target | Cost today | Evidence | Action`
   - **Impact**: `High`, `Medium` or `Low` by agent time/tokens saved or risk removed.
   - **Kind**: `Delete`, `Merge`, `Simplify`, `Speed up` or `Process`.
   - **Evidence**: paths, reference counts, report timings or commit hashes.
   - **Action**: one concrete sentence a later agent can execute.
2. **Delete list**: exact paths or sections safe to remove, each with the
   reference check that proves it unused and what must change alongside it.
3. One short paragraph on the **biggest cost sink** in the current workflow.
4. One short paragraph on the **highest-leverage change** for faster verified progress.

Anchor every finding in evidence gathered this run; label estimates as estimates.
Overwrite `artifacts/adversarial-review.md` (git-ignored) with the result. Do not link the review
from task briefs.
