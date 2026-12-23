# Combat

Hitboxes, hurtboxes and projectiles for 2D and 3D: the areas, team filtering, hit payload, invulnerability window and projectile flight that every action game otherwise writes again. A hitbox delivers hits and a hurtbox reports them. Neither knows what a hit means, so damage, knockback, effects and sounds stay in your game:

```csharp
hurtbox.HitReceived += hit => health.Damage(hit.Amount, hit.Source as Node);
```

## Pieces

| Type | Kind | Role |
|------|------|------|
| `Hitbox2D` / `Hitbox3D` | Area2D / Area3D | Hits every hurtbox it overlaps while active: `Team`, `Damage`, `DamageType`, `Source`, `StartActive`, `RehitInterval`; `Activate`, `Deactivate`, `TryHit`, `SetDamage`, `SetTeam`, `SetSource`. |
| `Hurtbox2D` / `Hurtbox3D` | Area2D / Area3D | Can be hit: `Team`, `InvulnerabilityDuration`; `ReceiveHit`, `StartInvulnerability`, `EndInvulnerability`, `SetTeam`. |
| `Projectile2D` / `Projectile3D` | Node2D / Node3D | Flies a child hitbox: `Speed`, `MaxRange`, `Lifetime`, `Pierce`, `Gravity`, `WorldMask`, `FreeOnStop`; `Launch`; signals `Hit`, `Blocked`, `Expired`. |
| `HitData` | Resource | One hit: `Amount`, `DamageType`, `Source`, `Hitbox`, `Hurtbox`. Created by the hitbox. |
| `HitTracker<T>` | class | Engine-free bookkeeping behind a hitbox: activation, duration and who can't be hit yet. |
| `InvulnerabilityWindow` | class | Engine-free bookkeeping behind a hurtbox's invulnerability. |
| `ProjectileFlight` | class | Engine-free bookkeeping behind a projectile: range, lifetime and pierce count. |
| `HitRules` | static class | The default team, self-hit and source rules, shared by both dimensions. |

## Usage

1. Give anything that can be hit a `Hurtbox2D`/`3D` with a collision shape, and connect `HitReceived` to whatever takes the damage (the line above).
2. Give anything that hits a `Hitbox2D`/`3D` with a collision shape, somewhere under the same character node as its hurtbox. Set `Damage`, and the same `Team` on a character's hitboxes and hurtbox so allies don't hit each other.

**Melee swing.** Untick `StartActive` and activate the hitbox for the length of the swing. It hits each target once per swing:

```csharp
sword.Activate(0.15);
```

**Projectile.** Save a scene with a `Projectile2D`/`3D` root and a hitbox (with its collision shape) as a child, then add an instance to the level and launch it. The hits are credited to the shooter, who is neither hit nor in the way, and spare the shooter's team:

```csharp
var arrow = ArrowScene.Instantiate<Projectile2D>();
level.AddChild(arrow);
arrow.Launch(muzzle.GlobalPosition, aimDirection, shooter, "player");
```

It flies at `Speed`, facing where it goes (+X in 2D, -Z in 3D), and frees itself when it has hit `Pierce` hurtboxes (`Hit`), reaches a physics body on `WorldMask` (`Blocked`), or has flown `MaxRange` or for `Lifetime` seconds (`Expired`). Set `Gravity` for an arc. Damage and damage type stay on the hitbox.

**Area burst.** A large, inactive hitbox around the caster: `burst.Activate(0.1)`.

**Hazards and contact damage** (spikes, lava, a charging enemy). Leave the hitbox active and set `RehitInterval`, so whatever stays inside is hit again every that many seconds. Leave `Team` empty for a hazard that hurts everyone.

**Attacker-side reactions** (life steal, refunding a cost when a spell connects, hit-stop, sounds):

```csharp
hitbox.HitLanded += hit => health.Heal(hit.Amount * 0.2f);
```

**Invulnerability.** Set `InvulnerabilityDuration` on the hurtbox for a window after every hit, or open one yourself for a dodge roll or spawn protection. `InvulnerabilityStarted`/`InvulnerabilityEnded` are there to blink a sprite:

```csharp
hurtbox.StartInvulnerability(0.4); // or StartInvulnerability(0) … EndInvulnerability()
```

**Knockback.** Both areas are in the payload, typed `Node` so one handler serves 2D and 3D:

```csharp
hurtbox.HitReceived += hit =>
{
    if (hit.Hitbox is not Node2D attacker)
    {
        return;
    }

    var direction = (hurtbox.GlobalPosition - attacker.GlobalPosition).Normalized();
    body.Velocity = direction * 300f;
};
```

**Hits without physics** (hitscan, scripted damage): call `hitbox.TryHit(hurtbox)` yourself. It applies the same rules and returns whether the hit landed.

From GDScript, connect to the same signals and call the same methods. GDScript has to pass every argument (`hitbox.Activate(0.0)`), because C# default arguments aren't exposed to it.

## Semantics

- **Teams.** A hit can land when the two teams differ or either is empty. An empty team is neutral: it hits, and is hit by, everyone.
- **No self-hits.** A hitbox never hits a hurtbox that is its sibling or that belongs to one of its ancestors: one whose parent is also an ancestor of the hitbox. `Player/Sword` and `Player/Pivot/Sword` never hit `Player/Hurtbox`, whether the player is its own scene or drawn inline in the level, while `Level/Spikes` and `Level/Enemy/Sword` do. The one consequence: a loose hurtbox directly under a node (say the level root) counts as "self" for every hitbox nested anywhere in that node. Give such a hurtbox its own parent node, or override `CanHit`. A hitbox with a `Source` set (a projectile's shooter) also never hits a hurtbox anywhere under that node.
- **Everything else is decided by teams.** A hurtbox nested deeper than the hitbox's own ancestors (`Player/Shield/Hurtbox` against `Player/Sword`) is hit unless the teams match.
- **`Source`** is who gets credit for the hit: the `Source` export if set, otherwise the hitbox's `Owner` (the root of the scene it was saved in), otherwise the hitbox itself. It can be freed by the time you read it later, so check `IsInstanceValid`.
- **Once per activation.** A hitbox hits each hurtbox once, until `Activate` starts a fresh swing. With `RehitInterval > 0` it hits a hurtbox again every that many seconds instead, timed per hurtbox. `Activate` on an active hitbox restarts it.
- **`TryHit` order:** active → not hit yet (or the rehit interval has passed) → `CanHit` → `CreateHit` → `Hurtbox.ReceiveHit` → recorded → `HitLanded`. `HitReceived` therefore fires before `HitLanded`, with the same `HitData`.
- **Rejected hits aren't recorded.** A hit the hurtbox refuses (invulnerable, blocked) doesn't use up the activation, so a hitbox that is still there lands as soon as the window ends.
- **Invulnerability.** While invulnerable, `ReceiveHit` returns false and emits nothing. Starting a window while one runs never shortens it and doesn't emit `InvulnerabilityStarted` again: every start is matched by exactly one `InvulnerabilityEnded`. `StartInvulnerability(0)` lasts until `EndInvulnerability()`.
- **Detection is polled every physics frame,** not driven by `area_entered`. That is what lets a hitbox hit something it was already overlapping when activated, re-hit on an interval, and land when a target's invulnerability ends. Durations, rehit intervals and invulnerability count physics time, and pause with the tree. An inactive hitbox and a vulnerable hurtbox don't process at all. After `Activate` the first poll waits for the next physics step, so a weapon turned and activated in the same frame hits what is in front of it now, not what was before. The duration counts from that poll.
- **Fast or brief hitboxes.** Overlaps come from the physics engine, so a hitbox must overlap a hurtbox for a physics frame to hit it. A projectile doesn't have that limit.
- **Projectiles sweep.** Every physics frame a projectile casts its hitbox's first collision shape along the distance it is about to fly and deals with what is in the way in the order it is reached, through `TryHit`: however fast, it hits a thin hurtbox, stops at the hurtbox that uses up `Pierce` and never hits what is behind a wall. Hurtboxes are selected by the hitbox's collision mask, and walls are physics bodies (or tile and grid maps) on `WorldMask`.
- **A character isn't a wall to a projectile that can hit it.** With everything on the default layer an enemy's own body is on `WorldMask` too, so a `CharacterBody2D`/`3D` with a hurtbox on the hitbox's mask lets the projectile through to that hurtbox, however small it is. A shot that misses the hurtbox, or that it refuses (an ally, a dodge roll), flies on. For armour that does stop shots, add a separate body without a hurtbox under it. Any other body (a crate, a door) stays a wall: make its hurtbox at least as large as the body, or it is never reached.
- **A projectile that starts a frame inside a wall is blocked where it is,** before it moves: one launched with its shape in a wall (the shooter stands against it and the muzzle is inside), or whose last step ended flush against one. Hurtboxes it overlaps there are tried first, and the shooter's own body never counts.
- **A stopped projectile** has an inactive hitbox and doesn't process. With `FreeOnStop` unticked it stays where it stopped (an arrow in a wall) and can be launched again: `Launch` resets the range, lifetime, pierce count and who was already hit. A projectile taken from a Core `NodePool` (`pool.Get<Projectile2D>()`, see `Core/README.md#pooling`) goes back to its pool when it stops, instead of being freed. `IsFlying` is already false in the handler of the last `Hit`.
- **A projectile does nothing until `Launch`,** and must be in the tree when launched. A hurtbox that refuses a hit (invulnerable) doesn't use up `Pierce`.
- **Layers and masks** are left at Godot's defaults (layer 1, mask 1), so a pair works as soon as it is in the scene. In a real game, put hurtboxes on a dedicated layer and set the hitboxes' mask to it, so they ignore everything else.
- **`Monitoring`/`Monitorable`** are left alone too. A hitbox needs `Monitoring` and a hurtbox needs `Monitorable`, both on by default. Unticking the other one (`Monitorable` on hitboxes, `Monitoring` on hurtboxes) is a small optimisation. A hitbox whose `Monitoring` is off detects nothing, but `TryHit` still works.

## Extending

- **Who can be hit:** override `Hitbox.CanHit(hurtbox)`. Return `true` for friendly fire, or add a line-of-sight or immunity check to `base.CanHit(hurtbox)`. `HitRules` has the default rules if you want to recombine them.
- **What a hit carries:** override `Hitbox.CreateHit(hurtbox)` for crits, stat-scaled damage or distance falloff. Change `Amount` on the hit `base.CreateHit` returns, or return your own `HitData` subclass with extra fields.

  ```csharp
  protected override HitData CreateHit(Hurtbox2D hurtbox)
  {
      var hit = base.CreateHit(hurtbox);
      hit.Amount *= IsCritical() ? 2f : 1f;
      return hit;
  }
  ```
- **Blocking, parrying, armour:** override `Hurtbox.ReceiveHit(hit)`. Return false to refuse the hit, or scale it and pass it on:

  ```csharp
  public override bool ReceiveHit(HitData hit)
  {
      if (IsParrying)
      {
          return false;
      }

      hit.Amount *= 0.5f;
      return base.ReceiveHit(hit);
  }
  ```
- **Damage types and resistances:** `DamageType` is a Core `DamageTypeDefinition` resource you create per type (null: untyped). Compare it by reference in the `HitReceived` handler or a `ReceiveHit` override (see `Core/README.md#damage-types`).
- **Status effects, hit-stop, damage numbers:** react to `HitReceived` or `HitLanded`. The feature references no other feature, so the wiring is yours.
