# ADR 0002: A change returns what happened, and Bevy announces it as one message

**Status:** accepted

## Context

The Godot version raised a signal in the middle of a change. A handler could then change the same
thing again, and later handlers saw events out of order or about a state that no longer held
(#181, #182, #185). Bevy's observers run at once too, and would bring the same bugs.

## Considered options

- **Observers:** convenient, but they run inside the change.
- **Stored callbacks:** the same, and they can't be saved or cloned.
- **Return values and buffered messages:** nothing runs until the change is complete.

## Decision

Methods that change state return a report, marked `#[must_use]`. In Bevy, a system parameter
(`EffectsMut`) makes the change and writes the same report as a message, and the plugin does so for
what happens over time. A crate has one message type for everything it announces. Library crates
add no observers.

## Consequences

- Whichever system causes a change, every other system can hear of it, in the order it happened.
  Two message types would lose the order between them.
- A system that changes the component directly is not announced. Sometimes that is what it wants.
- A reader may see a message about an entity that is gone by then, and has to put up with that.
- The system parameter borrows the component mutably, so a system reads it through the parameter
  too, not through a second query.
- It also writes the message, so a system that answers a message with another change of the same
  kind needs a `ParamSet`. Bevy says so as the game starts. Sending messages through `Commands`
  would avoid it, but then two systems without an order between them could be announced in another
  order than they ran.
- A game that wants an observer can trigger one from a message in three lines.
