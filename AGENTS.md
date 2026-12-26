# rgenerals implementation guidance

- Start by reading `docs/STATUS.md`, `docs/NEXT.md` and `docs/WORKFLOW.md` (verification,
  work cadence, which doc a commit updates); then read only the relevant sections of
  `docs/PLAN.md`, `docs/DECISIONS.md`, `docs/SOURCE_INDEX.md` and the owning feature
  doc, with bounded `rg`/line-range reads. Preserve user edits.
- Follow the original Zero Hour source closely: same rules, formulas, timings, update
  order, player-noticeable quirks and AI decisions, so the game plays the same to a
  human player. Bit-for-bit agreement with the original executable (exact random draw
  counts, x87 rounding, original CRCs, replay/save formats) is not a goal; do not
  spend effort proving it (D32).
- Commit messages are the change log. Each has a subject line plus a body: one or two
  short wrapped paragraphs saying what now plays differently for the player, naming
  the ported original source (classes, messages, INI fields) and the boundaries still
  not ported. Commit directly to master; never create branches.
- AI agents never launch graphical demos, GPU/window checks, screenshots or visual
  interaction; give the user the game client command instead. The one exception is the
  windowless GPU frame-cost benchmark in `docs/GAME.md#frame-cost`.
- Keep all game installations and reference sources read-only (opt in to them with
  `rg --no-ignore <pattern> assets/<tree>/<path>`). Generated reports go to
  `artifacts/`, build/test outputs to `target/`; never bundle proprietary content into
  fixtures or release archives.
- Label evidence as synthetic, source-derived or local integration; never describe it
  as full runtime compatibility.
- Keep repository Markdown and license/notice files under `docs/`, except this file. Use
  repository-relative paths in commands and document-relative Markdown links.
