# AGENTS.md

Foundry is a workspace of Rust crates for Bevy games, one crate per feature. **The docs hold the
rules,** and they count for you as for everyone. This file adds only what is meant for agents. If a
gitignored `AGENTS.local.md` exists, read it too.

## Read First

| Before you | Read |
|---|---|
| Change anything | [`CONTRIBUTING.md`](CONTRIBUTING.md) |
| Write, change or review a crate | [`docs/crates.md`](docs/crates.md) and the README of the crate |
| Change something that looks odd | [`docs/adr/`](docs/adr/README.md) |
| Write an issue or a pull request | [`docs/templates/`](docs/templates/README.md) |

## Hard Rules

1. **Run `scripts/check.sh` before you call anything done,** and never bypass a hook with
   `--no-verify`.
2. **Read the pinned Bevy source before you use an API:** `~/.cargo/registry/src/*/bevy_*`. What
   you remember is from an older version.
3. **A new rule goes into the docs, not here.** The docs never point to this file.

## How Far to Go Alone

- **Finish the work.** Open the pull request without being asked, review your own diff, and deal with
  every review comment.
- **Look at what you made:** `scripts/shoot.sh` takes a picture of a demo.
- **Merge it yourself** once CI is green. That includes breaking changes and Bevy upgrades: when a
  check can show that it is right, don't wait for the owner.
- **Leave it open for the owner** only when they have to see, hear or feel it to know whether it is
  right. Issues like that have the `demo` label. Give them one command to run and say what to judge.
- **Ask first** before you add a third-party plugin, drop a feature, or build a crate no issue asks
  for. Settle any smaller open choice yourself and say what you chose.
- **Look for an existing plugin before you propose a crate.** Tell the owner what you found, and
  leave it out of the docs: Foundry doesn't tell games what else to use.
