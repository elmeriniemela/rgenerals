# rsage

A Rust reimplementation targeting stock Zero Hour 1.04, Linux first. The current
release reads game data, runs deterministic scenarios (combat, movement, group
orders and click commands on stock maps) and renders them in a live Linux viewer;
full matches are not implemented. See [PLAN.md](PLAN.md), [STATUS.md](STATUS.md), and the
[parity checklist](PARITY.md).

## Build and try it

For a local release archive, extract it and run `./rsage compat verify` from the
extracted directory. Replace `./target/release/rsage` below with `./rsage`.

On Arch Linux, install the build tools and, for the viewer, Vulkan/window libraries
(`vulkan-intel` is for Intel graphics; use your GPU's Vulkan driver):

```bash
sudo pacman -Syu --needed base-devel git git-lfs rustup python wine
sudo pacman -Syu --needed vulkan-intel vulkan-icd-loader vulkan-tools wayland libxkbcommon libx11 libxcursor libxi libxrandr
```

The project pins Rust 1.99.0. To add the named toolchain manually if it is not
already installed:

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

## Try the scenarios

Every file in `scenarios/` runs headlessly and prints its review text and
expectations with PASS/FAIL:

```bash
./target/release/rsage sim run --profile artifacts/stock.json scenarios/ranger-group-move.json
```

Scenarios with a map also open in the viewer, which renders that map and its units
over the same simulation (profile defaults to `artifacts/stock.json`):

```bash
cargo run --release -p rsage-viewer -- scenarios/ranger-group-move.json --paused
```

Controls and what the viewer shows: [VIEWER](VIEWER.md).

## Development and profiling

From the repository root:

```bash
python3 tools/verify.py
python3 tools/verify.py --component models
python3 tools/verify.py --full --profile artifacts/stock.json
```

The verification runner saves full logs and per-check timings under `artifacts/`
and prints short results. All automated/agent verification is headless; it never
opens windows or captures screenshots. Full local checks need the original-source
submodule and installed game profile. The user runs the viewer separately.
[WORKFLOW.md](WORKFLOW.md) owns commands, reports and session handoffs.

Use `--timings` for coarse JSON phase measurements on stderr; stdout and
compatibility results remain unchanged. See [profiling](PROFILING.md) for
optimized sampling builds. To produce a local Linux release archive:

```bash
bash tools/package-linux.sh
```

See [NOTICE.md](NOTICE.md) and [LICENSE.md](LICENSE.md) for source origin and terms.
