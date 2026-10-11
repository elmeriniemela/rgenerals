# rsage

A Rust reimplementation targeting stock Zero Hour 1.04, Linux first. The current
release includes the **compatibility toolkit and milestone 2 weapon/body,
attack-state and scheduled combat probes**, plus a live Linux scenario viewer. It reads game data and runs deterministic combat scenarios;
Stock terrain and textured, animated Ranger combat previews are available; full matches are not implemented. See [PLAN.md](PLAN.md), [STATUS.md](STATUS.md), and the
[parity checklist](PARITY.md).

## Build and try it

For a local release archive, extract it and run `./rsage compat verify` from the
extracted directory. Replace `./target/release/rsage` below with `./rsage`.

Arch prerequisites are in [ARCH.md](ARCH.md). The project pins Rust 1.99.0. To add
the named toolchain manually if it is not already installed:

```bash
rustup toolchain install 1.99.0 --profile minimal --component rustfmt --component clippy
cargo build --release --locked
./target/release/rsage compat verify
```

If your already installed `stable` toolchain reports exactly Rust 1.99.0, you can
instead build with `RUSTUP_TOOLCHAIN=stable cargo build --release --locked`.

Capture your installations into an explicit, hashed profile:

```bash
./target/release/rsage assets audit \
  --generals assets/Generals --zero-hour assets/ZeroHour \
  --output artifacts/stock.json \
  --provenance 'Clean installation supplied by the owner; executable version unverified'
```

The output file must be new and outside both installations. If you already have a
profile, omit `--output` to audit again without replacing it. Capture a new filename
when intentionally updating content. Captures include installation files, so game
logs or other captured files changing also require an intentional recapture.

Try a real virtual file lookup and inspect the original INI processing:

```bash
./target/release/rsage assets list --profile artifacts/stock.json data/ini/gamedata.ini
./target/release/rsage assets read --profile artifacts/stock.json Data/INI/GameData.ini
./target/release/rsage assets ini --profile artifacts/stock.json Data/INI/GameData.ini
./target/release/rsage --json compat verify
```

`assets read` writes original bytes to stdout; use `--output` for a new local file.
JSON reads encode bytes as hex. `assets list --json` includes both winning and
shadowed sources. Every profile mount checks sizes and SHA-256 hashes; unlisted
files are never mounted. The explicit Generals root replaces the embedded
`ZeroHour/ZH_Generals` copy during capture. Only Zero Hour loose files override
archives, matching the original working-directory lookup.

Audit reports can be saved with shell redirection for local bug reports. For
example, capture `rsage --version`, `rsage --json compat verify`, and
`rsage --json assets audit --generals ... --zero-hour ...` into a local report
directory outside the installations. Reports contain hashes and local paths but
do not embed game content. No reports are uploaded automatically.

Exit codes: `0` success, `1` audit findings or failed reference comparisons, `2`
invalid arguments or an operation error. Authenticity remains explicitly
unverified even when all captured hashes match.

## Try the combat probes

```bash
./target/release/rsage sim run --profile artifacts/stock.json \
  scenarios/ranger-weapon-body.json
./target/release/rsage --json sim bench --profile artifacts/stock.json \
  scenarios/ranger-weapon-body.json --repeats 100
```

The supplied stock-data probe fires 36 shots and reaches zero target health at tick
303. Add `--json --trace` to `sim run` for events and per-tick checksums. It isolates
weapon/body behavior; full unit modules and targeting AI are excluded explicitly.
See [weapon/body scope and evidence](COMBAT.md). The next layer is runnable as:

```bash
./target/release/rsage sim run --profile artifacts/stock.json \
  scenarios/ranger-attack-states.json
```

This fixture adds the original aim/fire state sequence, producing shots at 1, 5,
9, 31 and zero target health at tick 339. Geometry/range and scheduling are still
fixture assumptions in that scope. See [attack-state boundary](ATTACK.md).

The scheduler layer is also runnable:

```bash
./target/release/rsage sim run --profile artifacts/stock.json \
  scenarios/ranger-scheduled-duel.json
```

This controlled duel uses the original update heap and wake rules. Actor 2 survives
with health 5 at tick 340; `--json --trace` exposes per-tick heap/state snapshots.
Geometry, full AI sleep calculation and death callbacks remain open. See
[scheduler scope and verification](SCHEDULER.md).

Fixed-position inside/boundary/outside Ranger range probes are also available;
see [original range semantics and commands](GEOMETRY.md).

## Watch the same scenario

```bash
./target/release/rsage-viewer --profile artifacts/stock.json \
  scenarios/ranger-scheduled-duel.json --world-view --paused
```

The first graphical preview runs the same simulation and JSON scenario as the CLI.
Space pauses, Right advances one tick, R restarts, and -/+ changes playback speed.
Buttons provide the same controls. Add `--paused` to start with single stepping.
Add `--world-view` for stock terrain and Ranger instances; omit it for the earlier
diagram. Old-probe placement is labeled display-only; range probes use fixed authoritative
positions. Movement and gameplay terrain remain open.
Every scenario tick is compared headlessly. See [viewer controls and verification](VIEWER.md).

## Development and profiling

From the repository root:

```bash
python3 tools/verify.py
python3 tools/verify.py --component models
python3 tools/verify.py --full --profile artifacts/stock.json
python3 tools/demo.py combat --build --paused  # user visual verification
```

The verification runner saves full logs and per-check timings under `artifacts/`
and prints short results. All automated/agent verification is headless; it never
opens windows or captures screenshots. Full local checks need the original-source
submodule and installed game profile. The user runs graphical demos separately.
[WORKFLOW.md](WORKFLOW.md) owns commands, reports and session handoffs.

Use `--timings` for coarse JSON phase measurements on stderr; stdout and
compatibility results remain unchanged. See [profiling](PROFILING.md) for
optimized sampling builds. To produce a local Linux release archive:

```bash
bash tools/package-linux.sh
```

See [NOTICE.md](NOTICE.md) and [LICENSE.md](LICENSE.md) for source origin and terms.

## Stock map preview

Explore Tournament Desert's original heights and base terrain textures:

```bash
./target/release/rsage-viewer --profile artifacts/stock.json \
  --map 'maps/tournament desert/tournament desert.map'
```

WASD pans, Q/E or left drag orbits, the wheel zooms, and R resets. This checkpoint
shows original base tiles and primary blend overlays. Custom edges, extra
blends, cliffs, water and props remain open. A textured Ranger idle-animation preview is available below. CLI inspection
and headless original-routine verification are documented in
[stock terrain preview](TERRAIN.md). Existing combat demos remain available.

## Stock Ranger preview

Inspect the actual Ranger mesh, skeleton, textures and selected original idle clip:

```bash
./target/release/rsage-viewer --profile artifacts/stock.json \
  --map 'maps/tournament desert/tournament desert.map' \
  --model art/w3d/airngr_skn.w3d --animation art/w3d/airngr_sta.w3d
```

The camera starts near the unit; controls match terrain inspection. The model
retains its original scale, with presentation-only placement. See [model scope
and CLI/source checks](MODELS.md). `python3 tools/demo.py model` launches
the same explicit idle preview; add `--base-pose` for static inspection. Random
idle choices, combat/death animation states and broader rendering remain open.

The schema-2 object/module foundation can be tried with
`python3 tools/demo.py combat --scenario scenarios/ranger-object-world.json --paused`.
Its implementation and headless commands are in [OBJECTS](OBJECTS.md).
