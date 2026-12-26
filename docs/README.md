<p align="center"><img src="logo.svg" alt="rgenerals" width="620"></p>

<p align="center"><b>Command & Conquer: Generals – Zero Hour, rebuilt from the original source in Rust.</b><br>
Native on Linux. Your own game data. The same game you remember.</p>

---

Zero Hour 1.04 is rebuilt here system by system, by reading the original source: the
same rules, formulas, timings and AI decisions, so a match plays the way it did in 2003.
There is no emulation layer and no Wine, just a native Vulkan client on top of a deterministic
simulation core. Bring your own **Generals** and **Zero Hour** installations; no game
data ships with the project.

## What you can play today

- **The original front end.** The main menu over the live shell map, skirmish lobby, score
  screen and honors, campaigns and the Generals' Challenge.
- **All three factions.** Full USA, China and GLA rosters against every faction's stock AI on
  every official map.
- **Base building and economy.** Dozers and Workers, supply, oil derricks, production and power.
- **Combat ported from the source.** Weapons, armor, attack-move, guard, stealth, missiles and
  base defenses.
- **Air power and support.** Helicopters, runway jets, special powers, transports and garrisons.
- **Generals and veterancy.** Upgrades, promotions and generals' sciences.
- **The stock look and sound.** W3D models, terrain, water, weather, particles, audio, music and
  Bink movies, all from your installation.
- **LAN multiplayer.** Lockstep games with a LAN lobby, direct connect and chat.
- **Saves and replays.** Save mid-match, restore, and replay recorded games.

The game is playable but not complete; [STATUS](STATUS.md) lists what is ported so far.

## Why it is built this way

- **Faithful first.** Each behavior is ported from the original classes and INI fields before
  anything is redesigned, including the quirks players notice.
- **One authoritative core.** The headless simulation, the game client and network peers all run the
  same deterministic world, independent of graphics, audio and clocks.
- **Proven by play.** Gameplay is checked by tests that play stock matches on the real game data
  and assert what happens at given ticks.

## Build and play

On Arch Linux (use your GPU's Vulkan driver in place of `vulkan-intel`):

```bash
sudo pacman -Syu --needed base-devel rustup vulkan-intel vulkan-icd-loader \
  wayland libxkbcommon libx11 libxcursor libxi libxrandr alsa-lib
rustup toolchain install 1.99.0 --profile minimal --component rustfmt --component clippy
ln -s /path/to/ZeroHour assets/ZeroHour   # your installations, only read
ln -s /path/to/Generals assets/Generals
cargo run --release --locked -p rgenerals-game
```

`cd assets && sha256sum -c --quiet Generals.sha256 ZeroHour.sha256` compares your files with
the installations rgenerals is developed against. [GAME](GAME.md) lists the controls.

## Develop

```bash
git submodule update --init --depth 1 -- assets/CnC_Generals_Zero_Hour   # original source
RGENERALS_NO_ASSETS=1 cargo test --profile checked --locked -p <crate>   # synthetic tests
```

Start with [WORKFLOW](WORKFLOW.md).

## License

Source and licensing: [NOTICE](NOTICE.md), [LICENSE](LICENSE.md). Command & Conquer,
Generals and Zero Hour are trademarks of Electronic Arts; this project is not affiliated
with or endorsed by EA.
