# rgenerals implementation guidance

- Start by reading `docs/STATUS.md` and `docs/NEXT.md`; then read only the relevant sections of `docs/PLAN.md`, `docs/DECISIONS.md`, `docs/SOURCE_INDEX.md` and the owning feature doc, with bounded `rg`/line-range reads. Preserve user edits.
- Follow the original Zero Hour source closely before redesigning it: same rules, formulas, timings, update order, player-noticeable quirks and AI decisions, so the game plays the same to a human player (D32). Bit-for-bit agreement with the original executable (exact random draw counts, x87 rounding, original CRCs, replay/save formats) is not a goal; do not spend effort proving it.
- Follow the active milestone sequence in `docs/PLAN.md` (D22) and integrate changes into the active command path. Preserve original behavior and explicit unsupported boundaries.
- Generate repetitive tables (INI fields, module registries, enums) mechanically from the original source with a throwaway generator under `target/`; commit only the Rust output (D23). Stock-data gameplay tests (`play` in `rgenerals-scenario`'s installed tests: an inline world with tick-anchored expectations, D35) are the normal evidence for gameplay; never add new game client modes or launch flags.
- Each fact has one owner (`docs/WORKFLOW.md#documentation-ownership` says which doc a commit updates). Never record finished work, task journals, dated runs or review state in docs.
- Work in large batches (`docs/WORKFLOW.md#work-cadence`): implement a whole feature or group of related fixes, then build, test and commit once; do not build or test after every small edit.
- Verify only headlessly with exact-name tests, never whole suites, crates or the `installed` binary, then format and lint changed crates (`docs/WORKFLOW.md#verification`). New checks are Rust tests, never scripts or scenario files.
- Commit messages are the change log. Each has a subject line plus a body: one or two short wrapped paragraphs saying what now plays differently for the player, naming the ported original source (classes, messages, INI fields) and the boundaries still not ported. Never commit with a subject line only.
- Commit directly to master; never create branches.
- AI agents never launch graphical demos, GPU/window checks, screenshots or visual interaction. Give the user the game client command instead. The one exception is the windowless GPU frame-cost benchmark in `docs/GAME.md#frame-cost`.
- Keep all game installations and reference sources read-only (opt in to them with `rg --no-ignore <pattern> assets/<tree>/<path>`). Generated reports go to `artifacts/`, build/test outputs to `target/`; never bundle proprietary content into fixtures or release archives.
- Keep simulation independent of graphics, audio, clocks, diagnostics and I/O; every headless and graphical client shares the same authoritative core.
- Label evidence as synthetic, source-derived (ported by reading the original source) or local integration. Never describe it as full runtime compatibility.
- The toolchain is pinned in `rust-toolchain.toml`. Do not modify the live system; document any manual setup commands needed.
- Keep all repository Markdown and license/notice files under `docs/`, except this file. Use repository-relative paths in commands/tools and document-relative Markdown links.
