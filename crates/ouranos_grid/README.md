# ouranos_grid

Walking from cell to cell, never two in one: for tactics, puzzles and roguelikes. The crate knows who
is in which cell, finds paths, and moves everyone along them. What the ground is like is up to the
game.

```rust
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_ecs::prelude::*;
use bevy_time::{Fixed, Time};
use bevy_transform::components::Transform;
use glam::{IVec2, ivec2}; // In a game, Bevy's prelude has these too.
use ouranos_grid::{GridMap, GridPlugin, Pathfinder, WalkMessage, WalkReport, Walker, WalkerMut};

/// `#` is a wall, and `~` is mud.
#[derive(Resource)]
struct Level(Vec<&'static str>);

impl GridMap for Level {
    fn cost(&self, cell: IVec2) -> Option<u32> {
        let row = self.0.get(usize::try_from(cell.y).ok()?)?;
        match row.as_bytes().get(usize::try_from(cell.x).ok()?)? {
            b'#' => None,
            b'~' => Some(3),
            _ => Some(1),
        }
    }
}

#[derive(Component)]
struct Hero;

#[derive(Component)]
struct Goblin;

fn setup(mut commands: Commands) {
    commands.insert_resource(Level(vec![
        ".....", //
        ".###.",
        ".~~~.",
    ]));
    // Where they start, and how many cells they walk per second.
    commands.spawn((Hero, Walker::new(ivec2(0, 0), 5.0), Transform::default()));
    commands.spawn((Goblin, Walker::new(ivec2(4, 2), 3.0), Transform::default()));
}

/// A goblin that stands still goes to the hero.
fn hunt(
    mut walkers: WalkerMut<Level>,
    goblins: Query<Entity, With<Goblin>>,
    hero: Single<Entity, With<Hero>>,
) {
    let Some(prey) = walkers.get(*hero).map(Walker::cell) else {
        return;
    };
    for goblin in &goblins {
        if walkers.get(goblin).is_some_and(|goblin| !goblin.is_walking()) {
            walkers.go_to(goblin, prey);
        }
    }
}

/// A goblin that is blocked by the hero is next to it.
fn bite(
    mut messages: MessageReader<WalkMessage>,
    walkers: WalkerMut<Level>,
    goblins: Query<(), With<Goblin>>,
    hero: Single<Entity, With<Hero>>,
) {
    for WalkMessage { entity, report } in messages.read() {
        if let WalkReport::Blocked(cell) = report
            && goblins.contains(*entity)
            && walkers.at(*cell) == Some(*hero)
        {
            println!("Ouch!");
        }
    }
}

fn draw(time: Res<Time<Fixed>>, mut walkers: Query<(&Walker, &mut Transform)>) {
    const CELL: f32 = 32.0;
    for (walker, mut transform) in &mut walkers {
        let at = walker.position_between(time.overstep_fraction()) * CELL;
        transform.translation = at.extend(0.0);
    }
}

fn main() {
    App::new()
        .add_plugins(GridPlugin::<Level>::new(Pathfinder::four_ways()))
        .add_systems(Startup, setup)
        .add_systems(Update, (hunt, bite, draw));
}
```

## Pieces

| Type | For |
|---|---|
| `Walker` | Which cell somebody is in, their path, and their speed. A component. |
| `GridMap` | Says where one can walk, and what it costs. A resource of the game implements it. |
| `WalkerMut` | Finds a path for a walker or all it can reach, and knows who is in a cell. A system parameter. |
| `WalkMessage` | What happened, to whom: `SetOff`, `Reached`, `Finished` or `Blocked`. |
| `Pathfinder` | Finds paths, in four ways or in eight. A resource, and plain Rust. |
| `GridPlugin` | Moves everyone in `FixedUpdate`, or in the schedule you name. |

- **A path of your own:** `walker.walk([ivec2(1, 0), ivec2(2, 0)])`, on the component or through
  `walkers.get_mut(entity)`. The steps needn't be neighbours: a knight's jump is one step too. Only
  the cells themselves have to be free, so a diagonal step of your own goes past the corner of a wall.
- **Where can it go this turn?** `walkers.reachable(entity, 6.0)` has every free cell that takes 6
  points or less, and the points each one takes. Mark those, and send the unit to the one that is
  clicked on with `go_to`: that takes just as many.
- **Something that is in the way,** such as a crate, a closed door or a shopkeeper, is a `Walker` that
  nobody sends anywhere. To push the crate, give it a path of one cell.
- **A new level:** insert its map in place of the old one, and `place` whoever comes along. Without a
  map everybody stands still.
- **A slower walk,** in mud or under a spell: `walker.set_speed(2.0)`. At 0 a walker stays where it is
  and keeps its path.

## Steering with keys

While a key is held, the next cell is always the path. Do that in `FixedUpdate`, before
`GridSystems`, and the steps join without a pause:

```rust
use bevy_ecs::prelude::*;
use glam::IVec2;
use ouranos_grid::Walker;

#[derive(Resource)]
struct Held(Option<IVec2>); // The way that the player's keys point, if any.

#[derive(Component)]
struct Hero;

fn steer(held: Res<Held>, mut hero: Single<&mut Walker, With<Hero>>) {
    match held.0 {
        Some(way) => {
            let next = hero.cell() + way;
            hero.walk([next]);
        }
        None => hero.stop(),
    }
}
```

This forgets a key that is tapped in the middle of a step. To walk that way after the step, call
`stop` only if the hero's cell has changed since the key went down.

## When somebody is in the way

A step takes its cell when it begins, and a walk that can't go on is over: it says `Blocked`, with the
cell. The walker stands in the middle of the last cell it reached, and what comes next is up to the
game. It can ask again at once, wait a little, go elsewhere, or attack who is there.

`go_to` looks for a path around everyone who is in the way at that moment. If there is none, it takes
the one it would have if nobody was there. So asking again leads around somebody who stands still, and
up to somebody who blocks the only door. Give two who meet in a corridor a moment before they ask
again, and not the same moment, or a new place to go.

## Semantics

- **A walker is in one cell.** From when it sets off, that is the cell it goes to, and the one it
  leaves is free.
- **Two never walk into one cell.** If both want it in the same step of time, one gets it, and it
  isn't said which. The other is blocked and can walk anywhere else.
- **Two can't change places,** nor can a ring of them move round.
- **A row sets off together:** who is behind can take the cell of who is in front in the same step of
  time, whoever comes first in Bevy.
- **`place` asks nobody.** Several can be placed in one cell. Each can walk out, and nobody walks in
  until all are gone.
- **Every step takes the same time,** also a diagonal one, or one to a cell far away.
- **A new path begins after the step that is under way.** `stop` ends that step too.
- **Reports:** `SetOff` when a step begins, and `Reached` when it ends. A walk that began ends once:
  with `Finished`, right after the last `Reached`, or with `Blocked`. A path to the cell it is in is
  no walk, and reports nothing.
- **Order in one step of time:** in the order it happened, walker by walker. A long step covers
  several cells. Those who wait for somebody else's cell come after them.
- **Costs** decide which path is found, not how fast it is walked. The pathfinder doesn't go
  diagonally past the corner of a cell where nobody can walk, or of one it goes around.
- **Points** are what `reachable` counts in. A straight step takes the cost of the cell it goes to, and
  a diagonal one 1.4 times that.
- **A path is fixed when it is found.** If a wall is built on it, the walker is blocked there. If a
  shorter way opens, it doesn't know.
- **No path:** `go_to` returns false and changes nothing. The pathfinder looks at 10,000 cells at
  most, unless you say otherwise with `most_cells`.
- **`Changed<Walker>`** is true when something is reported or a new path is given, not while somebody
  gets closer to a cell.
- **An entity that is gone** leaves its cell free. Its messages can still be read.

## Drawing it smoothly

`position()` is where somebody is, in cells: halfway from (3, 2) to (4, 2) it is (3.5, 2.0). It moves
on in `FixedUpdate`, which is not as often as a fast screen draws. `position_between` evens that out,
as `draw` above does. To pause, pause `Time<Virtual>`. If you keep `GridSystems` from running instead,
draw `position()` meanwhile.

With `.in_schedule(Update)` everybody moves once per frame, and `position()` is all you need.

## Saving

With the `serde` feature, `Walker` saves its cell, its path, its speed, and how far it is in a step.
Loading reports nothing.

## Without Bevy

`advance` lets time pass for everyone at once, and says who did what:

```rust
use glam::ivec2;
use ouranos_grid::{Pathfinder, WalkReport, Walker, advance};

let is_open = |cell: glam::IVec2| cell.y == 0 || cell.x == 2;
let cost = |cell| is_open(cell).then_some(1);

let mut cat = Walker::new(ivec2(0, 0), 4.0);
let mut dog = Walker::new(ivec2(3, 0), 4.0);
let path = Pathfinder::four_ways().find(cat.cell(), ivec2(2, 1), cost);
cat.walk(path.expect("the way is open"));
dog.walk([ivec2(2, 0), ivec2(1, 0)]);

let reports = advance([&mut cat, &mut dog], 0.25, is_open);
assert_eq!(reports.last(), Some(&(1, WalkReport::Reached(ivec2(2, 0)))));
let reports = advance([&mut cat, &mut dog], 0.25, is_open);
assert_eq!(
    reports,
    [(0, WalkReport::Blocked(ivec2(2, 0))), (1, WalkReport::Blocked(ivec2(1, 0)))],
);
```

## Extending

- **Going up to something:** `go_to` the cell it is in. The walker is blocked right in front of it.
- **How far a unit can go in a turn:** find the path, and walk only the part it has points for:
  `path.into_iter().take(points)`.
- **Several floors:** lay them side by side on one grid, far enough apart.
- **Footsteps, traps, a door that opens:** react to `Reached`.

## Compatible Versions

| Bevy | `ouranos_grid` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
