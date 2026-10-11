# rsage

A Rust reimplementation targeting stock Zero Hour 1.04, Linux first. The current
release includes the **compatibility toolkit and milestone 2 weapon/body,
attack-state and scheduled combat probes**, plus a live Linux scenario viewer. It reads game data and runs deterministic combat scenarios;
full matches and map rendering are not implemented. See [PLAN.md](PLAN.md), [STATUS.md](STATUS.md), and the
[parity checklist](docs/PARITY.md).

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
See [weapon/body scope and evidence](docs/COMBAT.md). The next layer is runnable as:

```bash
./target/release/rsage sim run --profile artifacts/stock.json \
  scenarios/ranger-attack-states.json
```

This fixture adds the original aim/fire state sequence, producing shots at 1, 5,
9, 31 and zero target health at tick 339. Geometry/range and scheduling are still
fixture assumptions in that scope. See [attack-state boundary](docs/ATTACK.md).

The scheduler layer is also runnable:

```bash
./target/release/rsage sim run --profile artifacts/stock.json \
  scenarios/ranger-scheduled-duel.json
```

This controlled duel uses the original update heap and wake rules. Actor 2 survives
with health 5 at tick 340; `--json --trace` exposes per-tick heap/state snapshots.
Geometry, full AI sleep calculation and death callbacks remain open. See
[scheduler scope and verification](docs/SCHEDULER.md).

## Watch the same scenario

```bash
./target/release/rsage-viewer --profile artifacts/stock.json \
  scenarios/ranger-scheduled-duel.json
```

The first graphical preview runs the same simulation and JSON scenario as the CLI.
Space pauses, Right advances one tick, R restarts, and -/+ changes playback speed.
Buttons provide the same controls. Add `--paused` to start with single stepping.
This scenario mode uses labeled diagram symbols and live health/attack displays.
Separate map/Ranger inspection modes are available below; authoritative gameplay
positions remain pending. Every scenario tick matches the headless runner. See [viewer controls, verification and next steps](docs/VIEWER.md).

## Development and profiling

Initialize the original-source submodule before running the C++ reference checks
(CI runs the same command):

```bash
git submodule update --init --depth 1 -- assets/CnC_Generals_Zero_Hour
```

```bash
bash tools/check.sh
python3 tools/reference/generate.py --check
python3 tools/reference/combat.py --check
python3 tools/reference/state_machine.py --check
python3 tools/reference/attack.py --check
python3 tools/reference/scheduler.py --check
python3 tools/reference/terrain.py --check
python3 tools/reference/w3d.py --check
cargo test --workspace --release --locked
cargo build --release --locked
python3 tools/check_installation.py --profile artifacts/stock.json
python3 tools/check_combat.py --profile artifacts/stock.json
# Optional graphical integration; requires a desktop and Vulkan GPU:
python3 tools/check_viewer.py --profile artifacts/stock.json
python3 tools/check_terrain.py --profile artifacts/stock.json
# Also open a short terrain preview (requires display/Vulkan):
python3 tools/check_terrain.py --profile artifacts/stock.json --viewer
python3 tools/check_model.py --profile artifacts/stock.json
python3 tools/check_model.py --profile artifacts/stock.json --viewer
```

The normal check uses synthetic fixtures and committed reference vectors, so it
does not require game content or Wine. The reference generator extracts original
C++ functions and compiles a Linux x86_64 x87 oracle, with provenance in the vector
file. Its results are **source-derived**, not stock-executable verified.

Use `--timings` for coarse JSON phase measurements on stderr; stdout and
compatibility results remain unchanged. See [profiling](docs/PROFILING.md) for
optimized sampling builds. To produce a local Linux release archive:

```bash
bash tools/package-linux.sh
```

See [NOTICE.md](NOTICE.md) and [LICENSE.md](LICENSE.md) for source origin and terms.

## Stock map preview

Explore Tournament Desert's original heights now:

```bash
./target/release/rsage-viewer --profile artifacts/stock.json \
  --map 'maps/tournament desert/tournament desert.map'
```

WASD pans, Q/E or left drag orbits, the wheel zooms, and R resets. This checkpoint
shows an untextured terrain mesh; textures, water and props remain
next work; a separate Ranger base-pose preview is available below. CLI inspection and original-routine/GPU verification are documented in
[stock terrain preview](docs/TERRAIN.md). Existing combat demos remain available.

## Stock Ranger preview

Add the actual Ranger mesh and skeleton in an untextured static base pose:

```bash
./target/release/rsage-viewer --profile artifacts/stock.json \
  --map 'maps/tournament desert/tournament desert.map' \
  --model art/w3d/airngr_skn.w3d
```

The camera starts near the unit; controls match terrain inspection. The model
retains its original scale, with presentation-only placement. See [model scope
and CLI/source/GPU checks](docs/MODELS.md). Animations and stock materials remain
next work.
