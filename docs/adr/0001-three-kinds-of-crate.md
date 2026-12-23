# ADR 0001: Crates are plain Rust with an optional `bevy` feature

**Status:** accepted

## Context

A feature should be usable outside Bevy where that costs a Bevy game nothing. But Rust allows only
the crate that defines a type to make it a component. A fully Bevy-free `Health` would force every
game to wrap it.

## Considered options

- **Bevy plugins only:** simple, but the rules can't be used or tested without Bevy.
- **A plain crate and a `_bevy` crate beside it:** twice the crates, and the second one has to wrap
  every type.
- **A plain crate with a `bevy` feature:** the derives sit on the types themselves.

## Decision

The third, with three kinds of crate: **pure**, **stateful** and **bevy** (see [`docs/crates.md`](../crates.md)). The
`bevy` feature is off by default and only ever adds. `check.sh` builds the first two without Bevy.

## Consequences

- A game names the feature: `features = ["bevy"]`.
- State can't hold an `Entity`, so who caused something is a type the game chooses.
- Rules are tested as plain functions. Only the plugin's tests need an `App`.
