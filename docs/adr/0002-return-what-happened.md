# ADR 0002: A change returns what happened; plugins write messages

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

Methods that change state return a report, marked `#[must_use]`. For what happens over time, the
plugin writes the reports as messages. Library crates add no observers.

## Consequences

- The code that causes a change handles its result on the next line.
- A reader may see a message about an entity that is gone by then, and has to put up with that.
- A game that wants an observer can trigger one from a message in three lines.
