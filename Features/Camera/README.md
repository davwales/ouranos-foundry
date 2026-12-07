# Camera

Follow, trauma shake and bounds for 2D and 3D cameras. Each piece is a plain node you add as a child of a `Camera2D` or `Camera3D`. None is a camera subclass, so they combine freely with each other and with your own camera code.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `CameraFollow2D` / `CameraFollow3D` | Node | Moves the camera after a target: `Target`, `Offset`, `Smoothing`, `DeadZone`, `LookAhead`; `SetTarget`, `SnapToTarget`. |
| `CameraShake2D` / `CameraShake3D` | Node | Trauma-based shake: `Decay`, `MaxOffset`, `MaxRotation`, `Frequency`, `Seed`; `AddTrauma`, `Trauma`. |
| `CameraBounds2D` | Node | Sets the camera's limits from a `TileMap` (a `TileMapLayer`'s used area) or a `Bounds` rectangle; `SetTileMap`, `SetBounds`, `Apply`. |
| `CameraBounds3D` | Node | Keeps the camera's position inside a `Bounds` box; `SetBounds`. |
| `CameraMath` | static class | The engine-free arithmetic behind them: trauma decay, shake amount, smoothing weight, dead zone, view clamping. |

## Usage

Add the nodes you want under the camera. A side-scroller's player:

```
Player (CharacterBody2D)
└─ Camera2D
   ├─ CameraFollow2D     LookAhead = (0.3, 0)
   ├─ CameraShake2D
   └─ CameraBounds2D     TileMap = the level's ground layer
```

```csharp
shake.AddTrauma(0.3f);          // on a hit; a big explosion is 0.6 or more
follow.SnapToTarget();          // after a teleport
follow.SetTarget(boss);         // glide to something else
bounds.SetTileMap(nextLevel);   // a camera that outlives the level
```

With no configuration, a follow tracks the camera's parent from where the scene put the camera, a shake waits for `AddTrauma`, and bounds without a tile map or box limit nothing.

## Semantics

- **Follow.** Each frame the camera covers part of the distance to the target plus `Offset`: half of it every `Smoothing` seconds, whatever the frame rate (0 locks it on). It starts on the target.
  - **Target.** Unset, the target is the camera's parent. In 2D `Offset` is then the camera's position relative to it. In 3D a zero `Offset` always means "the offset the camera has from its first target in the scene", so a camera placed above and behind a character stays there.
  - **The camera becomes top-level**, so it can live inside what it follows without being carried or turned by it. A follow only moves the camera. It never rotates it.
  - **Dead zone.** The target moves `DeadZone` pixels (2D) or metres (3D, world axes) from its resting place in the view along each axis before the camera follows.
  - **Look-ahead.** The camera leads the target by `LookAhead` seconds of its velocity, eased so that turning around pans the view. Velocity is measured from the target's movement, so any node works. In 2D it is set per axis: a side-scroller wants `(0.3, 0)`.
  - **2D limits.** `CameraFollow2D` keeps the camera's position inside its limits (the built-in `Limit*`, which `CameraBounds2D` sets). The view therefore leaves an edge as soon as the target turns back. It updates in the camera's `ProcessCallback`. Leave the camera's own position smoothing and drag margins off.
- **Shake.** `AddTrauma` adds to a 0..1 trauma that falls by `Decay` per second. The shake is trauma squared, times `MaxOffset` and `MaxRotation`, driven by smooth noise seeded with `Seed`.
  - **It adds to the camera and takes the same amount back**: `Offset` and rotation in 2D, `HOffset`/`VOffset` and rotation in 3D. Your own offset, a follow or a mouse-look keep working during a shake, and the camera is back as it was when the trauma runs out. Code that assigns the camera's rotation outright every frame overwrites the shake's rotation.
  - **2D rotation** only shows when the camera's `IgnoreRotation` is off, and isn't applied otherwise.
  - **No trauma, no cost.** The node stops processing until the next `AddTrauma`.
- **Bounds.**
  - `CameraBounds2D` writes the camera's `Limit*` once, in `_Ready` and whenever you call `SetTileMap`, `SetBounds` or `Apply` (after painting or erasing tiles, or moving the layer). A tile map's bounds are the outer edges of its used cells in global pixels.
  - `CameraBounds3D` clamps the camera's global position every frame, after the other nodes that move it. Give an axis that shouldn't be limited a large size. A box with no volume limits nothing.

## Extending

- **Your own camera behaviour** (zoom to fit a group, a cutscene rail) is another child node that moves the camera. The shake composes with it, and `CameraMath` has the frame-rate-independent smoothing.
- **Shake from gameplay:** connect a signal to `AddTrauma`, e.g. a hurtbox's `HitReceived` or a health component's damage signal.
