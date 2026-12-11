# StatusEffects

Timed, ticking and stacking status effects: buffs, debuffs, damage or healing over time, crowd control, auras, or anything else your game needs. The engine handles only the bookkeeping: durations, ticks, stacks and lifecycle signals. It assumes nothing about what an effect does, so UI, VFX, audio and gameplay code can each react without knowing about each other.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `StatusEffectDefinition` | Resource | One effect: `Id`, `DisplayName`, `Description`, `Icon`, `DurationType`, `Duration`, `TickInterval`, `Stacking`, `MaxStacks`. Optional hooks: `OnApplied`, `OnRefreshed`, `OnTicked`, `OnRemoved`. |
| `StatusEffectComponent` | Node | The effects active on its owner: `ApplyEffect`, `RemoveEffect`, `ClearEffects`, `HasEffect`, `GetEffect`, `GetActiveEffects`, `Advance`. Runtime control: `SetStacks`, `AddStacks`, `SetRemainingTime`, `ExtendDuration`. Implements `ISaveable`. |
| `StatusEffectInstance` | Resource | One active effect: `Definition`, `Id`, `Source`, `Stacks`, `Duration`, `RemainingTime`, `IsTimed`, `IsActive`. Created by the component. |
| `StatusEffectBar` | HBoxContainer | Buff bar: an icon (or name), stack count, countdown and description tooltip per active effect. |

## Usage

1. Add a `StatusEffectComponent` to anything that can be affected, e.g. as a child of the player or an enemy.
2. Create a `StatusEffectDefinition` resource per effect (**New Resource → StatusEffectDefinition**) and give it a unique `Id`.
3. Apply it from gameplay code, and give it meaning by reacting to the signals:

```csharp
effects.ApplyEffect(poison, source: attacker);

effects.EffectTicked += effect =>
{
    if (effect.Id == "poison")
    {
        health.Damage(2f * effect.Stacks);
    }
};

var damage = effects.HasEffect("rage") ? baseDamage * 2 : baseDamage;
```

Change an active effect by id. Each call returns false when the effect isn't active:

```csharp
effects.ApplyEffect(stun, attacker, duration: 1.5 + rank * 0.5);   // this application only
effects.ApplyEffect(poison, attacker, stacks: 3);                  // three stacks at once
effects.AddStacks("shield", -1);          // consume one; the last one removes the effect
effects.SetStacks("combo", 5);
effects.ExtendDuration("haste", 3);       // negative shortens
effects.SetRemainingTime("burning", 1);   // 0 or less expires it
```

For a buff bar, add a `StatusEffectBar` and set its `Target` to the component, or call `MonitorStatusEffectComponent(component)`, which also sets `Target`. The bar reconnects to `Target` when it leaves and re-enters the tree.

From GDScript, connect to the same signals and call the same methods, e.g. `effects.ApplyEffect(poison, null, -1, 1)` (source, duration, stacks; a negative duration means the definition's). GDScript has to pass every argument, because C# default arguments aren't exposed to it.

## Semantics

- **One instance per `Id`** on a component. Applying an effect whose id is already active follows the *active* effect's `Stacking`:

  | `Stacking` | Re-applying… |
  |------------|--------------|
  | `Refresh` (default) | restarts the duration. |
  | `StackIntensity` | adds a stack (up to `MaxStacks`; 0 means no cap) and restarts the duration. At the cap it still restarts the duration. |
  | `StackDuration` | adds another `Duration` to `RemainingTime` (and to `Duration`). |
  | `Ignore` | changes nothing: no signal, and `ApplyEffect` returns null. |

  Every other re-application emits `EffectRefreshed` and updates `Source` to the latest applier.
- **`ApplyEffect(definition, source, duration, stacks)`:** `duration` replaces the definition's `Duration` for that application: the length of a new or restarted effect, or the time `StackDuration` adds. `stacks` is the count a new effect starts with and the number `StackIntensity` adds. Both are optional.
- **Runtime control:** `SetStacks` and `AddStacks` work whatever the stacking policy, cap at `MaxStacks` when it is set, leave the time alone, and remove the effect (`Removed`) at 0 stacks. `ExtendDuration` and `SetRemainingTime` apply to `Timed` effects only and expire the effect (`Expired`) when no time is left; `Duration` grows with them, so `RemainingTime / Duration` stays a 0–1 progress. Each change emits `EffectRefreshed` and calls `OnRefreshed`, like a re-application.
- **`DurationType`:** `Timed` effects expire after `Duration`. `Infinite` effects last until removed. `Instant` effects emit `EffectApplied` and then `EffectRemoved(Expired)` in the same call, never appear in `GetActiveEffects`, and don't touch an active effect with the same id.
- **Ticks:** with `TickInterval > 0`, the effect ticks every `TickInterval` from when it was first applied. Refreshing doesn't reset the tick phase, so re-applying can't skip or double a tick. A large delta fires every tick it covers, but never past the expiry. A tick that falls exactly on the expiry fires before the effect expires.
- **Timing:** `UpdateMode` picks what advances time: `Process` (default) or `Physics` delta, or `Manual`, where only your calls to `Advance(amount)` do. Use `Manual` for turn-based games: `Advance(1)` once per turn makes `Duration` and `TickInterval` count turns. Pausing the tree (or the component's `ProcessMode`) pauses its effects. A component with no active effect has its per-frame callbacks switched off.
- **Signals:** `EffectApplied(effect)`, `EffectRefreshed(effect)`, `EffectTicked(effect)`, `EffectRemoved(effect, reason)`. `reason` is `Expired` or `Removed` (`RemoveEffect`/`ClearEffects`). Every `EffectApplied` is eventually followed by exactly one `EffectRemoved`, unless the component is freed first.
- Signal handlers and hooks may apply or remove effects, including the one being processed. `GetActiveEffects` returns a snapshot in application order, so it's safe to remove effects while iterating it.
- `ApplyEffect` pushes an error and returns null for a null definition or an empty `Id`.
- **Saving:** the component is an `ISaveable`: add it to the `saveable` group and a Persistence `SaveManager` saves it, keyed by `SaveKey` or, when that is empty, its node path. Each active effect is saved as its definition (the resource's UID, so the `.tres` can be moved), stacks, time left and tick phase. `Load` removes the current effects and applies the saved ones through the usual hooks and signals, so a stat modifier added in `OnApplied` comes back; `Source` is null afterwards. For the same reason, keep one-off work (burst damage) in an `Instant` effect, which is never saved, rather than in the `OnApplied` of a timed one. Effects whose definition was built in code, or no longer exists, are skipped with a warning.

## Extending

- **Self-contained effects:** subclass `StatusEffectDefinition`, add your own exports and override the hooks. Each hook runs just before its signal and receives the component and the instance. A definition is shared by every target, so keep per-target state on the instance (e.g. `effect.SetMeta("modifier", …)`), not on the definition. The demo's `HealOverTimeEffect` is an example.
- **Categories** (debuffs, magic, poison) for cleanses or immunities: subclass the definition with the fields your game needs, then filter `GetActiveEffects()`.
- **Immunity and resistance:** subclass `StatusEffectComponent` and override `ApplyEffect`, returning null to block an effect or calling `base.ApplyEffect` otherwise.
- **Stat modifiers:** add the modifier in `OnApplied`/`EffectApplied` (scaled by `Stacks` if you like), update it in `OnRefreshed`, and remove it in `OnRemoved`/`EffectRemoved`.
- **Custom buff bar:** subclass `StatusEffectBar` and override `CreateEntry` and `UpdateEntry`, or build your own Control from the signals. `StatusEffectBar.FormatLabel(effect)` gives the default "x3 4.2" text. `UpdateEntry` runs every frame only while the bar shows an effect.
