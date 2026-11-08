# Continuous integration

CI runs on a self-hosted GitHub Actions runner on a spare Linux x86_64 server that holds
a read-only copy of the game data, so the game-data tests run instead of skipping. No
game data is uploaded to GitHub. Keep the repository private: on a public repository
any pull request could run code on the server.

Runs start on pushes to `master`, on a pull request only when the `run-ci` label is
added, and by hand from the Actions tab (**Run workflow**).

## Server setup

Commands below are for Arch Linux; on Debian/Ubuntu install
`build-essential git python3 libasound2-dev pkg-config` and rustup from rustup.rs. No
GPU or Vulkan is needed: the viewer's tests run without a device.

1. As root, install the build dependencies and create an unprivileged user (no sudo):

   ```bash
   pacman -Syu --needed base-devel git rustup python alsa-lib pkgconf
   useradd -m runner
   ```

2. From your desktop, copy the game data; then, on the server, make it read-only:

   ```bash
   rsync -a assets/Generals assets/ZeroHour runner@SERVER:/home/runner/gamedata/
   ```
   ```bash
   chmod -R a-w /home/runner/gamedata
   ```

3. As `runner`, create the content profile in `/home/runner/artifacts/`. rsage looks for
   `artifacts/stock.json` in the current directory and its parents, and the runner's
   checkout lives under `/home/runner/`, so every test finds it. A desktop
   `stock.json` cannot be copied: it records the desktop's paths.

   ```bash
   sudo -iu runner
   rustup default 1.99.0
   git clone git@github.com:elmeriniemela/rsage.git ~/rsage-setup && cd ~/rsage-setup
   cargo build --release --locked -p rsage-cli
   mkdir -p ~/artifacts
   ./target/release/rsage assets audit --generals ~/gamedata/Generals --zero-hour ~/gamedata/ZeroHour --output ~/artifacts/stock.json
   cd ~ && rm -rf ~/rsage-setup
   ```

   The clone needs access to the private repository (an SSH key, or HTTPS with your
   GitHub credentials once). Rerun the audit whenever the game files change.

4. Register the runner: on GitHub, **Settings → Actions → Runners → New self-hosted
   runner**, Linux x64. Run its download commands as `runner` in `~/actions-runner`,
   then configure it with the token that page shows:

   ```bash
   ./config.sh --url https://github.com/elmeriniemela/rsage --token <TOKEN> --labels rsage --unattended
   ```

   As root, install it as a service so it survives reboots:

   ```bash
   cd /home/runner/actions-runner && ./svc.sh install runner && ./svc.sh start
   ```

5. Create the label that approves a pull request's run:

   ```bash
   gh label create run-ci --description "Run CI on the self-hosted runner"
   ```

## Workflow

`.github/workflows/check.yml`:

```yaml
name: Check
on:
  push:
    branches: [master]
  pull_request:
    types: [labeled]
  workflow_dispatch:
permissions:
  contents: read
jobs:
  check:
    if: >
      github.event_name != 'pull_request' ||
      github.event.label.name == 'run-ci'
    runs-on: [self-hosted, rsage]
    steps:
      - uses: actions/checkout@v7
        with:
          persist-credentials: false
          clean: false          # keep target/: incremental builds and the built reference routines
          submodules: false
      - name: Check out original source reference
        run: git submodule update --init --depth 1 -- assets/CnC_Generals_Zero_Hour
      - name: Build the original routines
        run: for t in animation gameplay_terrain materials pathfinding terrain terrain_tiles w3d; do python3 tools/$t.py --check; done
      - name: Format
        run: cargo fmt --all --check
      - name: Lint
        run: cargo clippy --workspace --all-targets --locked -- -D warnings
      - name: Tests of every crate, with game data
        run: cargo test --workspace --profile checked --locked
```

`rust-toolchain.toml` makes rustup install the pinned toolchain itself, and the kept
`target/` replaces a dependency cache.

## Approving a pull request

Opening or updating a pull request runs nothing. Review the diff, then add the `run-ci`
label; only collaborators with write access can. A label approves the commits present
at that moment: to run later commits, remove the label and add it again. To limit the
`master` runs to your own pushes, add `&& github.actor == 'elmeriniemela'` to the push
case of the job's `if`.
