# ADR 0003: A branch per Bevy version, and SemVer per crate

**Status:** accepted

## Context

A game has to know which crates fit its Bevy, and whether an update breaks its code. A Bevy release
breaks its API every few months. Cargo treats two commits of the same repository as two unrelated
sets of crates. So far only the Ouranos games use these.

## Considered options

- **crates.io:** the usual place. But a published version stays public for good, and each of
  thirteen crates needs a release of its own.
- **A tag per release:** one game naming two tags gets two incompatible copies of the same types.
- **A branch per Bevy version:** `Cargo.lock` pins the commit, and all crates share it. Alone, it
  doesn't say what an update breaks.
- **One version for all crates:** a change to one would look like a change to thirteen.

## Decision

A branch per Bevy version, and a version of its own for each crate, as
[Bevy's guide](https://bevy.org/learn/quick-start/plugin-development/) recommends.

- `bevy-branch.yml` keeps `bevy-0.20` level with `main`. When `main` moves to Bevy 0.21, the workflow
  starts `bevy-0.21` and `bevy-0.20` stays where it was.
- Versions follow [Cargo's SemVer rules](https://doc.rust-lang.org/cargo/reference/semver.html).
  While they start with 0, the middle number rises when a game has to change its code, and the last
  one for everything else. Another Bevy or Avian is such a break.
- Each README has a table of the versions that fit a Bevy.

## Consequences

- A game writes `branch` and `version`. `cargo update` then never changes its Bevy, and stops with an
  error where it would break its code.
- `check.sh semver` fails when a changed crate keeps its version, or when `cargo-semver-checks` finds
  a break that the version hides. That finds changes to the API, not to what the code does.
- No changelog: the title of a pull request that breaks something has a `!`.
- An old branch gets no fixes. A game that needs one upgrades, or someone backports it.
- Publishing to crates.io later needs no new versions, only the releases.
- Nothing here is stored in Git LFS, because Cargo doesn't fetch it.
