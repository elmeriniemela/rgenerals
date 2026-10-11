# Next task: controlled positions and original Ranger attack-range queries

## Outcome

Add a new explicitly scoped two-Ranger headless probe with fixed authoritative
positions and literal original range predicates. Make in-range/out-of-range cases
reproducible from the CLI and prepare the same positions for the viewer. Preserve
the four existing positionless probes and every existing checksum. This is a
bounded geometry/range increment, not movement, full targeting or complete combat.

The current combat-model checkpoint is implemented and passes focused headless
checks. Its user visual verification is pending. User launch:
`python3 tools/demo.py combat --paused`. See [VIEWER](VIEWER.md) for controls and
expected outcome; agents must not execute that launch.

## First reads

- `crates/rsage-sim/src/lib.rs`: scenario validation, World, attack bindings,
  checksum and existing scope boundaries. `attack.rs`: geometry/query stubs.
- `docs/SOURCE_INDEX.md`: controlled geometry/range entry points. Retrieve
  original `Weapon.cpp` / `WeaponSet.cpp` predicates and partition/target geometry
  dependencies by symbol, plus the Ranger non-turret callers in `AIStates.cpp`.
- `docs/ATTACK.md`, relevant D5–D8 in `docs/DECISIONS.md`: existing selected-branch
  bindings and excluded target legality. Trace behavior before designing providers.
- `crates/rsage-scenario/src/lib.rs`: shared preparation.
- `crates/rsage-viewer/src/{presentation,terrain,main}.rs`: headless presentation
  preparation and display-only anchors. `tools/check_viewer.py`: every-tick checks.

## Required behavior

1. Identify the smallest original Ranger range query and its exact position,
   geometry, width/arithmetic and boundary semantics. Port supported branches
   literally; document unimplemented legality/LOS and dependencies explicitly.
2. Add fixed scenario positions through a new scope/explicit version boundary,
   keeping graphics, assets, clocks and diagnostics outside simulation. Reject
   unsupported position/geometry inputs rather than silently using preview data.
3. Exercise just-inside, exact-boundary and just-outside range cases with controlled
   target geometry. Add a source-derived oracle for the actual routines ported.
   No movement/pathfinding, normal command/outer-AI or full-unit parity is implied.
4. Headless viewer preparation for the new probe reads authoritative positions.
   Existing probes retain labeled display-only placement. Document user launch
   commands and a visible range/position distinction after headless checks pass.

If the original predicates need a broader provider than this bounded task can
honestly implement, narrow the probe to those queries first and record the exact
blocked integration dependency; do not invent gameplay semantics.

## Acceptance

- Meaningful synthetic/source-derived geometry/range cases and unsupported-input
  rejection. Label source-derived agreement separately from stock-executable evidence.
- New CLI/headless-viewer per-tick agreement; existing four traces unchanged.
- `python3 tools/verify.py --full --profile artifacts/stock.json` passes with no
  window, GPU device, screenshots or desktop inspection. Extend focused/integration
  checks only for the implemented scope. Keep shaders validated headlessly.
- Give the user ready commands for visual verification; record it as pending until
  they report results. Update canonical feature scope, parity row, source index and
  this brief at completion. Do not duplicate investigation logs across documents.

## Follow-up

Original Ranger materials/textures and idle/fire/death animation remain the next
presentation track alongside target legality/LOS, command/outer-AI and movement.
Avoid unrelated formats or preview polish; keep full-unit acceptance open.
