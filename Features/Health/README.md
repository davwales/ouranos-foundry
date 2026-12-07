# Health

A health component plus interchangeable UI monitors. The component knows nothing about UI. Monitors subscribe to its signals.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `HealthComponent` | Node | Health state: `Damage`, `Heal`, `Kill`, `Revive`, `SetHealth`, `ResetToFull`, `SetBaseMaxHealth`, `RefreshMaxHealth`, `SetInvulnerable`, `Serialize`/`Deserialize`. |
| `PlayerHealthBar` | Control | HUD bar with a lagging "catch-up" bar. |
| `HeartsContainer` | HBoxContainer | Zelda-style hearts (`HealthPointsPerHeart`, optional per-heart `HeartVisuals`). |
| `FloatingHealthBar2D` / `FloatingHealthBar3D` | Node2D / Node3D | Over-head bars that show on damage for `DisplayDuration`. |
| `GroupedHealthManager` | Control | Party/boss list: one row per registered component (`RegisterComponent`, `UnregisterComponent`). A row is removed while its component or the manager is out of the tree and returns when both are back; freeing a component ends its registration. |
| `HeartVisualDefinition` | record | Colours/textures for full, half and empty hearts. |

## Usage

Assign a monitor's `Target` export in the inspector, or call `MonitorHealthComponent(component)` from a parent. `MonitorHealthComponent` also sets `Target`, and `MonitorHealthComponent(null)` stops monitoring. Monitors disconnect when they leave the tree and reconnect to `Target` when they come back, so pooling an enemy or reparenting a HUD keeps its bars live; the shared `Utils/HealthMonitorConnection` handles the subscription bookkeeping.

## Semantics

- `IsDead` is derived from `CurrentHealth <= 0`. It is never stored.
- `StartingHealth = -1` means spawn at full health.
- `Damage(amount, source, damageType)` is a no-op when dead or invulnerable. `Heal(amount, source)` is a no-op when dead unless `AllowRevival` is set. Both return the **effective** amount applied, after the modify hooks and clamping. `source` (the attacker, effect or hazard; any `GodotObject`) and `damageType` (a Core `DamageTypeDefinition`, see `Core/README.md#damage-types`; null for untyped damage and for `Kill`) are optional. From GDScript pass every argument: `health.Damage(10.0, null, null)`.
- **Death is explicit.** `Kill(source)` removes all health whatever the invulnerability or armour. `Revive(health)` brings a dead entity back (full health by default) whatever `AllowRevival` says, and does nothing to the living. Leave `AllowRevival` off so a stray heal tick can't raise a corpse; turn it on only if any heal should revive.
- `SetHealth(value)` and `ResetToFull()` set health directly for respawns, pooled reuse and scripted moments. They skip invulnerability and the modify hooks and emit `HealthChanged` only, plus `HealthDepleted`/`HealthRestored` if the entity dies or comes back.
- Signals: `HealthChanged(current, max)`, `HealthIncreased(amount, current, source)`, `HealthDecreased(amount, current, source, damageType)`, `HealthDepleted`, `HealthRestored`, `MaxHealthChanged(max)`.
- `HealthDepleted` fires once per death, from the `Damage` or `Kill` call that brought health to 0. A `HealthDecreased` or `HealthChanged` handler may call `Damage` again (bleed on hit, an execute threshold) without the death being reported twice.

## Extending

- **Armour, resistances, shields:** subclass `HealthComponent` and override `ModifyDamage(amount, source, damageType)` to return the damage that gets through (0 or less negates it). `ModifyHeal(amount, source)` does the same for healing. `Kill`, `Revive` and `SetHealth` bypass both.

  ```csharp
  [GlobalClass]
  public partial class ArmouredHealth : HealthComponent
  {
      [Export]
      public float Armour { get; private set; } = 5f;

      [Export]
      public DamageTypeDefinition? Poison { get; private set; }

      protected override float ModifyDamage(
          float amount,
          GodotObject? source,
          DamageTypeDefinition? damageType
      )
      {
          // Poison ignores armour. To survive a lethal hit at 1 HP instead,
          // return Mathf.Min(amount, CurrentHealth - 1f).
          return damageType is not null && damageType == Poison ? amount : amount - Armour;
      }
  }
  ```
- **Dynamic max health** (buffs, level scaling): set `MaxHealthProvider = () => ...`, then call `RefreshMaxHealth()` when the inputs change.
- **Custom UI:** subscribe to the component's signals in your own Control. Use the existing monitors as reference.
- **Saving:** `Serialize()` returns a Godot `Dictionary` (`current_health`, `max_health`), and `Deserialize(dict)` restores the health, emitting `HealthDepleted`/`HealthRestored` if that kills or revives. Data without `current_health` changes nothing. With a `MaxHealthProvider`, the loaded health isn't clamped, since whatever the provider reads may load later: call `RefreshMaxHealth()` once it has. Both are virtual, so a subclass can save more. The component is an `ISaveable`: add it to the `saveable` group and a Persistence `SaveManager` saves it, keyed by `SaveKey` or, when that is empty, its node path.
