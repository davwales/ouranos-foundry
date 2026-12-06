# Combat

Hitboxes and hurtboxes for 2D and 3D: the areas, team filtering, hit payload and invulnerability window that every action game otherwise writes again. A hitbox delivers hits and a hurtbox reports them. Neither knows what a hit means, so damage, knockback, effects and sounds stay in your game:

```csharp
hurtbox.HitReceived += hit => health.Damage(hit.Amount, hit.Source as Node);
```

## Pieces

| Type | Kind | Role |
|------|------|------|
| `Hitbox2D` / `Hitbox3D` | Area2D / Area3D | Hits every hurtbox it overlaps while active: `Team`, `Damage`, `DamageType`, `Source`, `StartActive`, `RehitInterval`; `Activate`, `Deactivate`, `TryHit`, `SetDamage`, `SetTeam`, `SetSource`. |
| `Hurtbox2D` / `Hurtbox3D` | Area2D / Area3D | Can be hit: `Team`, `InvulnerabilityDuration`; `ReceiveHit`, `StartInvulnerability`, `EndInvulnerability`, `SetTeam`. |
| `HitData` | Resource | One hit: `Amount`, `DamageType`, `Source`, `Hitbox`, `Hurtbox`. Created by the hitbox. |
| `HitTracker<T>` | class | Engine-free bookkeeping behind a hitbox: activation, duration and who can't be hit yet. |
| `InvulnerabilityWindow` | class | Engine-free bookkeeping behind a hurtbox's invulnerability. |
| `HitRules` | static class | The default team, self-hit and source rules, shared by both dimensions. |

## Usage

1. Give anything that can be hit a `Hurtbox2D`/`3D` with a collision shape, and connect `HitReceived` to whatever takes the damage (the line above).
2. Give anything that hits a `Hitbox2D`/`3D` with a collision shape. Set `Damage`, and the same `Team` on a character's hitboxes and hurtbox so allies don't hit each other.
3. Save each character (or projectile, or hazard) as its own scene. That is how a hitbox knows whose it is: see the self-hit rule below.

**Melee swing.** Untick `StartActive` and activate the hitbox for the length of the swing. It hits each target once per swing:

```csharp
sword.Activate(0.15);
```

**Projectile.** An always-active hitbox on a moving node, credited to whoever fired it:

```csharp
hitbox.SetSource(shooter);
hitbox.SetTeam("player");
hitbox.HitLanded += _ =>
{
    hitbox.Deactivate(); // or it also hits whatever else it overlaps this frame
    QueueFree();
};
```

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
    var from = ((Node2D)hit.Hitbox!).GlobalPosition;
    var direction = (hurtbox.GlobalPosition - from).Normalized();
    body.Velocity = direction * 300f;
};
```

**Hits without physics** (hitscan, scripted damage): call `hitbox.TryHit(hurtbox)` yourself. It applies the same rules and returns whether the hit landed.

From GDScript, connect to the same signals and call the same methods. GDScript has to pass every argument (`hitbox.Activate(0.0)`), because C# default arguments aren't exposed to it.

## Semantics

- **Teams.** A hit can land when the two teams differ or either is empty. An empty team is neutral: it hits, and is hit by, everyone.
- **No self-hits.** A hitbox never hits a hurtbox with the same `Owner`, or one whose `Owner` is the hit's `Source`. A node's `Owner` is the root of the scene it was saved in, so a character saved as its own scene can't hit itself, and a projectile can't hit the shooter set as its `Source`. Two things to know:
  - Hitboxes and hurtboxes built inline in *one* scene share an owner and never hit each other. Save them as separate scenes, or override `CanHit`.
  - Nodes created in code have no owner, so only the team rule applies to them.
- **`Source`** is who gets credit: the `Source` export if set, otherwise the hitbox's `Owner`, otherwise the hitbox itself. It can be freed by the time you read it later, so check `IsInstanceValid`.
- **Once per activation.** A hitbox hits each hurtbox once, until `Activate` starts a fresh swing. With `RehitInterval > 0` it hits a hurtbox again every that many seconds instead, timed per hurtbox. `Activate` on an active hitbox restarts it.
- **`TryHit` order:** active → not hit yet (or the rehit interval has passed) → `CanHit` → `CreateHit` → `Hurtbox.ReceiveHit` → recorded → `HitLanded`. `HitReceived` therefore fires before `HitLanded`, with the same `HitData`.
- **Rejected hits aren't recorded.** A hit the hurtbox refuses (invulnerable, blocked) doesn't use up the activation, so a hitbox that is still there lands as soon as the window ends.
- **Invulnerability.** While invulnerable, `ReceiveHit` returns false and emits nothing. Starting a window while one runs never shortens it and doesn't emit `InvulnerabilityStarted` again: every start is matched by exactly one `InvulnerabilityEnded`. `StartInvulnerability(0)` lasts until `EndInvulnerability()`.
- **Detection is polled every physics frame,** not driven by `area_entered`. That is what lets a hitbox hit something it was already overlapping when activated, re-hit on an interval, and land when a target's invulnerability ends. Durations, rehit intervals and invulnerability count physics time, and pause with the tree. An inactive hitbox and a vulnerable hurtbox don't process at all.
- **Fast or brief hitboxes.** Overlaps come from the physics engine, so a hitbox must overlap a hurtbox for a physics frame to hit it. Give very fast projectiles a longer shape, or use `TryHit` from a raycast.
- **Layers and masks** are left at Godot's defaults (layer 1, mask 1), so a pair works as soon as it is in the scene. In a real game, put hurtboxes on a dedicated layer and set the hitboxes' mask to it, so they ignore everything else.
- **`Monitoring`/`Monitorable`.** A hitbox only needs to monitor and a hurtbox only needs to be monitorable, so their constructors turn the other flag off (`Hitbox.Monitorable`, `Hurtbox.Monitoring`). The inspector doesn't run that constructor and still shows those two ticked; to really turn one on, set it from code, e.g. in a parent's `_Ready`. A hitbox whose `Monitoring` is off detects nothing, but `TryHit` still works.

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
- **Damage types and resistances:** `DamageType` is a free-form `StringName`. Look it up in your own table in the `HitReceived` handler or a `ReceiveHit` override.
- **Status effects, hit-stop, damage numbers:** react to `HitReceived` or `HitLanded`. The feature references no other feature, so the wiring is yours.
