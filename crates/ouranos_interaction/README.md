# ouranos_interaction

Walk up to it or look at it, press the button: doors, chests, levers, someone to talk to. The crate
decides which one the player means and when it is used. What happens then is up to the game.

```rust
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_ecs::prelude::*;
use bevy_transform::prelude::*;
use ouranos_interaction::{
    Interactable, InteractionKind, InteractionMessage, InteractionPlugin, Interactor, InteractorMut,
};

#[derive(Component)]
struct Door {
    open: bool,
}

#[derive(Resource)]
struct UseButton {
    just_pressed: bool,
    just_released: bool,
}

fn setup(mut commands: Commands) {
    commands.spawn((Interactor::new_2d(40.0), Transform::default()));
    commands.spawn((
        Door { open: false },
        Interactable { radius: 10.0, ..Default::default() },
        Transform::from_xyz(30.0, 0.0, 0.0),
    ));
}

fn buttons(button: Res<UseButton>, player: Single<Entity, With<Interactor>>, mut interact: InteractorMut) {
    if button.just_pressed {
        interact.press(*player);
    }
    if button.just_released {
        interact.release(*player);
    }
}

fn open_doors(mut messages: MessageReader<InteractionMessage>, mut doors: Query<&mut Door>) {
    for message in messages.read() {
        if message.kind == InteractionKind::Used {
            if let Ok(mut door) = doors.get_mut(message.interactable) {
                door.open = !door.open;
            }
        }
    }
}

App::new()
    .add_plugins(InteractionPlugin::default())
    .insert_resource(UseButton { just_pressed: false, just_released: false })
    .add_systems(Startup, setup)
    .add_systems(Update, (buttons, open_doors));
```

## Pieces

| Type | For |
|---|---|
| `Interactable` | Goes on what can be used: `enabled`, `priority`, `hold`, `radius`. A component. |
| `Interactor` | Goes on who uses it. Tells you `focused()` and `hold_progress()`. A component. |
| `InteractionArea` | Goes on either one that is a box: its `size`, and where its `center` is. A component. |
| `InteractorMut` | Presses and releases the button: `press`, `release`, `use_now`. Also `set_enabled`. A system parameter. |
| `InteractionMessage` | What happened, between whom. `Used` is the one to react to. |
| `LooksAt` | Goes on an interactor to choose its focus yourself. A component. |
| `Wants` | Goes on an interactor to focus what was clicked on, once it is in reach. A component. |

- **A prompt** ("E  Open"): each frame, read `focused()` of the player and show the text the game
  keeps for that entity. The `interaction` demo does this, with a bar for `hold_progress()`.
- **First person:** give the player `LooksAt`, and each step set it to what your physics ray hits.
  Walls then block it, because the ray hits them first.
- **Click on it, walk there, use it:** set `Wants` to what was clicked on and start walking. When
  that is `focused()`, stop and call `use_now`. The `interaction` demo does this.
- **A conversation or a cutscene:** `set_enabled(player, false)`, and `true` when it is over.
- **Seen from the side:** give the door and the player an `InteractionArea`, and the player a reach
  of 0. Then a door is in reach where the two overlap.
- **A computer player** calls `use_now` when it wants to.

## Semantics

- **Focus:** of everything `enabled` and in reach, what it `Wants`, then the highest `priority`,
  then the nearest. Of several that it stands in, the nearest is the one whose middle is. An
  interactor focuses one at a time. Several can focus the same thing, and none focuses itself.
- **Reach** is measured from edge to edge. The edge is that of the `InteractionArea`, or the origin
  of the entity without one, and what is used extends further by its `radius`. `new_2d` leaves out Z.
- **An area turns with its entity,** and then counts as the upright box around it. Neither an area nor
  a `radius` grows with the scale of the entity.
- **A press with nothing to use returns false,** also when the focus has just been turned off or
  despawned. Let the button mean something else then.
- **A hold** starts with a press, and is used once when it is complete. Holding on doesn't use it
  again, and neither does another press. `use_now` completes it at once.
- **Losing the focus abandons a hold.** The order is `HoldAbandoned`, `Unfocused`, and then
  `Focused` for the next one.
- **An interactor that is turned off** loses its focus at once. It gets none until it is turned on,
  not even from `LooksAt`.
- **A focus that is despawned is `Unfocused`** on the next step like any other. Its entity is gone
  when you read that.
- **An entity that is gone** can't press, use or be turned off: `InteractorMut` returns false.
- **An interactor that is despawned reports nothing.** Draw a highlight from `focused()` each frame
  rather than from messages, and it can't be left behind.
- **It runs in `FixedUpdate`:** first focus, then holds. Positions are those of that moment, also of
  what was spawned just before.

## Extending

- **A locked door:** leave it `enabled`, show "Locked", and decide when it is `Used`. Players would
  rather be told than ignored.
- **Something that only some can use:** check `message.interactor` when it is `Used`.

## Compatible Versions

| Bevy | `ouranos_interaction` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
