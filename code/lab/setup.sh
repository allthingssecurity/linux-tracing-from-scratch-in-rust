#!/usr/bin/env bash
# Install what khoji's lab needs, on Ubuntu or Debian (the Lima VM, or your own
# Linux machine). Run it as yourself, not as root: it asks sudo where it must.
#
# What it changes:
#   - apt packages: build-essential (gcc, which builds the targets, and the
#     linker Rust needs; objdump), strace and ltrace (the tools khoji is
#     checked against), util-linux (unshare, setpriv), curl
#   - Rust, the minimal profile, in ~/.rustup and ~/.cargo (from rustup.rs),
#     plus rustfmt and clippy
# It changes no kernel setting: the demos that need one change it themselves
# and put it back (chapters 9 and 10).
# To undo: `rustup self uninstall`, then `sudo apt remove ltrace` if you like.
#
# On Fedora the same packages are:
#   sudo dnf install gcc binutils strace ltrace util-linux curl
set -e
if ! command -v apt-get >/dev/null; then
    echo "This script knows only apt (Ubuntu, Debian). See the Fedora line at its top."
    exit 1
fi
echo "Installing packages (sudo apt-get) ..."
sudo apt-get update -qq
sudo DEBIAN_FRONTEND=noninteractive NEEDRESTART_SUSPEND=1 apt-get install -y -qq \
    build-essential strace ltrace util-linux curl >/dev/null
if ! command -v cargo >/dev/null && [ ! -x "$HOME/.cargo/bin/cargo" ]; then
    echo "Installing Rust (rustup, minimal profile) ..."
    curl -sSf https://sh.rustup.rs | sh -s -- -y -q --profile minimal \
        --component rustfmt,clippy >/dev/null
fi
"$HOME/.cargo/bin/rustc" --version
gcc --version | head -n 1
uname -r -m
echo "Ready."
