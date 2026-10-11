---
name: adversarial-review
description: >
  Adversarial architecture review of the rsage Zero Hour C++ to Rust port.
  Checks whether a change or the current design extends frozen combat probes
  instead of an object and module model, and whether hot paths add allocations,
  checksum lock-in, or a second source of truth. Use when the user asks for an
  adversarial review, port review, architecture review, or /adversarial-review.
  This is not the diff or pull-request /review skill.
---

# Adversarial port review

Review the port. Do not edit game code. Do not launch a window, GPU, screenshot, or desktop check. Write `docs/ADVERSARIAL_REVIEW.md` only when the user asks to save the review.

The built-in `/review` skill owns branch, local, and pull-request diffs. This skill owns the question: will this design still be a literal Zero Hour port after the next slice?

## Read first

1. Run `python3 tools/context.py`. Use `--section` and `--symbol` for follow-ups. Do not dump generated vectors or trees under `assets/`. That tree is gitignored; search it with `rg --no-ignore` only for a named symbol.
2. Read `docs/ARCHITECTURE.md` and the decision entries the change depends on. Read a feature doc only for the subsystem under review. `docs/PARITY.md` owns coverage. `docs/SOURCE_INDEX.md` owns symbol mappings. Do not restate those docs in the review.
3. Treat `docs/ADVERSARIAL_REVIEW.md` as the previous review. Re-open every cited file before repeating a finding. Drop a finding the code no longer supports.

## What to inspect

Stay on architecture, key modules, and hot paths. Spawn at most three explore subagents in parallel, then verify their highest-severity claims yourself:

- Simulation and scenario: `crates/rsage-sim`, `crates/rsage-scenario`. Object identity, module ownership, update order, scope flags.
- Hot path and soundness: tick, checksum, asset read, pose sample. Allocations, copies, hashing, `unsafe`.
- Strategy and agent context: whether the change adds a scope, adapter, or a repeated exclusion list.

## Judge these questions

- Does the change add a scope string or an `Option` on `World`, or does it hang off one object table and a module list? Probe checksums are fixture oracles. A new behavior that must preserve every old scope CRC is extending the probe.
- Is a scheduler handle also an actor index? Does the heap return a constant sleep while another clock (`sleep_till` or similar) exists? Keep the packed-priority heap. Do not replace it with an ECS or a generational arena.
- Does a new INI or definition walk duplicate `definitions.rs` or `rifle.rs`? Templates should be one store. Unknown modules fail by name.
- Does the viewer invent a condition, placement, or event binding the simulation does not own? Presentation reads object state. It does not feed it.
- Does a hot path allocate, hash, or reopen a BIG whose offset mount already stored? Hash and JSON belong to inspect, trace, and startup, not to each tick or pose sample.
- Does a new checksum or pose hash freeze IEEE `f32` or a private schema that `docs/DECISIONS.md` D4 still calls short of a stock-executable oracle? Say so. Do not prescribe fast-math, SIMD, or `unsafe` for speed.
- Does the doc edit copy an exclusion already owned by `PARITY`, `DECISIONS`, or `SOURCE_INDEX`?
- A hybrid link to the original `GameLogic` is out of scope. The engine is tied to Win32, x87, and a pointer heap. C++ reference programs stay oracles.

A literal port of original widths, order, and quirks is not a finding. Neither is single-threaded simulation, a headless core, or the absence of `unsafe`.

## Output

Five to eight issues, highest severity first. For each issue use one tight block:

`Severity | Area | Why it matters | Evidence | Direction`

Severity is `High`, `Medium`, or `Low`. Evidence is a repo path plus a symbol or line range you opened. Direction is one sentence.

Then one short paragraph for the biggest structural risk, and one short paragraph for the highest-leverage change.

Do not rewrite code in the review. Do not list issues you could not tie to a file you opened.
