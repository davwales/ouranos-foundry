//! The plugin: announcing every change, and following a stat.
#![cfg(feature = "bevy")]
#![allow(clippy::unwrap_used)]

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::system::RunSystemOnce;
use ouranos_stats::{Modifier, StatDef, StatDefs, StatReport, StatsPlugin};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stat {
    MaxHealth,
    Speed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Head,
    Feet,
}

type Stats = ouranos_stats::Stats<Stat, Slot>;
type StatsMut<'w, 's> = ouranos_stats::StatsMut<'w, 's, Stat, Slot>;
type StatMessage = ouranos_stats::StatMessage<Stat>;

#[derive(Resource, Default)]
struct Seen(Vec<StatMessage>);

/// What a game would do to follow a stat.
#[derive(Component)]
struct Health {
    now: f32,
    max: f32,
}

#[derive(Resource, Default)]
struct Followed(u32);

fn follow_max_health(
    defs: Res<StatDefs<Stat>>,
    mut changed: Query<(&Stats, &mut Health), Changed<Stats>>,
    mut followed: ResMut<Followed>,
) {
    for (stats, mut health) in &mut changed {
        health.max = stats.value(&defs, &Stat::MaxHealth);
        health.now = health.now.min(health.max);
        followed.0 += 1;
    }
}

fn app() -> (App, Entity) {
    let defs = StatDefs::new([
        (Stat::MaxHealth, StatDef::new(100.0).min(1.0)),
        (Stat::Speed, StatDef::new(5.0)),
    ]);
    let mut app = App::new();
    app.add_plugins(StatsPlugin::new(defs.unwrap()))
        .init_resource::<Seen>()
        .init_resource::<Followed>()
        .add_systems(
            Update,
            (
                |mut messages: MessageReader<StatMessage>, mut seen: ResMut<Seen>| {
                    seen.0.extend(messages.read());
                },
                follow_max_health,
            ),
        );
    let health = Health { now: 1.0, max: 1.0 };
    let entity = app.world_mut().spawn((Stats::default(), health)).id();
    app.update();
    app.world_mut().resource_mut::<Followed>().0 = 0;
    (app, entity)
}

fn run<M>(app: &mut App, system: impl IntoSystem<(), (), M> + 'static) {
    app.world_mut().run_system_once(system).unwrap();
}

fn seen(app: &App) -> &[StatMessage] {
    &app.world().resource::<Seen>().0
}

fn moved(entity: Entity, id: Stat, before: f32, after: f32) -> StatMessage {
    let report = StatReport { id, before, after };
    StatMessage { entity, report }
}

#[test]
fn nothing_changes_until_the_definitions_are_there() {
    let mut app = App::new();
    app.add_plugins(StatsPlugin::<Stat>::without_defs());
    let entity = app.world_mut().spawn(Stats::default()).id();
    run(&mut app, move |mut stats: StatsMut| {
        assert!(!stats.set_base(entity, Stat::Speed, 6.0));
        assert_eq!(stats.value(entity, &Stat::Speed), None);
        assert_eq!(stats.get(entity), Some(&Stats::default()));
    });

    let defs = StatDefs::new([(Stat::Speed, StatDef::new(5.0))]);
    app.insert_resource(defs.unwrap());
    run(&mut app, move |mut stats: StatsMut| {
        assert_eq!(stats.value(entity, &Stat::Speed), Some(5.0));
        assert!(stats.set_base(entity, Stat::Speed, 6.0));
    });
}

#[test]
fn every_change_is_announced_in_the_order_it_happened() {
    let (mut app, entity) = app();

    run(&mut app, move |mut stats: StatsMut| {
        assert!(stats.set_base(entity, Stat::Speed, 6.0));
        let boots = [
            Modifier::multiply(Stat::Speed, 2.0),
            Modifier::add(Stat::MaxHealth, 20.0),
        ];
        assert!(stats.set_modifiers(entity, Slot::Feet, boots));
        assert_eq!(stats.value(entity, &Stat::Speed), Some(12.0));
        assert!(!stats.set_base(entity, Stat::Speed, 6.0));
        assert!(stats.remove_modifiers(entity, &Slot::Feet));
        assert!(!stats.remove_modifiers(entity, &Slot::Feet));
    });
    app.update();

    assert_eq!(
        seen(&app),
        [
            moved(entity, Stat::Speed, 5.0, 6.0),
            moved(entity, Stat::MaxHealth, 100.0, 120.0),
            moved(entity, Stat::Speed, 6.0, 12.0),
            moved(entity, Stat::MaxHealth, 120.0, 100.0),
            moved(entity, Stat::Speed, 12.0, 6.0),
        ]
    );
}

#[test]
fn several_changes_in_one_are_announced_as_their_difference() {
    let (mut app, entity) = app();
    let helmet = |amount| [Modifier::add(Stat::MaxHealth, amount)];

    run(&mut app, move |mut stats: StatsMut| {
        stats.set_modifiers(entity, Slot::Head, helmet(-50.0));
        assert!(stats.change(entity, |stats, _| {
            stats.remove_modifiers(&Slot::Head);
            stats.set_modifiers(Slot::Feet, helmet(50.0));
        }));
        assert!(!stats.change(entity, |stats, defs| {
            stats.remove_modifiers(&Slot::Feet);
            assert_eq!(stats.value(defs, &Stat::MaxHealth), 100.0);
            stats.set_modifiers(Slot::Head, helmet(50.0));
        }));
    });
    app.update();

    assert_eq!(
        seen(&app),
        [
            moved(entity, Stat::MaxHealth, 100.0, 50.0),
            moved(entity, Stat::MaxHealth, 50.0, 150.0),
        ]
    );
}

#[test]
fn a_follower_sees_only_the_value_after_all_changes() {
    let (mut app, entity) = app();
    app.world_mut().get_mut::<Health>(entity).unwrap().now = 100.0;

    run(&mut app, move |mut stats: StatsMut| {
        let cursed = [Modifier::add(Stat::MaxHealth, -50.0)];
        stats.set_modifiers(entity, Slot::Head, cursed);
        stats.remove_modifiers(entity, &Slot::Head);
    });
    app.update();

    let health = app.world().get::<Health>(entity).unwrap();
    assert_eq!((health.now, health.max), (100.0, 100.0));
    assert_eq!(app.world().resource::<Followed>().0, 1);
}

#[test]
fn only_a_real_change_counts_as_one() {
    let (mut app, entity) = app();
    let followed = |app: &mut App| {
        app.update();
        std::mem::take(&mut app.world_mut().resource_mut::<Followed>().0)
    };
    let helmet = [Modifier::add(Stat::MaxHealth, 50.0)];

    run(&mut app, move |mut stats: StatsMut| {
        stats.set_modifiers(entity, Slot::Head, helmet);
    });
    assert_eq!(followed(&mut app), 1);

    run(&mut app, move |mut stats: StatsMut| {
        stats.set_modifiers(entity, Slot::Head, helmet);
        stats.remove_modifiers(entity, &Slot::Feet);
    });
    assert_eq!(followed(&mut app), 0);

    // No value moves, but a list of modifiers on the screen is out of date.
    run(&mut app, move |mut stats: StatsMut| {
        assert!(!stats.change(entity, |stats, _| {
            stats.remove_modifiers(&Slot::Head);
            stats.set_modifiers(Slot::Feet, helmet);
        }));
    });
    assert_eq!(followed(&mut app), 1);
}

#[test]
fn nothing_happens_to_an_entity_that_is_gone_or_has_no_stats() {
    let (mut app, entity) = app();
    let bare = app.world_mut().spawn_empty().id();
    let gone = app.world_mut().spawn(Stats::default()).id();
    app.world_mut().despawn(gone);

    run(&mut app, move |mut stats: StatsMut| {
        for nobody in [bare, gone] {
            assert!(!stats.set_base(nobody, Stat::Speed, 9.0));
            assert_eq!(stats.value(nobody, &Stat::Speed), None);
            assert!(stats.get(nobody).is_none());
        }
        assert!(!stats.set_base(entity, Stat::Speed, f32::NAN));
        assert!(stats.get(entity).is_some());
    });
    app.update();
    assert_eq!(seen(&app), []);
}

#[test]
fn an_entity_despawned_after_a_change_leaves_a_readable_message() {
    let (mut app, entity) = app();
    run(&mut app, move |mut stats: StatsMut| {
        stats.set_base(entity, Stat::Speed, 6.0);
    });
    app.world_mut().despawn(entity);
    app.update();
    assert_eq!(seen(&app), [moved(entity, Stat::Speed, 5.0, 6.0)]);
}

#[test]
fn an_inspector_can_see_the_stats_of_ids_that_derive_reflect() {
    #[derive(bevy_reflect::Reflect, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Seen {
        Glow,
    }

    let mut app = App::new();
    app.register_type::<ouranos_stats::Stats<Seen, Seen>>();
    let mut stats = ouranos_stats::Stats::<Seen, Seen>::default();
    stats.set_modifiers(Seen::Glow, [Modifier::add(Seen::Glow, 4.5)]);
    let stats: &dyn bevy_reflect::PartialReflect = &stats;
    assert!(format!("{stats:?}").contains("4.5"));
}
