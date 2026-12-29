# ouranos_abilities

Cooldowns, stored charges, costs, held abilities and loadouts: spells, attacks, a dash, a drawn
bow, a beam. The crate keeps the books. What an ability does, and what pays for it, is up to the
game.

```rust
use bevy_app::prelude::*; // In a game: use bevy::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_abilities::{AbilitiesPlugin, AbilityDef, AbilityDefs, AbilityReportKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Spell {
    Bolt,
    Dash,
}

// Name the types once, and the rest of the game reads easily.
type Abilities = ouranos_abilities::Abilities<Spell>;
type AbilitiesMut<'w, 's> = ouranos_abilities::AbilitiesMut<'w, 's, Spell>;
type AbilityMessage = ouranos_abilities::AbilityMessage<Spell>;

#[derive(Component)]
struct Mana(f32);

impl Mana {
    fn pay(&mut self, cost: f32) -> bool {
        let can_pay = self.0 >= cost;
        if can_pay {
            self.0 -= cost;
        }
        can_pay
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((Abilities::new([Spell::Bolt, Spell::Dash]), Mana(100.0)));
}

fn cast(mut abilities: AbilitiesMut, mut player: Single<(Entity, &mut Mana)>) {
    let (player, mana) = &mut *player;
    if let Err(refusal) = abilities.activate(*player, &Spell::Bolt, |cost| mana.pay(cost)) {
        println!("not now: {refusal:?}"); // Or play a sound.
    }
}

fn throw_bolts(mut messages: MessageReader<AbilityMessage>, mut commands: Commands) {
    for AbilityMessage { report, .. } in messages.read() {
        if report.id == Spell::Bolt && matches!(report.kind, AbilityReportKind::Activated { .. }) {
            commands.spawn_empty(); // The bolt.
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let defs = AbilityDefs::new([
        (Spell::Bolt, AbilityDef::new().cooldown(0.5).cost(10.0)),
        (Spell::Dash, AbilityDef::new().cooldown(3.0).charges(2)),
    ])?;

    App::new()
        .add_plugins(AbilitiesPlugin::<Spell>::new(defs))
        .add_systems(Startup, setup)
        .add_systems(Update, (cast, throw_bolts).chain());
    Ok(())
}
```

## Pieces

| Type | For |
|---|---|
| `AbilityDef`, `AbilityDefs` | The rules: cooldown, charges, cost, and how it is held. A resource. |
| `Abilities` | The abilities of one entity, and the slots they are in. A component. |
| `AbilitiesMut` | Uses abilities from any system, and announces it. A system parameter. |
| `AbilityMessage` | What happened, to whom. `Activated` is the one to react to. |
| `AbilitiesPlugin` | Counts in `FixedUpdate`, or in the schedule you name. |
| `Cooldown` | A cooldown for what isn't an ability. A plain value or a component. |

- **Without a cost:** `abilities.activate(player, &Spell::Dash, free)`. `free` also waives a cost
  this once.
- **Paid with something else:** the closure decides. It can take health, take only a part, or give
  a discount: `|cost| mana.pay(cost * 0.8)`. If it depends on the ability, make that a method on
  your enum.
- **Anything else:** `abilities.change(player, |abilities, _| abilities.cancel_all())`, as when the
  player dies.
- **A button:** grey it out when `can_activate(&defs, &id)` is an error or the cost is more than
  there is. Draw `charges(&defs, &id)`, and `fraction_left()` as a shade.
- **A fire rate:** keep a `Cooldown::new(0.2)` on the weapon, call its `advance(dt)` each step, and
  shoot when `try_use()` returns true.

## Held abilities

An ability with a `HoldDef` is held by `activate` and used by `release`. So any button can call the
first when it goes down and the second when it comes up, whatever it stands for.

| `HoldCost` | Pays |
|---|---|
| `Fixed` (default) | its cost, when it is let go |
| `Scaled` | its cost times its power, when it is let go |
| `Drained` | its cost for every second, while it is held |

A drained hold needs one system of the game, because the plugin can't pay:

```rust
use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_abilities::{
    AbilitiesMut, AbilitiesPlugin, AbilitiesSystems, AbilityDef, AbilityDefs, HoldCost, HoldDef,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Spell {
    Bow,
    Beam,
}

#[derive(Component)]
struct Mana(f32);

fn pay_for_beams(mut abilities: AbilitiesMut<Spell>, mut casters: Query<(Entity, &mut Mana)>) {
    for (caster, mut mana) in &mut casters {
        abilities.pay_holds(caster, |_, cost| {
            let can_pay = mana.0 >= cost;
            if can_pay {
                mana.0 -= cost;
            }
            can_pay
        });
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bow = HoldDef::up_to(1.5).at_least(0.2);
    let beam = HoldDef::endless().paid(HoldCost::Drained);
    let defs = AbilityDefs::new([
        (Spell::Bow, AbilityDef::new().cost(30.0).hold(bow)),
        (Spell::Beam, AbilityDef::new().cost(20.0).hold(beam)),
    ])?;

    App::new()
        .add_plugins(AbilitiesPlugin::<Spell>::new(defs))
        .add_systems(FixedUpdate, pay_for_beams.after(AbilitiesSystems));
    Ok(())
}
```

- **When the pool runs dry,** `pay_holds` lets the ability go in that same step. The time that
  isn't paid for doesn't count: it is activated with the power that was paid for, or cancelled if
  that was nothing or too short. Burn what the beam hits after `pay_holds`, while `power()` is
  still `Some`, and no step is for free. The player sees the beam until the last step that was
  paid.
- **No cost at full power** is a rule for your closure:
  `|ability, cost| ability.power() == Some(1.0) || mana.pay(cost)`.
- **Starting a hold asks for no payment.** If a bow shouldn't be drawn without the mana to shoot
  it, look before you call `activate`.
- **One at a time:** don't activate anything while `is_holding()`.

## Slots

`Abilities<Spell, Slot>` also knows which ability is in which slot. The slots are the values of your
own type.

- **Fill them:** `abilities.change(player, |abilities, _| abilities.equip(Slot::First, &Spell::Bolt))`.
  There is `unequip` and `swap` too.
- **Use them:** `if let Some(spell) = abilities.in_slot(player, &Slot::First)`, and then activate or
  release `spell`.
- **Only what is equipped can be used** if your buttons go through slots. One that needs no slot,
  like a jump, is activated by its id.
- **A slot that takes only some abilities** is your own check before you equip.

## Semantics

- **Activating** checks in this order: the character has it (`Unknown`), abilities are enabled
  (`Disabled`), it isn't being held (`Held`), it has a charge (`OnCooldown`), and it is paid for
  (`CantPay`). Payment comes last and is asked for at most once. A refusal changes nothing.
- **A refusal is returned, not announced.** Nothing happened, and only the caller knows if it
  matters.
- **Charges** are all there at the start and come back one at a time. Using another doesn't restart
  the one on its way. A long step brings back every charge it covers and carries the rest over.
- **`Recharged`** comes once for each charge, with the number there are then. At 1 the ability has
  just become ready.
- **Without a cooldown** an ability is always ready, and nothing is reported as coming back.
- **A hold** starts with `HoldStarted` and ends once, as `Activated` or `HoldCancelled`. It takes its
  charge when it is activated. Let go before its shortest time, or without the means to pay, it is
  cancelled. At its longest its power is 1, and it goes on until it is let go.
- **Disabling, revoking and changing slots cancel a hold,** and say so. Cooldowns run on while
  abilities are disabled, and in or out of a slot.
- **`set_enabled` is one switch.** With several reasons, set it to all of them together:
  `set_enabled(!stunned && !in_cutscene)`.
- **An ability sits in one slot at most.** Equipping it elsewhere moves it. Whatever was there is
  `Unequipped` first.
- **Granting twice does nothing.** Revoking forgets the cooldown and the slot.
- **Order in one step:** ability by ability, in the order they were granted. Drained holds are paid
  for after that, in the same order.
- **`Changed<Abilities>`** is true when something is reported, not each time the clock moves.
- **An ability without rules** is never granted or activated: `AbilitiesMut` logs an error.
- **An entity that is despawned reports nothing,** not even the end of a hold. Draw a beam while
  `power()` is `Some` rather than from messages, and it can't be left behind.

## Shorter cooldowns

`set_cooldown_factor(0.8)` makes every cooldown a fifth shorter, from the next charge on. The one on
its way keeps its time. There is nothing to announce, so set it on the component, whenever the stat
it comes from has `Changed`.

## Turns instead of seconds

Add the plugin with `.manual()`. When a character's turn ends, one unit of time is one turn:
`abilities.change(unit, |abilities, defs| abilities.advance(defs, 1.0))`.

## Definitions from a file

Add `AbilitiesPlugin::<Spell>::without_defs()`, and insert `AbilityDefs` as a resource once the file
is loaded. Until then no cooldown moves on, not a loaded one either, and `AbilitiesMut` changes
nothing and logs an error. A system of the game that takes `Res<AbilityDefs<Spell>>` needs
`.run_if(resource_exists::<AbilityDefs<Spell>>)`.

To replace them while the game runs, insert them again. A cooldown that is under way keeps its
length.

## Saving

With the `serde` feature, `Abilities` saves which abilities there are, their slots, and their
charges and cooldowns, but no rules. An ongoing hold is not saved. Neither are `set_enabled` and
`set_cooldown_factor`: set them again from the stun or the stat they come from. Loading reports
nothing. A `Cooldown` on its own has no rules to look up, so it saves its length too. `AbilityDefs`
can be read from a file, and is checked as it is read.

## Without Bevy

```rust
use ouranos_abilities::{Abilities, AbilityDef, AbilityDefs, AbilityReportKind, Refusal, free};

let defs = AbilityDefs::new([("dash", AbilityDef::new().cooldown(3.0))])?;
let mut abilities = Abilities::<&str>::new(["dash"]);

assert!(abilities.activate(&defs, &"dash", free).is_ok());
assert_eq!(abilities.activate(&defs, &"dash", free), Err(Refusal::OnCooldown));

let reports = abilities.advance(&defs, 3.0);
assert_eq!(reports[0].kind, AbilityReportKind::Recharged { charges: 1 });
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Extending

- **A silence for spells only:** check the kind of ability, a method on your enum, before you
  activate it.
- **A rest that brings everything back:** let a lot of time pass at once,
  `abilities.change(player, |abilities, defs| abilities.advance(defs, 1e9))`.
- **Reacting to an ability with another:** a system can't have `AbilitiesMut` and read
  `AbilityMessage` too. Use a `ParamSet`, or two systems.

## Compatible Versions

| Bevy | `ouranos_abilities` | Branch |
|---|---|---|
| 0.20 | 0.1 | `bevy-0.20` |
