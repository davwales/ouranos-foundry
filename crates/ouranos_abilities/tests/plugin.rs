//! The plugin: counting in a schedule, announcing every change, and paying for holds.
#![cfg(feature = "bevy")]
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{LogLevel, ScheduleBuildSettings};
use bevy_ecs::system::RunSystemOnce;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use ouranos_abilities::{
    AbilitiesPlugin, AbilitiesSystems, AbilityDef, AbilityDefs,
    AbilityReportKind::{
        self, Activated, Equipped, Granted, HoldCancelled, HoldStarted, Recharged, Revoked,
    },
    HoldCost, HoldDef, Refusal, free,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Ability {
    Bolt,
    Beam,
    Undefined,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Left,
    Right,
}

type Abilities = ouranos_abilities::Abilities<Ability, Slot>;
type AbilitiesMut<'w, 's> = ouranos_abilities::AbilitiesMut<'w, 's, Ability, Slot>;
type AbilityMessage = ouranos_abilities::AbilityMessage<Ability>;

const FULL: AbilityReportKind = Activated { power: 1.0 };
const READY: AbilityReportKind = Recharged { charges: 1 };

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

#[derive(Resource, Default)]
struct Seen(Vec<(Entity, AbilityReportKind)>);

fn defs() -> AbilityDefs<Ability> {
    let beam = HoldDef::endless().paid(HoldCost::Drained);
    AbilityDefs::new([
        (Ability::Bolt, AbilityDef::new().cooldown(1.0).cost(10.0)),
        (Ability::Beam, AbilityDef::new().cost(40.0).hold(beam)),
    ])
    .unwrap()
}

fn plugin() -> AbilitiesPlugin<Ability, Slot> {
    AbilitiesPlugin::new(defs())
}

fn app(plugin: AbilitiesPlugin<Ability, Slot>) -> (App, Entity) {
    app_with(plugin, |_| {})
}

/// Frames of a quarter of a second, read in `Update` as a game would. `first` adds systems ahead
/// of the plugin's, so that only what they say about order puts them after it.
fn app_with(plugin: AbilitiesPlugin<Ability, Slot>, first: impl FnOnce(&mut App)) -> (App, Entity) {
    let mut app = App::new();
    first(&mut app);
    app.add_plugins((TimePlugin, plugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            250,
        )))
        .init_resource::<Seen>()
        .add_systems(
            Update,
            |mut messages: MessageReader<AbilityMessage>, mut seen: ResMut<Seen>| {
                seen.0
                    .extend(messages.read().map(|m| (m.entity, m.report.kind)));
            },
        );
    // An order that only happens to be right today is an error.
    app.edit_schedule(FixedUpdate, |schedule| {
        schedule.set_build_settings(ScheduleBuildSettings {
            ambiguity_detection: LogLevel::Error,
            ..Default::default()
        });
    });
    let abilities = Abilities::new([Ability::Bolt, Ability::Beam]);
    let entity = app.world_mut().spawn((abilities, Mana(25.0))).id();
    app.update();
    (app, entity)
}

fn seen(app: &App) -> Vec<AbilityReportKind> {
    app.world()
        .resource::<Seen>()
        .0
        .iter()
        .map(|s| s.1)
        .collect()
}

fn run<M>(app: &mut App, system: impl IntoSystem<(), (), M> + 'static) {
    app.world_mut().run_system_once(system).unwrap();
}

fn update(app: &mut App, times: u32) {
    for _ in 0..times {
        app.update();
    }
}

#[test]
fn a_loaded_cooldown_waits_for_definitions_that_come_later() {
    let (mut app, entity) = app(AbilitiesPlugin::without_defs());
    let mut loaded = Abilities::new([Ability::Bolt]);
    assert!(loaded.activate(&defs(), &Ability::Bolt, free).is_ok());
    app.world_mut().entity_mut(entity).insert(loaded.clone());
    run(&mut app, move |mut abilities: AbilitiesMut| {
        let refused = abilities.activate(entity, &Ability::Bolt, free);
        assert_eq!(refused, Err(Refusal::Unknown));
        assert!(!abilities.grant(entity, Ability::Beam));
    });
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(app.world().get::<Abilities>(entity), Some(&loaded));
    assert_eq!(seen(&app), []);

    app.insert_resource(defs());
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(seen(&app), [READY]);
}

#[test]
fn using_an_ability_and_getting_it_back_are_announced_but_a_refusal_is_not() {
    let (mut app, entity) = app(plugin());

    run(
        &mut app,
        move |mut abilities: AbilitiesMut, mut manas: Query<&mut Mana>| {
            let mut mana = manas.get_mut(entity).unwrap();
            let mut bolt =
                |mana: &mut Mana| abilities.activate(entity, &Ability::Bolt, |cost| mana.pay(cost));
            assert_eq!(bolt(&mut mana), Ok(()));
            assert_eq!(bolt(&mut mana), Err(Refusal::OnCooldown));
            assert_eq!(mana.0, 15.0);
        },
    );
    update(&mut app, 8);

    assert_eq!(seen(&app), [FULL, READY]);
}

#[test]
fn a_system_after_the_set_pays_for_each_step_and_ends_the_hold_when_the_pool_is_dry() {
    #[derive(Resource, Default)]
    struct Burned(Vec<bool>);

    let (mut app, entity) = app_with(plugin(), |app| {
        app.init_resource::<Burned>().add_systems(
            FixedUpdate,
            (|mut abilities: AbilitiesMut,
              mut casters: Query<(Entity, &mut Mana)>,
              mut burned: ResMut<Burned>| {
                for (caster, mut mana) in &mut casters {
                    let ended = abilities.pay_holds(caster, |_, cost| mana.pay(cost));
                    let is_burning = abilities.get(caster).unwrap().is_holding();
                    assert!(!(ended && is_burning));
                    burned.0.push(is_burning);
                }
            })
            .after(AbilitiesSystems),
        );
    });
    // Steps that match the frames, so that each costs 10.
    app.insert_resource(bevy_time::Time::<bevy_time::Fixed>::from_seconds(0.25));
    app.world_mut().resource_mut::<Burned>().0.clear();

    run(&mut app, move |mut abilities: AbilitiesMut| {
        let started = abilities.activate(entity, &Ability::Beam, |cost| panic!("paid {cost}"));
        assert_eq!(started, Ok(()));
    });
    update(&mut app, 4);

    // 25 mana pays for two steps. The third is not for free: nothing burns in it.
    assert_eq!(
        app.world().resource::<Burned>().0,
        [true, true, false, false]
    );
    assert_eq!(app.world().get::<Mana>(entity).unwrap().0, 5.0);
    assert_eq!(seen(&app), [HoldStarted, FULL]);
}

#[test]
fn a_slot_is_used_and_let_go_like_the_ability_in_it() {
    let (mut app, entity) = app(plugin());
    run(&mut app, move |mut abilities: AbilitiesMut| {
        abilities.change(entity, |a, _| a.equip(Slot::Left, &Ability::Beam));
        assert_eq!(abilities.in_slot(entity, &Slot::Right), None);
        let beam = abilities.in_slot(entity, &Slot::Left).unwrap();
        assert_eq!(beam, Ability::Beam);
        assert_eq!(abilities.activate(entity, &beam, free), Ok(()));
    });
    update(&mut app, 1);
    run(&mut app, move |mut abilities: AbilitiesMut| {
        assert!(abilities.release(entity, &Ability::Beam, free));
        assert!(!abilities.release(entity, &Ability::Beam, free));
    });
    update(&mut app, 1);
    assert_eq!(seen(&app), [Equipped, HoldStarted, FULL]);
}

#[test]
fn a_stun_ends_a_beam_and_everyone_hears_of_it() {
    let (mut app, entity) = app(plugin());
    run(&mut app, move |mut abilities: AbilitiesMut| {
        let _ = abilities.activate(entity, &Ability::Beam, free);
        assert!(abilities.change(entity, |abilities, _| abilities.set_enabled(false)));
        assert!(!abilities.release(entity, &Ability::Beam, free));
        let answer = abilities.activate(entity, &Ability::Bolt, free);
        assert_eq!(answer, Err(Refusal::Disabled));
    });
    update(&mut app, 2);
    assert_eq!(seen(&app), [HoldStarted, HoldCancelled]);
}

#[test]
fn a_manual_plugin_waits_for_the_game() {
    let (mut app, entity) = app(plugin().manual());
    run(&mut app, move |mut abilities: AbilitiesMut| {
        let _ = abilities.activate(entity, &Ability::Bolt, free);
    });
    update(&mut app, 10);
    assert_eq!(seen(&app), [FULL]);

    run(&mut app, move |mut abilities: AbilitiesMut| {
        assert!(abilities.change(entity, |abilities, defs| abilities.advance(defs, 1.0)));
    });
    update(&mut app, 1);
    assert_eq!(seen(&app), [FULL, READY]);
}

#[test]
fn it_counts_in_the_schedule_it_is_given() {
    let (mut app, entity) = app(plugin().in_schedule(PostUpdate));
    run(&mut app, move |mut abilities: AbilitiesMut| {
        let _ = abilities.activate(entity, &Ability::Bolt, free);
    });
    // Four frames of a quarter of a second, and one to read about the last.
    update(&mut app, 4);
    assert_eq!(seen(&app), [FULL]);
    update(&mut app, 1);
    assert_eq!(seen(&app), [FULL, READY]);
}

#[test]
fn nothing_happens_to_an_entity_that_is_gone_or_has_no_abilities_or_for_an_unknown_ability() {
    let (mut app, entity) = app(plugin());
    let bare = app.world_mut().spawn_empty().id();
    let gone = app.world_mut().spawn(Abilities::default()).id();
    app.world_mut().despawn(gone);

    run(&mut app, move |mut abilities: AbilitiesMut| {
        for nobody in [bare, gone] {
            let answer = abilities.activate(nobody, &Ability::Bolt, |_| panic!("paid"));
            assert_eq!(answer, Err(Refusal::Unknown));
            assert!(!abilities.release(nobody, &Ability::Beam, |_| panic!("paid")));
            assert!(!abilities.pay_holds(nobody, |_, _| panic!("paid")));
            assert!(!abilities.grant(nobody, Ability::Bolt));
            assert!(abilities.get(nobody).is_none());
            assert_eq!(abilities.in_slot(nobody, &Slot::Left), None);
        }
        assert!(!abilities.grant(entity, Ability::Undefined));
        assert!(!abilities.grant(entity, Ability::Bolt));
        let answer = abilities.activate(entity, &Ability::Undefined, free);
        assert_eq!(answer, Err(Refusal::Unknown));
    });
    update(&mut app, 1);
    assert_eq!(seen(&app), []);
}

#[test]
fn an_entity_despawned_while_it_holds_leaves_readable_messages() {
    let (mut app, entity) = app(plugin());
    run(&mut app, move |mut abilities: AbilitiesMut| {
        abilities.change(entity, |abilities, _| abilities.revoke(&Ability::Bolt));
        assert!(abilities.grant(entity, Ability::Bolt));
        let _ = abilities.activate(entity, &Ability::Beam, free);
    });
    app.world_mut().despawn(entity);
    update(&mut app, 2);
    assert_eq!(seen(&app), [Revoked, Granted, HoldStarted]);
}

#[test]
fn only_what_is_reported_counts_as_a_change() {
    #[derive(Resource, Default)]
    struct Changes(u32);

    let (mut app, entity) = app(plugin().in_schedule(PreUpdate));
    app.init_resource::<Changes>().add_systems(
        Last,
        |changed: Query<(), Changed<Abilities>>, mut changes: ResMut<Changes>| {
            changes.0 += changed.iter().count() as u32;
        },
    );
    update(&mut app, 1);
    app.world_mut().resource_mut::<Changes>().0 = 0;

    run(&mut app, move |mut abilities: AbilitiesMut| {
        let _ = abilities.activate(entity, &Ability::Bolt, free);
        let _ = abilities.activate(entity, &Ability::Beam, free);
    });
    for _ in 0..8 {
        update(&mut app, 1);
        run(&mut app, move |mut abilities: AbilitiesMut| {
            assert!(!abilities.pay_holds(entity, |_, _| true));
            assert!(abilities.activate(entity, &Ability::Beam, free).is_err());
        });
    }

    // Used, and back. The other frames only move the clock, pay, or are refused.
    assert_eq!(app.world().resource::<Changes>().0, 2);
}

#[test]
fn an_inspector_can_see_the_abilities_of_ids_that_derive_reflect() {
    #[derive(bevy_reflect::Reflect, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Seen {
        Glow,
    }

    let mut app = App::new();
    app.register_type::<ouranos_abilities::Abilities<Seen, Seen>>();
    let mut abilities = ouranos_abilities::Abilities::<Seen, Seen>::new([Seen::Glow]);
    let _ = abilities.equip(Seen::Glow, &Seen::Glow);
    let abilities: &dyn bevy_reflect::PartialReflect = &abilities;
    assert!(format!("{abilities:?}").contains("Glow"));
}
