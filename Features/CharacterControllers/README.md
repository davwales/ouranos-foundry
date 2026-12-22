# CharacterControllers

A 2D character body whose movement style is a swappable child node, and an input component that isn't tied to any of them. The same character can walk top-down, drift, step along a grid, ride a rail or run and jump, and switch between those at runtime. Players, AI and cutscenes all drive it the same way.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `CharacterController2D` | CharacterBody2D | The character. Runs one profile at a time: `SetMovementProfile`, `SetMoveDirection`, `MoveTo`, `Stop`, `Jump`, `LockInput`, `ApplyExternalForce`, `ActualVelocity`. |
| `InputHandlerComponent` | Node | The player's intent: Input Map actions to a direction and a jump, the mouse to a world-space target. `Read`, `SetTarget`. |
| `MovementProfile2D` | Node (abstract) | One movement style: `Enter`, `Exit`, `Move`, `ExternalForceScale`, `HasArrived`. |
| `VectorMovement2D` | profile | Direction × speed, with optional acceleration and deceleration. |
| `KineticMovement2D` | profile | Thrust, mass and friction: momentum that drifts. |
| `GridMovement2D` | profile | Tile to tile, smoothly interpolated, blocked by collision, with optional `AStarGrid2D` pathing. |
| `RailMovement2D` | profile | Follows a `Path2D`; input leans across the track. |
| `PlatformerMovement2D` | profile | Side-view run and jump: variable jump height, coyote time, jump buffering, air jumps. |
| `MovementInput` | record struct | One tick of intent: `Direction`, `Target`, `JumpPressed`, `JumpHeld`. |

## Usage

Make a `CharacterController2D` the root of your character and give it a collision shape:

```
Player (CharacterController2D)
├── CollisionShape2D
├── InputHandlerComponent      players only
├── VectorMovement2D           the first profile is the starting one
└── PlatformerMovement2D       any others to switch to
```

That is all a player needs: the defaults read Godot's built-in `ui_*` actions (arrow keys, d-pad, left stick, and `ui_accept` to jump), and holding the left mouse button walks to the cursor. With no profile at all, the controller creates a `VectorMovement2D`. Set the `Profile` and `InputHandler` exports to choose something other than the first child.

**NPCs** have no `InputHandlerComponent`, so they never react to the player's keys. Move them by code:

```csharp
npc.MoveTo(door.GlobalPosition);          // until reached: emits TargetReached
npc.SetMoveDirection(Vector2.Left);       // until changed
npc.Jump();                               // like a jump press, on the next tick
npc.Stop();                               // clears the target and the direction
```

The latest of `MoveTo` and `SetMoveDirection` wins. The same calls work on a player: input overrides them while the player steers, and steering cancels a `MoveTo`, so the keyboard always beats click-to-move.

**Switching profiles** keeps the body's velocity:

```csharp
player.SetMovementProfile(swimming);
player.MovementProfileChanged += (previous, current) => hud.ShowControls(current);
```

**Knockback, explosions, wind:** `ApplyExternalForce` adds a velocity in px/s that moves the body on top of whatever the profile does, and dies away by `ExternalDrag`. Call it once for a kick, or every physics frame for a continuous push.

```csharp
player.ApplyExternalForce(hitDirection * 500f);
```

**Cutscenes and stuns:** `LockInput(true)` silences the input handler only, so `MoveTo` and `SetMoveDirection` still work.

**Animation and facing** should hang off `VelocityChanged(velocity)`. It reports `ActualVelocity`, the distance the body really moved per second, which is the same for every profile. `CharacterBody2D.Velocity` is only what the `MoveAndSlide` profiles steer with: it stays zero on a grid or a rail, and non-zero while pushing against a wall.

From GDScript, call the same methods and connect to the same signals. `MovementInput` and overriding `Read` or `Move` are C#-only.

## Semantics

### Controller

- Each physics tick: read the input handler (unless locked), merge it with the scripted intent, call the profile's `Move`, apply the external velocity, check for arrival, then measure `ActualVelocity`.
- The handler's direction wins over `SetMoveDirection` while it is non-zero. A target from the handler becomes the `MoveTarget`.
- `MoveTarget` lasts until it is reached, replaced, `Stop()`ped or cancelled by steering. Being blocked doesn't cancel it: call `Stop()` to give up.
- `SetMovementProfile` returns false for null (with an error) and for the current profile. Otherwise the old profile's `Exit` runs, then the new one's `Enter`, then `MovementProfileChanged(previous, current)`. A switch requested from inside `Enter` or `Exit` is queued until the running one completes. The starting profile emits the signal too, with a null `previous`.
- `ApplyExternalForce` is scaled by the active profile's `ExternalForceScale`: 1 by default, `1 / Mass` for kinetic movement, 0 for grid and rail, which ignore forces. The external velocity is moved separately from the profile's own motion and slides along what it hits.

### InputHandlerComponent

- `Direction` comes from `Input.GetVector`, so it is circular and at most one unit long. `Deadzone` is passed through; negative uses the actions' own.
- `Target` is set only on ticks where the player asks for a destination: on a click of `TargetButton`, and for as long as it stays held, so dragging keeps following the cursor. Clicks are taken from unhandled input, so clicking on UI doesn't move the character. `TargetButton = None` turns the mouse off.
- `SetTarget(worldPosition)` reports a target on the next read, for a gamepad-driven cursor or touch.
- While the player types in a text field (a debug console, a chat box, a name entry), the direction and jump read as nothing, because polled actions see every held key and typing `d` would otherwise walk the character. Mouse targets still work. `IgnoreActionsWhileTyping = false` turns this off. Game code that polls `Input` itself can make the same check with `TextInputFocus.IsTyping(this)` ([Core](../../Core/README.md#text-input-focus)).
- An empty action name disables that input, e.g. `JumpAction = ""` when the game decides jumps itself. A name that isn't in the Input Map warns once and is ignored.

### VectorMovement2D

`Speed` × direction through `MoveAndSlide`. `Acceleration` and `Deceleration` (px/s²) smooth starting and stopping; 0 is instant. Without a direction it heads for the target, slowing for the last step instead of overshooting.

### KineticMovement2D

Input applies `Thrust / Mass` as acceleration, and the velocity persists between ticks. `Friction` is the fraction of velocity lost per second, applied independently of the frame rate; 0 never slows down. `MaxSpeed` caps the speed (0 is unlimited). Hitting a wall loses the velocity into it. A body with momentum overshoots a `MoveTo` target and comes back, so give it some `Friction` or a larger `ArrivalDistance`.

### GridMovement2D

- Characters stand on cell centres. `Origin` is the world position of the top-left corner of cell (0, 0). `Enter` snaps the body to the centre of the cell it is in, and so does the next tick after you set the body's position yourself (a spawn, a door, a respawn), dropping the step it was taking. A `MoveTo` goes on from there.
- A step starts only from a cell centre and always finishes. Held input chains steps without a hitch. `Speed` is in cells per second.
- Without `AllowDiagonal` the dominant axis of the input wins. With it there are eight directions, and a diagonal step takes as long as an orthogonal one.
- **Collision needs no setup:** before each step the body's own collision shape is tested against the next cell (`TestMove`), so `TileMapLayer` collision and static bodies block it. A blocked step doesn't start. Make the shape a little smaller than a cell.
- **Targets** walk the straight line to the target's cell and stop at the first blocked step. Give the profile your own `AStarGrid2D` to route around obstacles instead. Its cell coordinates must be the profile's:

  ```csharp
  var pathfinder = new AStarGrid2D
  {
      Region = walls.GetUsedRect(),
      DiagonalMode = AStarGrid2D.DiagonalModeEnum.Never,
  };
  pathfinder.Update();
  foreach (var cell in walls.GetUsedCells())
  {
      pathfinder.SetPointSolid(cell);
  }

  grid.SetPathfinder(pathfinder);
  ```

  Either way every step is still collision-tested, and without `AllowDiagonal` a diagonal step of the route is taken as a horizontal step and then a vertical one. The route is planned when the target moves to another cell, not every tick. A target is reached when the body stands on its cell.
- `CurrentCell`, `IsMoving`, `WorldToCell`, `CellToWorld` (the centre). `CellReached(cell)` fires on every arrival: count turns, roll encounters or spring traps from it.

### RailMovement2D

- `Enter` puts the body on the point of `Path` closest to it. Without a path it warns and doesn't move.
- `Speed` travels along the path by itself. `InputSpeed` adds the part of the input that points along the track, backwards if against it, so `Speed = 0` leaves the travel to the player.
- The part of the input that points across the track moves the body sideways at `LateralSpeed`, up to `MaxOffset` on either side. Pushing toward a side moves to that side whatever the track's heading. `MaxOffset = 0` pins the body to the track.
- `Progress` is the distance along the path, and `SetProgress` jumps to one. With `Loop` it wraps around; otherwise the body stops at the end and `PathCompleted` fires once.
- The position is set directly, so nothing collides with the body on the rail, and targets are ignored.

### PlatformerMovement2D

- Only the horizontal part of the input steers. `Acceleration` and `Deceleration` are multiplied by `AirControl` in the air. A target is reached when the body is level with it horizontally.
- `Gravity = 0` uses the project's default 2D gravity. It is multiplied by `FallGravityScale` on the way down, up to `MaxFallSpeed`.
- A jump press jumps when `CanJump`: on the floor, within `CoyoteTime` of walking off a ledge, or in the air with `AirJumpsLeft` (`AirJumps = 1` is a double jump; they come back on landing). A press that can't jump yet is remembered for `JumpBufferTime`.
- The jump velocity is derived from `JumpHeight` and gravity. Releasing jump while rising multiplies the upward velocity by `JumpCutoff`, once, so a tap is a short hop; `JumpCutoff = 1` always jumps the full height. A jump that was never held (`CharacterController2D.Jump()`, a buffered tap) isn't cut.
- `Jumped(inAir)` and `Landed()` are there for sounds and dust.
- **Own your jump rules.** `Jump(strength)` on the profile jumps immediately, whatever the state, to `JumpHeight × strength`, and doesn't use up an air jump. That covers a charged jump (`platformer.Jump(1f + charge)`), a bounce pad, or a double jump that has a cost. Leave `AirJumps` at 0 and let your own ability or stamina check decide:

  ```csharp
  if (jumpPressed && !platformer.CanJump && stamina.TrySpend(20))
  {
      platformer.Jump();
  }
  ```

## Extending

- **Custom movement:** subclass `MovementProfile2D`, add it as a child and switch to it. `Move` runs once per physics tick and moves the body itself. A dash that hands control back when it ends:

  ```csharp
  [GlobalClass]
  public partial class DashMovement2D : MovementProfile2D
  {
      [Export] public float Speed { get; private set; } = 900f;
      [Export] public double Duration { get; private set; } = 0.15;
      [Export] public MovementProfile2D? Next { get; private set; }

      private double _timeLeft;

      public override void Enter(CharacterController2D body)
      {
          _timeLeft = Duration;
          var direction = body.ActualVelocity.Normalized();
          body.Velocity = (direction == Vector2.Zero ? Vector2.Right : direction) * Speed;
      }

      public override void Move(CharacterController2D body, MovementInput input, double delta)
      {
          body.MoveAndSlide();
          _timeLeft -= delta;
          if (_timeLeft <= 0)
          {
              body.SetMovementProfile(Next);
          }
      }
  }
  ```

  Override `ExternalForceScale` to resist or ignore knockback, and `HasArrived` if reaching a target means something other than being within `ArrivalDistance`. The protected `ResolveDirection(body, input)` gives the direction to steer in: the input's, or toward the target.
- **Custom input:** subclass `InputHandlerComponent` and override `Read` for AI, replays or networked input. Whatever it returns is treated exactly like a player's input.
- **Per-profile abilities** (wall jumps, ladders, one-way platforms) are game code: react to the profile's signals, or subclass the profile.
