# rsage implementation guidance

- Start with compact `STATUS.md` and `docs/NEXT.md`. Follow `PLAN.md`, reading only relevant sections for the current bounded task. Preserve user edits.
- Port original Zero Hour behavior literally before redesigning it. Keep quirks, widths, arithmetic, update order, and random draw counts; do not adopt Reforged gameplay changes.
- Retrieve relevant symbols/line ranges using `docs/SOURCE_INDEX.md`; consult only relevant decisions in `docs/DECISIONS.md`. Feature docs own detailed scope/evidence; avoid duplicating them in PLAN/STATUS/README. Update the source index, parity row and next-task brief at meaningful boundaries.
- Keep all game installations and reference sources read-only. Store generated reports in `artifacts/` and build/test outputs in `target/`; never bundle proprietary content into fixtures or release archives.
- Keep simulation independent of graphics, audio, clocks, diagnostics, and I/O. Each future headless and graphical client must share the same authoritative core.
- Label evidence as synthetic, source-derived, or stock-executable verified. Never describe source-vector agreement as full runtime compatibility.
- Use `python3 tools/verify.py --component <name>` during development and `--full --profile artifacts/stock.json` at integration boundaries. Full logs/timings go to artifacts; print bounded failures. Existing `bash tools/check.sh`, reference generators and installation checks remain supported. Demo entry point: `python3 tools/demo.py`; workflow details: `docs/WORKFLOW.md`.
- AI agents must verify only with automated headless tests and command-line scenarios/simulations. Never launch graphical demos, GPU/window checks, screenshots, desktop inspection or visual interaction as part of agent verification. When implementation and headless checks are ready, give the user commands for manual visual verification; record visual verification as pending until the user reports it.
- Compare CLI/viewer shared data and presentation preparation headlessly. Run full acceptance once changes settle; repeat checks only for affected changes/failures. Keep simulation/core boundaries and source-derived checks intact.
- The toolchain is pinned in `rust-toolchain.toml`. If the existing `stable` toolchain is exactly Rust 1.99.0, `RUSTUP_TOOLCHAIN=stable` can run checks without installing an identical named toolchain. Do not modify the live system; document any manual setup commands needed.

