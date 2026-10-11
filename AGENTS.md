# rsage implementation guidance

- Follow `PLAN.md`; read `STATUS.md` before selecting the next bounded task. Preserve user edits.
- Port original Zero Hour behavior literally before redesigning it. Keep quirks, widths, arithmetic, update order, and random draw counts; do not adopt Reforged gameplay changes.
- Use `docs/SOURCE_INDEX.md` for targeted source reads and `docs/DECISIONS.md` for settled choices. Update these and the parity checklist at meaningful task boundaries.
- Keep all game installations and reference sources read-only. Store generated reports in `artifacts/` and build/test outputs in `target/`; never bundle proprietary content into fixtures or release archives.
- Keep simulation independent of graphics, audio, clocks, diagnostics, and I/O. Each future headless and graphical client must share the same authoritative core.
- Label evidence as synthetic, source-derived, or stock-executable verified. Never describe source-vector agreement as full runtime compatibility.
- Fast check: `bash tools/check.sh`. Original-routine verification: `python3 tools/reference/generate.py --check`. Broader integration: `python3 tools/check_installation.py --profile artifacts/stock.json` after a release build.
- The toolchain is pinned in `rust-toolchain.toml`. If the existing `stable` toolchain is exactly Rust 1.99.0, `RUSTUP_TOOLCHAIN=stable` can run checks without installing an identical named toolchain. Do not modify the live system; document any manual setup commands needed.

