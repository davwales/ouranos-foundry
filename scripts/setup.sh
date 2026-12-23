#!/usr/bin/env bash
# Run once in a fresh clone: turns on the git hooks and installs the two extra tools.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

git config core.hooksPath scripts
command -v cargo-hack >/dev/null || cargo install cargo-hack --locked
command -v cargo-semver-checks >/dev/null || cargo install cargo-semver-checks --locked
command -v jq >/dev/null || echo "Install jq with your package manager: check.sh needs it." >&2
command -v gamescope >/dev/null || echo "Optional: with gamescope, shoot.sh takes pictures without opening a window." >&2
