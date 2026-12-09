# Abilities

Cooldowns, charges, costs and hold-to-charge activations for anything a character, building or player can trigger: spells, skills, attacks, item uses, a paid double jump, a clicker upgrade. The engine handles only the bookkeeping: which abilities are held, whether one can activate, charges, recharge timers and lifecycle signals. It assumes nothing about what an ability does or which pool pays for it, so gameplay, UI, VFX and audio can each react without knowing about each other.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `AbilityDefinition` | Resource | One ability: `Id`, `DisplayName`, `Description`, `Icon`, `Cost`, `CostType`, `Cooldown`, `MaxCharges`, `SlotKind`, and for held abilities `MinChargeTime`, `MaxChargeTime`, `CostMode`. Optional hook: `OnActivated`. |
| `AbilityComponent` | Node | The abilities of its owner: `Grant`, `Revoke`, `HasAbility`, `GetAbility`, `GetAbilities`, `CanActivate`, `Activate`, `BeginCharge`, `ReleaseCharge`, `CancelCharge`, `ResetCooldown`, `ResetCooldowns`, `SetEnabled`, `Advance`. Cost wiring: `CostCheck`, `CostPayer`. Checks from other nodes: `UseChecks`. |
| `AbilityInstance` | Resource | One held ability: `Definition`, `Id`, `Charges`, `MaxCharges`, `CooldownRemaining`, `CooldownDuration`, `CooldownProgress`, `IsReady`, `IsCharging`, `ChargeTime`, `Charge`. Created by the component. |
| `AbilityLoadout` | Node | The abilities a component has equipped, in a fixed set of slots: `Equip`, `Unequip`, `Swap`, `CanEquip`, `GetSlot`, `GetSlots`, `IsEquipped`, `ActivateSlot`. Saves with `ISaveable`. |
| `AbilitySlotDefinition` | Resource | One slot of a loadout: `Id` and the `Kind` of ability it takes. |
| `AbilityBar` | HBoxContainer | Ability bar: a button per ability, or per loadout slot, with its icon (or name), cooldown sweep, countdown, charge count, tooltip and, while held, how far it's charged. |
| `Cooldown` | Node | A standalone cooldown with charges for anything that isn't an ability: `Start`, `Reset`, `SetPaused`, `Advance`, `IsReady`, `Charges`, `Remaining`, `Progress`. |
| `CooldownTracker` | C# class | The engine-free charge and recharge logic behind both, for use in plain C# code. |
| `ChargeTracker` | C# class | The engine-free hold logic behind a charged ability: `Begin`, `Advance`, `Release`, `Reset`, `Time`, `Charge`. |
| `Loadout` | C# class | The engine-free slot logic behind a loadout: named slots that each hold one id. |
| `ChargeCostMode` | Enum | How a held ability pays its `Cost`: `Fixed`, `Scaled`, `Drained`. |
| `AbilityFailureReason` | Enum | Why an activation failed: `Blocked`, `OnCooldown`, `CannotPay`. |

## Usage

1. Add an `AbilityComponent` to anything that has abilities, e.g. as a child of the player or an enemy.
2. Create an `AbilityDefinition` resource per ability (**New Resource → AbilityDefinition**), give it a unique `Id`, and list it in the component's `Abilities`, or call `Grant(definition)` at runtime.
3. Activate it from input, AI or UI, and give it meaning by reacting to the signal:

```csharp
if (Input.IsActionJustPressed("cast_fireball"))
{
    abilities.Activate("fireball");
}

abilities.AbilityActivated += ability =>
{
    if (ability.Id == "fireball")
    {
        SpawnFireball();
    }
};
```

`Activate` returns whether the ability went through, so a one-off needs no signal at all: `if (abilities.Activate("double_jump")) { Jump(); }`.

For an ability bar, add an `AbilityBar` and set its `Target` to the component, or call `MonitorAbilityComponent(component)`, which also sets `Target`. Its buttons activate their ability when pressed and are disabled while `CanActivate` is false. Set `Clickable` to false for a display-only bar. The bar reconnects to `Target` when it leaves and re-enters the tree.

### Costs

The component never touches a pool. Tell it whether a cost can be paid and how to pay it, and decide which pool by `CostType`:

```csharp
abilities.CostCheck = (ability, cost) => mana >= cost;
abilities.CostPayer = (ability, cost) => mana -= cost;
```

Several pools, one of them the caster's own health:

```csharp
abilities.CostCheck = (ability, cost) =>
    ability.Definition.CostType == "health" ? health.CurrentHealth > cost : mana >= cost;

abilities.CostPayer = (ability, cost) =>
{
    if (ability.Definition.CostType == "health")
    {
        health.Damage(cost);
    }
    else
    {
        mana -= cost;
    }
};
```

Without a `CostCheck` every cost is affordable, and without a `CostPayer` nothing is deducted.

### Charged and held abilities

For a charged jump, a drawn bow or a channelled beam, give the definition a `MaxChargeTime` and hold it instead of activating it:

```csharp
if (Input.IsActionJustPressed("jump"))
{
    abilities.BeginCharge("jump");
}

if (Input.IsActionJustReleased("jump"))
{
    abilities.ReleaseCharge("jump");
}

abilities.AbilityActivated += ability =>
{
    if (ability.Id == "jump")
    {
        Jump(MaxJumpHeight * ability.Charge);
    }
};
```

`ability.Charge` grows from 0 to 1 over `MaxChargeTime` (`ability.ChargeTime` is the time held) and is still set while `OnActivated` and `AbilityActivated` run. `CostMode` picks how `Cost` is paid:

| `CostMode` | Paid |
|------------|------|
| `Fixed` (default) | `Cost` on release, whatever the charge. |
| `Scaled` | `Cost` × `Charge` on release. The charge stops growing at what the pool can pay. |
| `Drained` | `Cost` per second while held, nothing on release. Released automatically when it can no longer be paid. |

For a beam, use `Drained` with no `MaxChargeTime` and apply its effect while `ability.IsCharging`. An `AbilityBar` button holds a charged ability for as long as it's pressed.

### Loadouts

For a character that knows more abilities than it can use at once (an action bar, a four-button loadout, a passive slot), add an `AbilityLoadout` beside the component, set its `Target` to the component and give it an `AbilitySlotDefinition` per slot. Activate by slot instead of by id:

```csharp
if (Input.IsActionJustPressed("ability_1"))
{
    loadout.ActivateSlot("slot_1");
}

loadout.Equip("slot_1", "fireball");    // from a loadout screen
loadout.Swap("slot_1", "slot_2");       // dragging one button onto another
loadout.SlotChanged += (slot, ability) => RefreshSlot(slot, ability);
```

`GetSlot(slot)` returns the ability in a slot, for holding it (`abilities.BeginCharge(ability.Id)`) or drawing it. To show the slots, set an `AbilityBar`'s `Loadout` instead of its `Target`, or call `MonitorLoadout(loadout)`: it has a button per slot, in order, and a disabled one for each empty slot.

By default the loadout fills itself: every ability the component holds or is granted takes the first free slot that accepts it, so the slots work as buttons with no code. Turn `AutoEquip` off when the player chooses what to equip.

A slot with a `Kind` takes only abilities whose `SlotKind` is the same, e.g. a "passive" slot; a slot without one takes anything.

### Standalone cooldowns

Use a `Cooldown` node for a timer that isn't an ability, such as a weapon's fire rate:

```csharp
if (Input.IsActionPressed("fire") && fireRate.Start())
{
    Shoot();
}
```

`Start` returns false while there is no charge. To show it, bind its `Progress` to a `ProgressBar` whose `MaxValue` is 1:

```csharp
public override void _Process(double delta)
{
    bar.Value = cooldown.Progress;
}
```

For something that repeats on its own, start it again from `BecameReady`.

### GDScript

Connect to the same signals and call the same methods. The cost delegates and the virtual hooks are C# only, so check your pool before calling `Activate` and deduct on `AbilityActivated`:

```gdscript
func cast(id: StringName) -> void:
	var ability = abilities.GetAbility(id)
	if ability and mana >= ability.Definition.Cost:
		abilities.Activate(id)

func _on_ability_activated(ability) -> void:
	mana -= ability.Definition.Cost
```

## Semantics

- **One instance per `Id`** on a component. `Grant` adds the ability with every charge available and emits `AbilityGranted`. Granting an id that is already held returns the existing instance and emits nothing. `Grant` pushes an error and returns null for a null definition or an empty `Id`. `Revoke` forgets the ability's cooldown: granting it again starts full.
- **Activation:** `Activate(id)` checks, in order:

  | Check | Failure reason |
  |-------|----------------|
  | The component is enabled (`SetEnabled`), and `CanUse` and every `UseChecks` subscriber allow it | `Blocked` |
  | The ability has a charge | `OnCooldown` |
  | The cost can be paid (`CostCheck`) | `CannotPay` |

  The first failing check emits `ActivationFailed(ability, reason)` and `Activate` returns false, with nothing paid or used. Otherwise it pays the cost, uses a charge, calls the definition's `OnActivated`, emits `AbilityActivated(ability)` and returns true. An unknown id pushes a warning and returns false without a signal.
- **Holding:** `BeginCharge(id)` runs the activation checks (with the cost at the starting charge, so a `Scaled` or `Drained` ability starts for free) and, if they pass, starts the hold and emits `ChargeStarted(ability)`; otherwise it emits `ActivationFailed`. Nothing is paid or used yet. `ReleaseCharge(id)` ends the hold and activates exactly as `Activate` does, checks included, at the charge reached. A hold shorter than `MinChargeTime` emits `ChargeCancelled(ability)` instead, as do `CancelCharge(id)` and revoking the ability. The hold advances with the cooldowns (`UpdateMode`), and `ChargeTime` stops at `MaxChargeTime`. With a `MaxChargeTime` of 0 the hold has no limit and `Charge` is always 1.
- **`Activate` on a charged ability** skips the hold: it activates at the current charge, which is 0 unless it's being held, and a `Drained` ability pays nothing.
- **`CanActivate(id)`** runs the same checks without changing or emitting anything, so it's safe every frame: for greying out buttons or for AI. It's false for an unknown id.
- **Costs:** a cost of 0 or less is free and skips the cost check and payment altogether. The cost is read once per activation, so the amount checked is the amount paid. `GetCost` receives the charge: `Scaled` multiplies by it, and for `Drained` the result is the cost per second, checked and paid on every step of the hold.
- **Charges and cooldowns:** an ability holds up to `MaxCharges` charges and starts full. Activating uses one. Charges recharge one at a time, each taking `Cooldown`: the recharge starts when the first charge is used, using more charges doesn't restart it, and when a charge comes back the next recharge starts straight away until the ability is full. A large delta restores every charge it covers and carries the remainder into the next recharge. `CooldownRemaining` and `CooldownProgress` (0 to 1) describe the recharge in progress, and are 0 and 1 when full.
- **No cooldown:** with a `Cooldown` of 0 activating doesn't use up a charge, so the ability is always ready and emits no `ChargeRestored` or `AbilityReady`.
- **Cooldown length** is read (`GetCooldown`) each time a recharge starts and fixed for that recharge as `CooldownDuration`. A change applies from the next recharge on.
- **Timing:** `UpdateMode` picks what advances the cooldowns: `Process` (default) or `Physics` delta, or `Manual`, where only your calls to `Advance(amount)` do. Use `Manual` for turn-based games: `Advance(1)` once per turn makes `Cooldown` count turns. Pausing the tree (or the node's `ProcessMode`) pauses its cooldowns.
- **Disabling:** `SetEnabled(false)` fails every activation with `Blocked`, for a silence, a stun or a cutscene. Cooldowns keep running.
- **Loadouts:** an ability sits in at most one slot of an `AbilityLoadout`. `Equip(slot, id)` replaces what the slot held, and moves an ability that was in another slot, leaving that one empty. It returns false, changing nothing, if the slot doesn't exist, the ability isn't held or the slot doesn't accept it (`CanEquip`). `Swap` exchanges two slots, either of which may be empty, if each accepts what it would get. Revoking an ability empties its slot. Every change emits `SlotChanged(slot, ability)` per slot, with null for an empty one, and cancels the hold of an ability that left its slot.
- **Unequipped abilities** can't be activated while `RequireEquipped` is on (the default): `Activate` and `BeginCharge` fail with `Blocked`. Their cooldowns keep running. With it off the loadout only maps slots to abilities, and any held ability still activates by id.
- **Saving a loadout:** it's an `ISaveable` that stores the id in each slot. The component doesn't save which abilities are held, so grant them again yourself: a loaded slot whose ability isn't held yet is empty until the ability is granted, in whichever order that happens.
- **Signals:** `AbilityGranted(ability)`, `AbilityRevoked(ability)`, `AbilityActivated(ability)`, `ActivationFailed(ability, reason)`, `ChargeStarted(ability)` and `ChargeCancelled(ability)` for holds, `ChargeRestored(ability)` once per charge (stored use) that comes back, and `AbilityReady(ability)` when the ability goes from no charges to at least one. `ResetCooldown(id)` and `ResetCooldowns()` restore every charge at once and emit the same two signals.
- Signal handlers and hooks may grant, revoke or activate abilities, including the one being processed. `GetAbilities` returns a snapshot in grant order, so it's safe to revoke abilities while iterating it.
- **`Cooldown`** follows the same charge rules with its own `Duration`, `MaxCharges` and `UpdateMode`, and emits `Started()`, `ChargeRestored(charges)` and `BecameReady()`. `SetPaused(true)` stops only the automatic countdown: a direct `Advance` call still counts down. `SetDuration` applies from the next recharge on. `SetMaxCharges` keeps a full cooldown full; otherwise new charges arrive empty and recharge in turn, and lowering it drops the charges above the new maximum. A full cooldown does no per-frame work.

## Extending

- **Self-contained abilities:** subclass `AbilityDefinition`, add your own exports and override `OnActivated`, which runs just before `AbilityActivated` and receives the component and the instance. A definition is shared by every component, so keep per-owner state on the instance (e.g. `ability.SetMeta("combo", …)`), not on the definition.

  ```csharp
  [GlobalClass]
  public partial class FireballAbility : AbilityDefinition
  {
      [Export]
      public PackedScene? Projectile { get; set; }

      public override void OnActivated(AbilityComponent component, AbilityInstance ability)
      {
          if (Projectile?.Instantiate() is Node2D projectile && component.GetParent() is Node2D caster)
          {
              projectile.GlobalTransform = caster.GlobalTransform;
              caster.GetParent().AddChild(projectile);
          }
      }
  }
  ```

- **Cooldown reduction, discounts and requirements:** subclass `AbilityComponent` and override `GetCooldown`, `GetCost(ability, charge)` or `CanUse`. For example, cooldown reduction from a [`StatBlock`](../../Core/README.md#stats):

  ```csharp
  [GlobalClass]
  public partial class HeroAbilities : AbilityComponent
  {
      [Export]
      public StatBlock? Stats { get; private set; }

      protected override double GetCooldown(AbilityInstance ability)
      {
          var reduction = Stats?.GetValue("cooldown_reduction") ?? 0f;
          return base.GetCooldown(ability) * (1 - reduction);
      }
  }
  ```

  `CanUse` and `CanPayCost` also run from `CanActivate`, so they must not change anything.
- **Costs without delegates:** override `CanPayCost` and `PayCost` in the same subclass instead of setting `CostCheck` and `CostPayer`.
- **Categories** (spells, melee, ultimates) for a silence that blocks only some: subclass the definition with the fields your game needs and test them in `CanUse`.
- **Slot rules** beyond kinds (a level requirement, one ultimate at most): subclass `AbilityLoadout` and override `Accepts(slot, ability)`.
- **Requirements from another node:** subscribe a check to `AbilityComponent.UseChecks`. An activation is `Blocked` unless every subscriber returns true; `AbilityLoadout` uses it for `RequireEquipped`. Unsubscribe when your node leaves the tree.
- **Custom ability bar:** subclass `AbilityBar` and override `CreateEntry`, `CreateEmptyEntry` and `UpdateEntry`, or build your own Control from the signals and the instance's properties. `AbilityBar.FormatLabel(ability)` gives the default "x2 4.2" text.
