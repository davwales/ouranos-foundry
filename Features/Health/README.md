# Health

A health component plus interchangeable UI monitors. The component knows nothing about UI. Monitors subscribe to its signals.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `HealthComponent` | Node | Health state: `Damage`, `Heal`, `Kill`, `Revive`, `SetHealth`, `ResetToFull`, `SetBaseMaxHealth`, `RefreshMaxHealth`, `SetInvulnerable`, `Serialize`/`Deserialize`. |
| `PlayerHealthBar` | Control | HUD bar with a lagging "catch-up" layer (`CatchUpDuration`, `CatchUpDelay`). |
| `HeartsContainer` | HBoxContainer | Zelda-style hearts: `HealthPointsPerHeart`, `HeartSize`, and a texture or colour for full, half and empty. |
| `FloatingHealthBar2D` / `FloatingHealthBar3D` | Node2D / Node3D | Over-head bars that show on damage for `DisplayDuration` and fade over `FadeDuration`. |
| `GroupedHealthManager` | Control | Party/boss list: one row per registered component (`RegisterComponent`, `UnregisterComponent`). A row is removed while its component or the manager is out of the tree and returns when both are back; freeing a component ends its registration. |
| `HealthMonitorConnection` | class (`Utils`) | The subscription bookkeeping the monitors share, for a UI of your own. |
| `HealthBars`, `RevealTimer`, `HeartState` | static class, class, enum | The built-in flat bar, the show-then-fade timing of the floating bars, and a heart's fill. |

## Usage

Assign a monitor's `Target` export in the inspector, or call `MonitorHealthComponent(component)` from a parent. `MonitorHealthComponent` also sets `Target`, and `MonitorHealthComponent(null)` stops monitoring. Monitors disconnect when they leave the tree and reconnect to `Target` when they come back, so pooling an enemy or reparenting a HUD keeps its bars live. A monitor at rest costs nothing per frame: the lagging layer and the fade process only while they move.

## Styling

Every monitor works with no setup, as flat bars and squares in the exported colours (`FillColor`, `BackgroundColor`, and `LagColor` on the player bar; `BarSize` for the size). For a game with its own art there are three steps up, each without giving up the monitor's logic:

1. **Hearts:** assign `FullTexture`, `HalfTexture` and `EmptyTexture`. Leave `HalfTexture` empty for whole hearts only. Spacing is the container's `separation` theme constant.
2. **Bars, bring your own:** add any `Range` as a child of a `PlayerHealthBar` or `FloatingHealthBar2D`, style it however you like (a themed `ProgressBar`, a `TextureProgressBar` with nine-patch art, a shader) and assign it to `Bar`. The monitor then builds nothing and only sets its `max_value` and `value`, in health points. `PlayerHealthBar.LagBar` is the same for the lagging layer, drawn behind `Bar`; leave it empty for none.
3. **Override the pieces:** `HeartsContainer.CreateHeart`/`UpdateHeart(heart, index, state)` and `GroupedHealthManager.CreateRow`/`UpdateRow` build and refresh one heart or row. A custom row that names its `Label` "Label" and its `Range` "Bar" is kept up to date by the default `UpdateRow`.

`FloatingHealthBar3D` is two unshaded quads, with no viewport per bar: `BarSize` is in pixels and `PixelSize` converts them to metres, as on a `Sprite3D`. `Billboard` turns it to the camera and `NoDepthTest` draws it over walls.

Behaviour worth knowing:

- **Hearts round up** to the next half heart, so a living entity never shows an empty row: 1 HP at 20 per heart is half a heart, 11 HP a full one.
- **Floating bars** are centred on their node, stay hidden until the target is hurt, and fade after `DisplayDuration`. Set it to 0 for bars that never fade and show whenever health is below the maximum. The countdown follows the node's processing, so it pauses with the game.
- **The lagging layer** waits `CatchUpDelay` after each hit, then empties at one full bar per `CatchUpDuration`. `CatchUpDuration = 0` turns it off.

## Semantics

- `IsDead` is derived from `CurrentHealth <= 0`. It is never stored.
- `StartingHealth = -1` means spawn at full health.
- `Damage(amount, source, damageType)` is a no-op when dead or invulnerable. `Heal(amount, source)` is a no-op when dead unless `AllowRevival` is set. Both return the **effective** amount applied, after the modify hooks and clamping. `source` (the attacker, effect or hazard; any `GodotObject`) and `damageType` (a Core `DamageTypeDefinition`, see `Core/README.md#damage-types`; null for untyped damage and for `Kill`) are optional. A source that was freed in the meantime reaches the signals as null. From GDScript pass every argument: `health.Damage(10.0, null, null)`.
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
- **Max health from stats:** assign a Core `StatBlock` to `Stats` (`MaxHealthStat` names the stat, `max_health` by default). The entity spawns at full stat-derived health and the component follows the stat as gear and effects change it; no code needed. Health above a lowered max is clamped at the end of the frame, so swapping one max-health item for another, or loading a save, doesn't cost health on the way. Without that stat in the block, an error is pushed and `BaseMaxHealth` is used.
- **Dynamic max health from anything else** (level scaling, a formula): set `MaxHealthProvider = () => ...`, then call `RefreshMaxHealth()` when the inputs change. Set it before the component is ready (e.g. in the parent's `_EnterTree`) for the entity to spawn at that max. It takes precedence over `Stats`.
- **Custom UI:** keep a `HealthMonitorConnection` in your own node. `Monitor(component, onHealthChanged, onHealthDecreased?)` reports `(current, max)` straight away and on every change to either, and `Disconnect()` (in `_ExitTree`) lets go:

  ```csharp
  private readonly HealthMonitorConnection _connection = new();

  public override void _Ready()
  {
      _connection.Monitor(Target, (current, max) => _label.Text = $"{current:0} / {max:0}");
  }

  public override void _ExitTree()
  {
      _connection.Disconnect();
  }
  ```
- **Saving:** `Serialize()` returns a Godot `Dictionary` (`current_health`, `max_health`), and `Deserialize(dict)` restores the health, emitting `HealthDepleted`/`HealthRestored` if that kills or revives. Data without `current_health` changes nothing. With `Stats` or a `MaxHealthProvider`, the loaded health isn't clamped, since the stats or whatever the provider reads may load later: the end of a frame in which the stat changed clamps it, and with a provider call `RefreshMaxHealth()` once its inputs have loaded. Both are virtual, so a subclass can save more. The component is an `ISaveable`: add it to the `saveable` group and a Persistence `SaveManager` saves it, keyed by `SaveKey` or, when that is empty, its node path.
