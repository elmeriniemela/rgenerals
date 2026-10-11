# Arch Linux setup

## Foundation and Wine reference testing

Install the build tools, Git LFS, Rust toolchain manager, Python, and Wine:

```bash
sudo pacman -Syu --needed base-devel git git-lfs rustup python wine
rustup default stable
rustup component add rustfmt clippy
```

At the time of inspection, this machine had everything in that package list except `rustup`. Rustup installs and manages the Rust toolchain, including Cargo.

Package reference: [rustup](https://archlinux.org/packages/extra/x86_64/rustup/).

## Later graphical client

This machine has Intel Meteor Lake graphics. Install the Intel Vulkan driver, Vulkan loader and diagnostic tools, and Wayland/X11 libraries:

```bash
sudo pacman -Syu --needed vulkan-intel vulkan-icd-loader vulkan-tools wayland libxkbcommon libx11 libxcursor libxi libxrandr
```

All packages in this second list were already installed at the time of inspection. They are for the later wgpu/winit client; the first milestone is headless.

Package reference: [vulkan-intel](https://archlinux.org/packages/extra/x86_64/vulkan-intel/).
