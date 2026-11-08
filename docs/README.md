# rsage

A Rust reimplementation of Command & Conquer: Generals – Zero Hour 1.04 for Linux.
It plays USA, China or GLA against the stock USA AI; see [STATUS](STATUS.md) for what
works. You need your own **Generals** and **Zero Hour** installations; no game data is
included.

## Build

Install Rust (`rustup`), a C/C++ toolchain, Vulkan and ALSA. On Arch Linux
(replace `vulkan-intel` with your GPU's driver):

```bash
sudo pacman -Syu --needed base-devel rustup vulkan-intel vulkan-icd-loader wayland libxkbcommon libx11 libxcursor libxi libxrandr alsa-lib
rustup toolchain install 1.99.0 --profile minimal --component rustfmt --component clippy
cargo build --release --locked
```

Point rsage at your game data once. This writes `artifacts/stock.json`, a list of your
game files and their hashes; your installations are never changed:

```bash
mkdir -p artifacts
./target/release/rsage assets audit --generals /path/to/Generals --zero-hour /path/to/ZeroHour --output artifacts/stock.json
```

rsage finds `artifacts/stock.json` from the current directory upwards; `--profile <file>`
uses another one.

## Play

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
```

`skirmish-play-china.json`, `skirmish-play-gla.json` and `skirmish-play-green-pastures.json`
play the other factions and map. Space pauses, WASD pans and the mouse wheel zooms;
[VIEWER](VIEWER.md) lists all controls.

## Test

Once (and again after deleting `target/`), build the original routines the game-data
tests compare against:

```bash
git submodule update --init --depth 1 -- assets/CnC_Generals_Zero_Hour
for t in animation gameplay_terrain materials pathfinding terrain terrain_tiles w3d; do python3 tools/$t.py --check; done
```

Then test one crate, or all of them:

```bash
cargo test --profile checked --locked -p rsage-sim
cargo test --profile checked --locked -p rsage-compat -p rsage-assets -p rsage-sim -p rsage-scenario -p rsage-cli -p rsage-viewer
```

Without `artifacts/stock.json`, the game-data tests warn and skip.

Every command-line tool: [CLI](CLI.md). Source and licensing: [NOTICE](NOTICE.md), [LICENSE](LICENSE.md).
