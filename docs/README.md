# rsage

rsage is a Rust reimplementation of Command & Conquer: Generals – Zero Hour,
targeting the original 1.04 gameplay on Linux. It currently plays a Tournament
Desert skirmish against the stock AI with combat, movement, construction, supply
gathering and unit production. Full matches are still in development.

You need your own installations of **Generals** and **Zero Hour**. Game data is
not included. See [STATUS](STATUS.md) for current capabilities.

## Build and try it

Run all commands from the root of your fresh clone. You need Rust via `rustup`,
a C/C++ build toolchain, a Linux desktop with a Vulkan driver for your GPU, and ALSA
for the viewer's sound output.
On Arch Linux, install the dependencies below (`vulkan-intel` is for Intel GPUs;
substitute your GPU's driver):

```bash
sudo pacman -Syu --needed base-devel rustup vulkan-intel vulkan-icd-loader wayland libxkbcommon libx11 libxcursor libxi libxrandr alsa-lib
```

Build with the project's pinned Rust toolchain:

```bash
rustup toolchain install 1.99.0 --profile minimal --component rustfmt --component clippy
cargo build --release --locked
```

Create a local content profile that tells rsage where to find your game data.
Replace both paths with your actual installation directories:

```bash
mkdir -p artifacts
./target/release/rsage assets audit \
  --generals assets/Generals \
  --zero-hour assets/ZeroHour \
  --output artifacts/stock.json
```

The profile records local paths and file hashes; your game files stay unchanged.
The output must be a new file. If you later change the game files, capture a new
profile and use its path with `--profile`.

Play USA against the stock AI (`skirmish-play-china.json` and `skirmish-play-gla.json`
play China and GLA; `skirmish-play-green-pastures.json` plays USA on Green Pastures
instead of Tournament Desert):

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json --paused
```

Press **Space** to play or pause, **Right arrow** to advance one tick, and **R**
to restart. Use **WASD** to pan and the mouse wheel to zoom. See [VIEWER](VIEWER.md)
for all controls.

If startup reports `No such file or directory (os error 2)`, check that you are
in the repository root and have created `artifacts/stock.json`. To use a profile
stored elsewhere:

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json --paused \
  --profile /path/to/stock.json
```

## Run the tests

The game-data tests compare against original C++ routines built from the reference
source (`assets/CnC_Generals_Zero_Hour`) into `target/reference/`; build them once,
and again after deleting `target/`:

```bash
git submodule update --init --depth 1 -- assets/CnC_Generals_Zero_Hour
for t in animation gameplay_terrain materials pathfinding terrain terrain_tiles w3d; do
  python3 tools/$t.py --check
done
```

Format, lint and test with cargo. Tests that need game data skip unless
`RSAGE_PROFILE` names your profile:

```bash
cargo fmt --all --check
cargo clippy --locked -p rsage-sim --all-targets -- -D warnings
cargo test --profile checked --locked -p rsage-sim      # one crate, no game data
RSAGE_PROFILE=artifacts/stock.json cargo test --profile checked --locked -p rsage-compat -p rsage-assets -p rsage-sim -p rsage-scenario -p rsage-cli -p rsage-viewer
```

With the profile set, the installed `rsage-scenario` tests also play stock units on
Tournament Desert and check each gameplay outcome.

Source and licensing: [NOTICE](NOTICE.md), [LICENSE](LICENSE.md).
