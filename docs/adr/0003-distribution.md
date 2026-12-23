# ADR 0003: Games follow a branch per Bevy version

**Status:** accepted

## Context

Only the Ouranos games use these crates. A Bevy release breaks its API every few months, and a
crate built for one version doesn't work with another. Cargo treats two commits of the same
repository as two unrelated sets of crates.

## Considered options

- **crates.io:** needs a version and a release for each of thirteen crates.
- **A tag per release:** one game naming two tags gets two incompatible copies of the same types.
- **A branch per Bevy version:** `Cargo.lock` pins the commit, and all crates share it.

## Decision

The third. `bevy-branch.yml` keeps `bevy-0.20` level with `main`. When `main` moves to Bevy 0.21,
the workflow starts `bevy-0.21` and `bevy-0.20` stays where it was.

## Consequences

- No versions, changelog or release workflow. A `!` in a pull request title marks what breaks.
- `cargo update` never changes a game's Bevy version.
- An old branch gets no fixes. A game that needs one upgrades, or someone backports it.
- Nothing here is stored in Git LFS, because Cargo doesn't fetch it.
