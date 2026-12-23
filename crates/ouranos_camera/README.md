# ouranos_camera

A camera that follows, stays inside the level and shakes when something hits. Each is a component on
the camera. Use one or all of them, in 2D or 3D, together with camera code of your own.

```rust
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_camera::{Camera2d, Camera3d};
use bevy_ecs::prelude::*;
use bevy_math::{Rect, Vec2, Vec3};
use bevy_transform::prelude::*;
use ouranos_camera::{
    CameraBounds, CameraFollow, CameraRigPlugin, CameraShake, LookAhead, ShakeStrength,
};

#[derive(Component)]
struct Player;

fn side_scroller(mut commands: Commands) {
    let player = commands.spawn((Player, Transform::default())).id();
    commands.spawn((
        Camera2d,
        CameraFollow {
            dead_zone: Vec3::new(16.0, 24.0, 0.0),
            look_ahead: Some(LookAhead {
                seconds: Vec3::new(0.3, 0.0, 0.0),
                speed: 120.0,
                half_life: 0.1,
            }),
            ..CameraFollow::new(player)
        },
        CameraBounds::new_2d(Rect::new(0.0, 0.0, 2000.0, 600.0)),
        CameraShake::new(Vec2::new(16.0, 12.0), 0.0),
    ));
}

fn from_above(mut commands: Commands) {
    let player = commands.spawn((Player, Transform::default())).id();
    let offset = Vec3::new(0.0, 8.0, 6.0);
    commands.spawn((
        Camera3d::default(),
        Transform::from_translation(offset).looking_at(Vec3::ZERO, Vec3::Y),
        CameraFollow { offset, ..CameraFollow::new(player) },
        CameraShake::new(Vec2::new(0.2, 0.15), 0.03),
    ));
}

fn player_is_hit(mut shakes: Query<&mut CameraShake>) {
    for mut shake in &mut shakes {
        shake.add_trauma(0.3);
    }
}

fn teleport(mut player: Single<&mut Transform, With<Player>>, mut follow: Single<&mut CameraFollow>) {
    player.translation.x = 1500.0;
    follow.snap = true;
}

fn less_shake_please(mut strength: ResMut<ShakeStrength>) {
    strength.0 = 0.5;
}

App::new().add_plugins(CameraRigPlugin).add_systems(Startup, side_scroller);
```

## Pieces

| Type | For |
|---|---|
| `CameraFollow` | Moves the camera after its `target`: `offset`, `half_life`, `dead_zone`, `look_ahead`, `snap`. A component. |
| `CameraBounds` | Keeps the view inside a box. A component. |
| `CameraShake` | Shakes the camera when you call `add_trauma`. A component. |
| `CameraPixelSnap` | Moves the camera in whole pixels, for pixel art. A component. |
| `ShakeStrength` | How strong all shakes are, for a setting of the player. A resource. |
| `CameraRigPlugin` | Moves the cameras in `PostUpdate`. |

There is one set of components for 2D and 3D. Distances are in world units, along the axes of the
world.

## Semantics

- **Order in a frame:** follow, bounds, shake. It comes after animations, and before the transforms
  are final. So move the target and the camera in `Update`, or before `CameraRigSystems`.
- **Smoothing:** the camera covers half of what is left every `half_life` seconds. It takes the same
  path at every frame rate, also after a target that moves. 0 locks it on.
- **It starts on its target.** Set `snap` when the target teleports, or the camera glides there.
  Give it another `target`, and it glides to that one.
- **Dead zone:** the target can move this far to either side before the camera follows.
- **Look-ahead:** the camera leads by so many `seconds` of the target's velocity. The lead changes
  by at most `speed` a second, so a dash or a jolt doesn't throw the view. With a `half_life` it
  starts and stops softly. At 0 it changes at exactly that speed, and then holds.
- **A target that is gone** leaves the camera where it is.
- **A `Camera2d` keeps its Z,** and only rolls when it shakes.
- **Bounds** hold the whole view of an orthographic camera, whatever its zoom. When the view is
  larger, it is centred. For a perspective camera they hold the camera itself.
- **A shake** is the trauma squared: half the trauma is a quarter of the shake. It is added last, so
  it can show a little of what is outside the bounds.
- **The `Transform` never has the shake in it** when your systems run. Change it or assign it
  outright: the shake is added for drawing and taken away again. The `GlobalTransform` is what was
  drawn, so that is the one for finding what is under the mouse.
- **`ShakeStrength`** counts for every camera, also one that you spawn later. At 0.5 a shake moves
  half as far for just as long. At 0 the camera doesn't move.
- **Paused time pauses the camera** in the middle of whatever it does. Only `snap` and the bounds
  still work.
- **Parents:** the target can have some, and is followed to where it is in the world. A camera can
  too, but they carry it along and turn it. Don't make it a child of its target.

## A target that moves in fixed steps

It stands still in some frames and moves in others. The camera moves in all of them, so the target
judders in the view.

- **Interpolate the target,** with `TransformInterpolation` from Avian or
  `bevy_transform_interpolation`. That happens before `Update`, so the camera follows what is drawn.
- **Teleport it in `Update`** and set `snap` in the same system. A teleport in a fixed step is
  interpolated as well, and the target flies there.
- **If you can't interpolate it,** lock the camera on: a `half_life` of 0 and no `look_ahead`. Then
  the camera only moves when its target does.

## Pixel art

Draw the world to a small image and enlarge that, as the `camera` demo does. The target and the
ground under it then lie at different fractions of a pixel. While the camera glides, they are
rounded to whole pixels at different moments, and the target wobbles on the ground.

- **`CameraPixelSnap(1.0)`** keeps the camera whole pixels from its target, so that both are rounded
  alike in every frame. It shakes in whole pixels too. The number is the size of a pixel in world
  units.
- **The smoothing doesn't notice.** The camera is never more than half a pixel from where it would
  be without it.
- **A steady look-ahead looks best:** a `half_life` of 0 and a `speed` of about 60. An eased one
  ends in single pixels that come slower and slower.

## Extending

- **Zoom:** change the `scale` of the projection. The bounds go along with it.
- **An intro or a rail:** remove `CameraFollow`, and move the camera yourself. Bounds and shake keep
  working. Insert the follow again with `snap: false`, and it glides back.
- **Something else to follow,** such as the middle of a group: an entity with only a `Transform`,
  that you move.

## Compatible Versions

| Bevy | `ouranos_camera` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
