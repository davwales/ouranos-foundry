# How a Crate Is Built

This holds for every crate. What one crate does is in its own README, which is its spec.

**Feature crates never depend on each other.** Only `ouranos_rng` may be depended on. Where two
features meet, the game connects them, and [`arena.rs`](../demos/src/bin/arena.rs) shows how.

## Three Kinds of Crate

| Kind | When | Example |
|---|---|---|
| **pure** | The game calls it and keeps the result. Never mentions Bevy. | `ouranos_rng` |
| **stateful** | Its types live on entities or in resources. Plain Rust by default; the `bevy` feature adds derives and a plugin. | `ouranos_effects` |
| **bevy** | It means nothing without transforms, cameras or physics. | `ouranos_interaction` |

Prefer the first that needs no wrapper type in a game. For a new crate, copy the example of its
kind, and add its row to the [README](../README.md) and its demo to
[`demos/src/bin/`](../demos/src/bin).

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
    `bevy_ecs` and the like, never on `bevy`. If it has definitions, `without_defs()` waits for a
    game that reads them from a file: until they are there its systems leave everything as it is, and
    `<Component>Mut` changes nothing and logs an error.
12. **No UI, no sound, no input keys, no text for the player.** A crate offers what those need, and
    its demo shows them.
13. **Leave out what no game asks for.** An option nobody uses is code to read, test and port.

## Demos

A demo with somebody to steer is played with the mouse or without it. WASD walks. Left click and J do
the first action, right click and K the second: a click goes to the mouse, a key the way you last
walked. Other keys lie near WASD.

## Tests

- Files in `tests/`, through the public API: `<feature>.rs` for the rules, `plugin.rs` for Bevy,
  `save.rs` for `serde`. Each says in its first line what it covers.
- A test is named after the rule it proves: `a_hold_uses_it_once_when_it_is_complete`.
- **See it fail.** Break the code and check that a test notices.
- **Don't pass by luck.** Turn on `ambiguity_detection` for the plugin's schedule, add a system that
  runs "after the set" before the plugin, and try spawned entities in both orders.
