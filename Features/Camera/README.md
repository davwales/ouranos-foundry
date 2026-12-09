# Camera

Follow, trauma shake and bounds for 2D and 3D cameras. Each piece is a plain node you add as a child of a `Camera2D` or `Camera3D`. None is a camera subclass, so they combine freely with each other and with your own camera code.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `CameraFollow2D` / `CameraFollow3D` | Node | Moves the camera after a target: `Target`, `Offset`, `Smoothing`, `DeadZone`, `LookAhead`, `LookAheadSmoothing`, `LookAheadSpeed`, and in 2D `PixelSnap`; `SetTarget`, `SnapToTarget`. |
| `CameraShake2D` / `CameraShake3D` | Node | Trauma-based shake: `Decay`, `MaxOffset`, `MaxRotation`, `Frequency`, `Seed`, and in 2D `PixelSnap`; `AddTrauma`, `Trauma`. |
| `CameraBounds2D` | Node | Sets the camera's limits from a `TileMap` (a `TileMapLayer`'s used area) or a `Bounds` rectangle; `SetTileMap`, `SetBounds`, `Apply`. |
| `CameraBounds3D` | Node | Keeps the camera's position inside a `Bounds` box; `SetBounds`. |
| `CameraPixelSnap` | enum | Whether a 2D node works in whole pixels: `FromViewport` (the default), `On`, `Off`. |
| `CameraMath` | static class | The engine-free arithmetic behind them: trauma decay, shake amount, smoothing weight, dead zone, view clamping, pixel snapping. |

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

With no configuration, a follow tracks the camera's parent from where the scene put the camera, a shake waits for `AddTrauma`, and bounds without a tile map or box limit nothing. A pixel-art game needs nothing more either: turn on the project setting `rendering/2d/snap/snap_2d_transforms_to_pixel` and the 2D follow and shake work in whole pixels (see Pixel art below).

## Semantics

- **Follow.** Each frame the camera covers part of the distance to the target plus `Offset`: half of it every `Smoothing` seconds, whatever the frame rate (0 locks it on). It starts on the target.
  - **Target.** Unset, the target is the camera's parent. In 2D `Offset` is then the camera's position relative to it. In 3D a zero `Offset` always means "the offset the camera has from its first target in the scene", so a camera placed above and behind a character stays there.
  - **The camera becomes top-level**, so it can live inside what it follows without being carried or turned by it. A follow only moves the camera. It never rotates it.
  - **Dead zone.** The target moves `DeadZone` pixels (2D) or metres (3D, world axes) from its resting place in the view along each axis before the camera follows.
  - **Look-ahead.** The camera leads the target by `LookAhead` seconds of its velocity. Velocity is measured from the target's movement, so any node works. In 2D it is set per axis: a side-scroller wants `(0.3, 0)`.
  - **How the lead moves.** By default it is eased, so that turning around pans the view: it covers half the way to where it should be every `LookAheadSmoothing` seconds (0.15). `LookAheadSpeed` caps how fast it moves, in pixels (2D) or metres (3D) a second, and 0 is no cap. A cap makes the lead shrug off a one-frame spike in velocity, such as a dash or a teleport. With `LookAheadSmoothing` at 0 the lead moves at exactly `LookAheadSpeed` and then holds: no slow tail when the target stops or turns.
  - **2D limits.** `CameraFollow2D` keeps the camera's position inside its limits (the built-in `Limit*`, which `CameraBounds2D` sets). The view therefore leaves an edge as soon as the target turns back. It updates in the camera's `ProcessCallback`. Leave the camera's own position smoothing and drag margins off.
- **Shake.** `AddTrauma` adds to a 0..1 trauma that falls by `Decay` per second. The shake is trauma squared, times `MaxOffset` and `MaxRotation`, driven by smooth noise seeded with `Seed`.
  - **It adds to the camera and takes the same amount back**: `Offset` and rotation in 2D, `HOffset`/`VOffset` and rotation in 3D. Your own offset, a follow or a mouse-look keep working during a shake, and the camera is back as it was when the trauma runs out. Code that assigns the camera's rotation outright every frame overwrites the shake's rotation.
  - **2D rotation** only shows when the camera's `IgnoreRotation` is off, and isn't applied otherwise.
  - **No trauma, no cost.** The node stops processing until the next `AddTrauma`.
- **Pixel art (2D).** With `snap_2d_transforms_to_pixel` on, Godot draws the camera and its target on whole pixels, each rounded by itself. While the camera keeps pace with the target at a fractional distance (smoothing, a look-ahead, a shake), the two round differently from frame to frame and the target flickers a pixel back and forth in the view.
  - **`PixelSnap`** on `CameraFollow2D` keeps a moving camera a whole number of pixels from its target, and on `CameraShake2D` shakes the offset in whole pixels (the rotation isn't snapped). The default, `FromViewport`, turns it on exactly when the camera's viewport snaps 2D transforms to pixels, so it follows the project setting. `On` and `Off` override that.
  - **The smoothing doesn't see the rounding.** The follow takes back what the snap added before it moves the camera again, so the camera is never more than half a pixel from where an unsnapped follow would have it, and still composes with other code that moves it. A camera at rest (the target is inside the dead zone, or the view is against a limit) stays where it is.
  - **A steady look-ahead suits it.** An eased lead ends in a run of single-pixel steps spaced further and further apart, which reads as stutter. Set `LookAheadSmoothing` to 0 and `LookAheadSpeed` to around 60, and the lead arrives in evenly spaced steps. `Smoothing` at 0 keeps the rest of the follow as crisp.
  - **It works in world units,** which are pixels at the usual pixel-art setup: a low base resolution, the `viewport` stretch mode and the camera's `Zoom` at 1.
  - **Move the camera when the target moves.** A character that moves in physics frames wants the camera's `ProcessCallback` on `Physics`. With `Idle`, the camera moves on rendered frames in which the target stood still, and above the physics rate the target judders in the view. That holds without pixel art too, but there every judder is a whole pixel.
- **Bounds.**
  - `CameraBounds2D` writes the camera's `Limit*` once, in `_Ready` and whenever you call `SetTileMap`, `SetBounds` or `Apply` (after painting or erasing tiles, or moving the layer). A tile map's bounds are the outer edges of its used cells in global pixels.
  - `CameraBounds3D` clamps the camera's global position every frame, after the other nodes that move it. Give an axis that shouldn't be limited a large size. A box with no volume limits nothing.

## Extending

- **Your own camera behaviour** (zoom to fit a group, a cutscene rail) is another child node that moves the camera. The shake composes with it, and `CameraMath` has the frame-rate-independent smoothing.
- **Shake from gameplay:** connect a signal to `AddTrauma`, e.g. a hurtbox's `HitReceived` or a health component's damage signal.
