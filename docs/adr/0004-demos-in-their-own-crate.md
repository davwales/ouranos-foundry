# ADR 0004: Demos live in one unpublished crate

**Status:** accepted

## Context

Crates hold state and rules only, so without a demo there is nothing to look at. Demos need a
window, a renderer and some UI, and the useful ones combine crates that must not know each other.

## Considered options

- **`examples/` in each crate:** the usual place. But Cargo builds an example's dependencies for
  the crate's tests too: about 350 packages where a crate needs about 70.
- **One `demos` crate:** one place that may depend on everything.

## Decision

The second, with one program per feature in `demos/src/bin/`.

## Consequences

- Testing a crate never builds a renderer, and a game never sees the demos.
- The UI a crate leaves out, and the code that joins two crates, exists once as an example that CI
  compiles.
- All demos are built with the same features, so a missing one shows only in the crate's own tests.
