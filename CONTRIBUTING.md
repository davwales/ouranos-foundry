# Contributing

**Foundry is a personal project, and pull requests from others aren't reviewed.** You are welcome to
use the crates, and to fork them and maintain your own version. What follows is how changes are made
here.

[How a crate is built](docs/crates.md) has the patterns that all crates share, and the
[decision records](docs/adr/README.md) say why.

## Commands

```bash
scripts/setup.sh                 # once: git hooks, cargo tools
scripts/check.sh                 # everything CI runs; "check.sh quick" while working
cargo test -p ouranos_effects --all-features
cargo demo effects               # run a demo
scripts/shoot.sh effects 120     # picture of its 120th frame, without opening a window
```

## Making a Change

1. Branch off `origin/main`: `feat/…`, `fix/…`, `refactor/…`, `docs/…`, `ci/…`.
2. Write the tests with the code, and update the README in the same change: it is the spec, and its
   examples run as tests. Comment only the non-obvious *why*.
3. Raise the version of each crate you changed: the last number, or the middle one when a game has
   to change its code, as with every new Bevy, unless the crate is pure. `check.sh` compares it with
   `main`.
4. Run `check.sh`, and never bypass a hook with `--no-verify`. Then run the demo and look at it.
5. Open a pull request from the [template](docs/templates/pull-request.md). Its title is a
   Conventional Commit, with `!` when a game has to change its code.
6. Claude reviews it once, when it is opened. Fix what it is right about, and answer the rest. When
   `ci` is green, squash it into `main`.

A red `review` doesn't block a merge. If it can't sign in, its token has run out, which happens once
a year: make a new one with `claude setup-token`, and save it with
`gh secret set CLAUDE_CODE_OAUTH_TOKEN`.

## What Belongs Here

A feature that more than one game can use, and that no widely used Bevy plugin already covers. Start
a new crate from an [issue](docs/templates/README.md).
