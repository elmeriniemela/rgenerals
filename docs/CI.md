# Continuous integration

`.github/workflows/check.yml` runs format, lint and the workspace tests on GitHub's
`ubuntu-latest` for every push and pull request. Installed asset and viewer tests
skip without game data; [WORKFLOW](WORKFLOW.md#verification) owns that contract.

A self-hosted runner on a spare Linux x86_64 server with a read-only copy of the game
data runs them instead; no game data is uploaded to GitHub. Keep the repository
private then: on a public repository any pull request could run code on the server.
The sections below set it up.

## Server setup

Commands below are for Arch Linux; on Debian/Ubuntu install
`build-essential git libasound2-dev pkg-config` and rustup from rustup.rs. No
GPU or Vulkan is needed: the viewer's tests run without a device.

1. As root, install the build dependencies and create an unprivileged user (no sudo):

   ```bash
   pacman -Syu --needed base-devel git rustup alsa-lib pkgconf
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

To move `check.yml` to the runner:

- Trigger on pushes to `master`, on `pull_request` with `types: [labeled]`, and on
  `workflow_dispatch` (the Actions tab's **Run workflow**).
- Give the job `if: github.event_name != 'pull_request' || github.event.label.name == 'run-ci'`
  and `runs-on: [self-hosted, rsage]`.
- Add `clean: false` to the checkout, so the kept `target/` gives incremental builds,
  and drop the ALSA install and dependency-cache steps. `rust-toolchain.toml` makes
  rustup install the pinned toolchain itself.

## Approving a pull request

Opening or updating a pull request runs nothing. Review the diff, then add the `run-ci`
label; only collaborators with write access can. A label approves the commits present
at that moment: to run later commits, remove the label and add it again. To limit the
`master` runs to your own pushes, add `&& github.actor == 'elmeriniemela'` to the push
case of the job's `if`.
