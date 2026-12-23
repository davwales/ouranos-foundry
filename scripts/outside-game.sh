#!/usr/bin/env bash
# Builds a game outside the workspace that takes some crates through git, the way a real one does.
# Fails if a crate it didn't ask for comes along, or if the game needs a wrapper to use one.
# Git only has what is committed, so commit first.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

commit=$(git rev-parse HEAD)
repository=$PWD
game=$(mktemp -d)
trap 'rm -rf "$game"' EXIT

mkdir "$game/src"
cp scripts/outside-game.rs "$game/src/main.rs"
cp rust-toolchain.toml "$game/"
cat >"$game/Cargo.toml" <<TOML
[package]
name = "outside-game"
edition = "2024"

[dependencies]
bevy_app = { version = "0.20.1", default-features = false }
bevy_ecs = { version = "0.20.1", default-features = false }
ouranos_health = { git = "file://$repository", rev = "$commit", version = "0", features = ["bevy", "serde"] }
ouranos_loot = { git = "file://$repository", rev = "$commit", features = ["serde"] }
ouranos_rng = { git = "file://$repository", rev = "$commit" }
TOML
expected="ouranos_health ouranos_loot ouranos_rng"

cd "$game"
export CARGO_TARGET_DIR=$repository/target/outside
cargo run --quiet

found=$(cargo tree --prefix none --format '{p}' | awk '/^ouranos_/ { print $1 }' | sort -u | xargs)
[ "$found" = "$expected" ] || {
    echo "the game asked for '$expected' and got '$found'" >&2
    exit 1
}
if cargo tree --prefix none --format '{p}' | grep -E '^bevy_(render|winit|ui|pbr|sprite) '; then
    echo "a crate brought part of Bevy that it has no use for" >&2
    exit 1
fi
echo "an outside game got $found and nothing else"
