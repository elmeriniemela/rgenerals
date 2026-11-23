# rsage

A Rust reimplementation of Command & Conquer: Generals – Zero Hour 1.04 for Linux.
It plays USA, China or GLA against the stock USA AI; see [STATUS](STATUS.md) for what
works. You need your own **Generals** and **Zero Hour** installations; no game data is
included.

## Build

Install Rust (`rustup`), a C toolchain, Vulkan and ALSA. On Arch Linux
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

`assets/Generals.sha256` and `assets/ZeroHour.sha256` catalog the expected game files:
every file of the installations rsage is developed against, with its SHA-256. To compare
yours, run `sha256sum -c` from a directory holding them as `Generals/` and `ZeroHour/`
(for example `assets/`, where both are git-ignored):

```bash
cd assets && sha256sum -c --quiet Generals.sha256 ZeroHour.sha256
```

## Play

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
cargo run --release -p rsage-viewer    # the original main menu and skirmish lobby
```

`skirmish-play-china.json`, `skirmish-play-gla.json` and `skirmish-play-green-pastures.json`
play the other factions and map. P pauses, the arrow keys pan and the mouse wheel zooms;
[VIEWER](VIEWER.md) lists all controls.

## Test

```bash
cargo test --profile checked --locked -p <crate> --lib <full_test_path> -- --exact
```

Run only specific relevant tests; see [WORKFLOW](WORKFLOW.md#verification).
Without `artifacts/stock.json`, game-data tests warn and skip. Porting reads the
original source, a pinned submodule:

```bash
git submodule update --init --depth 1 -- assets/CnC_Generals_Zero_Hour
```

Every command-line tool: [CLI](CLI.md). Source and licensing: [NOTICE](NOTICE.md), [LICENSE](LICENSE.md).
