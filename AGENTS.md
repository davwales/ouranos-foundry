# AGENTS.md

Foundry is a workspace of Rust crates for Bevy games, one crate per feature. This file holds only
what applies to every crate. How a crate works is in its README, and adding one never changes this
file. If a gitignored `AGENTS.local.md` exists, read it too.

## Hard Rules

1. **Run `scripts/check.sh` before you call anything done,** and never bypass a hook with
   `--no-verify`.
2. **Feature crates never depend on each other.** Only `ouranos_rng` may be depended on. Where two
   features meet, the game connects them, and `demos/src/bin/arena.rs` shows how.
3. **Read the pinned Bevy source before you use an API:** `~/.cargo/registry/src/*/bevy_*`. What
   you remember is from an older version.
4. **Comment only the non-obvious *why*.**

## Where to Look

| For | Look at |
|---|---|
| Which crates exist | The table in [`README.md`](README.md) |
| What a crate does and promises | `crates/<name>/README.md` |
| Why it is built this way | [`docs/adr/`](docs/adr/README.md) |
| How issues and pull requests are written | [`docs/templates/`](docs/templates/README.md) |
| The Godot version, frozen | The tag `v4.6.3.29` |

## Commands

```bash
scripts/setup.sh                 # once: git hooks, cargo tools
scripts/check.sh                 # everything CI runs; "check.sh quick" while working
cargo test -p ouranos_effects --all-features
cargo demo effects                  # run a demo
scripts/shoot.sh effects 120     # picture of its 120th frame, without opening a window
```

## Workflow

1. Branch off `origin/main`: `feat/…`, `fix/…`, `refactor/…`, `docs/…`, `ci/…`.
2. Write the tests with the code, and update the README in the same change: it is the spec, and
   its examples run as tests.
3. Raise the version of each crate you changed: the last number, or the middle one when a game has
   to change its code, as with every new Bevy, unless the crate is pure. `check.sh` compares it with
   `main`.
4. Run `check.sh`. Then run the demo and look at the picture.
5. Open a pull request from the [template](docs/templates/pull-request.md) without being asked.
   Its title is a Conventional Commit, with `!` when a game has to change its code.
6. Review your own diff, and deal with every review comment.
7. **Merge it yourself** once CI is green. That includes breaking changes and Bevy upgrades: when
   a check can show that it is right, don't wait for the owner.

**Leave it open for the owner** only when they have to see, hear or feel it to know whether it is
right. Issues like that have the `demo` label. Give them one command to run and say what to judge.

**Ask first** before you add a third-party plugin, drop a feature, or build a crate no issue asks
for. Settle any smaller open choice yourself and say what you chose.

**Don't build what a widely used Bevy plugin already does.** Look for one before you propose a crate,
and name it in the issue, not in the docs: we don't tell games what to use.

## Three Kinds of Crate

| Kind | When | Example |
|---|---|---|
| **pure** | The game calls it and keeps the result. Never mentions Bevy. | `ouranos_rng` |
| **stateful** | Its types live on entities or in resources. Plain Rust by default; the `bevy` feature adds derives and a plugin. | `ouranos_effects` |
| **bevy** | It means nothing without transforms, cameras or physics. | `ouranos_interaction` |

Prefer the first that needs no wrapper type in a game. For a new crate, copy the example of its
kind, and add its row to `README.md` and its demo to `demos/src/bin/`.

## Patterns

`ouranos_effects` shows all of them. When in doubt, do what it does.

1. **Ids are the game's own type.** Take a generic `K`, never a string. State is kept in order
   (`Vec`, `BTreeMap`), so saves and reports come out the same every time.
2. **A change returns what happened. Nothing calls back.** No closures stored, no observers. A
   report is `#[must_use]`, names its `id`, and has a number that moved as `before` and `after`.
3. **In Bevy, one system parameter makes changes and announces them:** `<Component>Mut`, such as
   `EffectsMut`. All that a crate announces is one message type, or its order would be lost. Bevy
   lets no system read it beside the parameter, so the README shows the `ParamSet` for that.
4. **An entity may be gone.** Then the system parameter does nothing and says so, and the README
   says that messages can outlive their entity.
5. **The order within one step is in the README and tested.**
6. **Time and randomness are passed in:** `advance(dt)` in `f64` seconds, and `&mut impl Rng`,
   drawn from with `ouranos_rng::Draw`. The plugin runs in `FixedUpdate` unless the game names
   another schedule, or none. What isn't part of the game's time runs once a frame: the camera, the
   loading of chunks.
7. **`Changed<T>` means something happened,** not that a clock moved. Bypass it for a countdown.
8. **Plain state never holds an `Entity`.** Who caused something is a type the game chooses.
9. **Saving is `serde`, behind a feature.** Save ids, never definitions, and a list of pairs, never
   a map: JSON has no key like `Town(7)`. Loading reports nothing.
10. **Bad configuration is an error when it is built.** Nothing panics, and no system returns an
    error. What can only show at run time is logged and skipped.
11. **One `<Name>Plugin` per crate, and one `<Name>Systems` set if it has systems,** built on
    `bevy_ecs` and the like, never on `bevy`.
12. **No UI, no sound, no input keys, no text for the player.** A crate offers what those need, and
    its demo shows them.
13. **Leave out what no game asks for.** An option nobody uses is code to read, test and port.

## Tests

- Files in `tests/`, through the public API: `<feature>.rs` for the rules, `plugin.rs` for Bevy,
  `save.rs` for `serde`. Each says in its first line what it covers.
- A test is named after the rule it proves: `a_hold_uses_it_once_when_it_is_complete`.
- **See it fail.** Break the code and check that a test notices.
- **Don't pass by luck.** Turn on `ambiguity_detection` for the plugin's schedule, add a system that
  runs "after the set" before the plugin, and try spawned entities in both orders.
