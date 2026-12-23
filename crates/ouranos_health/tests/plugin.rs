//! The plugin: changing health from any system, and announcing every change.
#![cfg(feature = "bevy")]
#![allow(clippy::unwrap_used)]

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::system::RunSystemOnce;
use ouranos_health::HealthReport::{self, Damaged, Died, Healed, MaxChanged, Revived};
use ouranos_health::{Health, HealthPlugin};

#[derive(Clone, Debug, PartialEq)]
struct Hit {
    attacker: Entity,
    fire: bool,
}

type HealthMut<'w, 's> = ouranos_health::HealthMut<'w, 's, Hit>;
type HealthMessage = ouranos_health::HealthMessage<Hit>;

#[derive(Resource, Default)]
struct Seen(Vec<HealthMessage>);

#[derive(Resource, Default)]
struct Changes(u32);

fn app() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins(HealthPlugin::<Hit>::default())
        .init_resource::<Seen>()
        .init_resource::<Changes>()
        .add_systems(
            Update,
            |mut messages: MessageReader<HealthMessage>, mut seen: ResMut<Seen>| {
                seen.0.extend(messages.read().cloned());
            },
        )
        .add_systems(
            Last,
            |changed: Query<(), Changed<Health>>, mut changes: ResMut<Changes>| {
                changes.0 += changed.iter().count() as u32;
            },
        );
    let entity = app.world_mut().spawn(Health::new(100.0)).id();
    app.update();
    app.world_mut().resource_mut::<Changes>().0 = 0;
    (app, entity)
}

fn run<M>(app: &mut App, system: impl IntoSystem<(), (), M> + 'static) {
    app.world_mut().run_system_once(system).unwrap();
    app.update();
}

fn seen(app: &App) -> Vec<(HealthReport, f32)> {
    let seen = &app.world().resource::<Seen>().0;
    seen.iter()
        .map(|message| (message.report, message.health.current()))
        .collect()
}

#[test]
fn every_change_is_announced_with_the_health_after_it() {
    let (mut app, entity) = app();
    run(&mut app, move |mut health: HealthMut| {
        assert_eq!(health.damage(entity, 30.0), 30.0);
        assert_eq!(health.heal(entity, 10.0), 10.0);
        assert!(health.set_max(entity, 60.0));
        assert_eq!(health.damage(entity, 90.0), 60.0);
        assert!(health.revive(entity, 20.0));
        assert!(health.set(entity, 25.0));
        assert!(health.kill(entity));
        assert!(health.reset_to_full(entity));
    });

    assert_eq!(
        seen(&app),
        [
            (Damaged(30.0), 70.0),
            (Healed(10.0), 80.0),
            (MaxChanged, 60.0),
            (Damaged(60.0), 0.0),
            (Died, 0.0),
            (Healed(20.0), 20.0),
            (Revived, 20.0),
            (Healed(5.0), 25.0),
            (Damaged(25.0), 0.0),
            (Died, 0.0),
            (Healed(60.0), 60.0),
            (Revived, 60.0),
        ]
    );
    let last = app.world().resource::<Seen>().0.last().unwrap();
    assert_eq!((last.entity, last.health.max()), (entity, 60.0));
}

#[test]
fn a_change_made_by_someone_says_so_in_all_it_reports() {
    let (mut app, entity) = app();
    let attacker = app.world_mut().spawn_empty().id();
    let hit = Hit {
        attacker,
        fire: true,
    };

    let by = hit.clone();
    run(&mut app, move |mut health: HealthMut| {
        let mut fire = health.by(by.clone());
        assert_eq!(fire.damage(entity, 30.0), 30.0);
        assert_eq!(fire.heal(entity, 10.0), 10.0);
        assert!(fire.kill(entity));
        assert!(fire.revive(entity, 5.0));
        assert_eq!(
            fire.change(entity, |health| health.set_max(50.0)),
            Some(true)
        );
        health.damage(entity, 1.0);
    });

    let sources: Vec<_> = app
        .world()
        .resource::<Seen>()
        .0
        .iter()
        .map(|message| (message.report, message.source.clone()))
        .collect();
    let hit = Some(hit);
    assert_eq!(
        sources,
        [
            (Damaged(30.0), hit.clone()),
            (Healed(10.0), hit.clone()),
            (Damaged(80.0), hit.clone()),
            (Died, hit.clone()),
            (Healed(5.0), hit.clone()),
            (Revived, hit.clone()),
            (MaxChanged, hit),
            (Damaged(1.0), None),
        ]
    );
}

#[test]
fn a_death_is_announced_once_however_many_blows_land_in_one_step() {
    let (mut app, entity) = app();
    run(&mut app, move |mut health: HealthMut| {
        assert_eq!(health.damage(entity, 100.0), 100.0);
        assert_eq!(health.damage(entity, 100.0), 0.0);
        assert!(!health.kill(entity));
    });
    assert_eq!(seen(&app), [(Damaged(100.0), 0.0), (Died, 0.0)]);
}

#[test]
fn several_things_done_as_one_change_are_announced_as_one() {
    let (mut app, entity) = app();
    run(&mut app, move |mut health: HealthMut| {
        // A lethal hit that leaves 1.
        let came_off = health.change(entity, |health| {
            health.damage(500_f32.min(health.current() - 1.0))
        });
        assert_eq!(came_off, Some(99.0));
        health.change(entity, |health| {
            health.set_max(120.0);
            health.reset_to_full();
        });
    });
    assert_eq!(seen(&app), [(Damaged(99.0), 1.0), (MaxChanged, 120.0)]);
}

#[test]
fn nothing_happens_to_an_entity_that_is_gone_or_has_no_health() {
    let (mut app, _) = app();
    let bare = app.world_mut().spawn_empty().id();
    let gone = app.world_mut().spawn(Health::new(100.0)).id();
    app.world_mut().despawn(gone);

    run(&mut app, move |mut health: HealthMut| {
        for entity in [bare, gone] {
            assert_eq!(health.damage(entity, 10.0), 0.0);
            assert_eq!(health.heal(entity, 10.0), 0.0);
            assert!(!health.kill(entity));
            assert!(!health.revive(entity, 10.0));
            assert!(!health.set(entity, 10.0));
            assert!(!health.reset_to_full(entity));
            assert!(!health.set_max(entity, 10.0));
            assert!(!health.set_invulnerable(entity, true));
            assert_eq!(health.change(entity, |_| ()), None);
            assert_eq!(health.get(entity), None);
        }
    });
    assert_eq!(seen(&app), []);
}

#[test]
fn an_entity_despawned_as_it_dies_leaves_readable_messages() {
    let (mut app, entity) = app();
    run(
        &mut app,
        move |mut health: HealthMut, mut commands: Commands| {
            health.kill(entity);
            commands.entity(entity).despawn();
        },
    );
    assert_eq!(seen(&app), [(Damaged(100.0), 0.0), (Died, 0.0)]);
}

#[test]
fn only_what_changes_something_counts_as_a_change() {
    let (mut app, entity) = app();
    let changes = |app: &App| app.world().resource::<Changes>().0;

    run(&mut app, move |mut health: HealthMut| {
        health.heal(entity, 10.0);
        health.set_max(entity, 100.0);
        health.set_invulnerable(entity, false);
        assert_eq!(health.get(entity), Some(&Health::new(100.0)));
    });
    assert_eq!(changes(&app), 0);

    run(&mut app, move |mut health: HealthMut| {
        health.damage(entity, 10.0);
    });
    assert_eq!(changes(&app), 1);

    // It has no message, but a bar may want to show it.
    run(&mut app, move |mut health: HealthMut| {
        assert!(health.set_invulnerable(entity, true));
        assert_eq!(health.damage(entity, 10.0), 0.0);
    });
    assert_eq!(changes(&app), 2);
    assert_eq!(seen(&app), [(Damaged(10.0), 90.0)]);
}

#[test]
fn swapping_gear_costs_no_health_when_the_maximum_follows_the_final_value() {
    #[derive(Component)]
    struct Gear(Vec<f32>);

    let (mut app, entity) = app();
    app.world_mut().entity_mut(entity).insert(Gear(vec![50.0]));
    app.add_systems(
        PostUpdate,
        |wearers: Query<(Entity, &Gear), Changed<Gear>>, mut health: HealthMut| {
            for (entity, gear) in &wearers {
                health.set_max(entity, 100.0 + gear.0.iter().sum::<f32>());
            }
        },
    );
    app.update();
    run(&mut app, move |mut health: HealthMut| {
        health.reset_to_full(entity);
    });
    let current = |app: &App| app.world().get::<Health>(entity).unwrap().current();
    assert_eq!(current(&app), 150.0);

    run(&mut app, |mut gear: Single<&mut Gear>| {
        gear.0.clear();
        gear.0.push(50.0);
    });
    assert_eq!(current(&app), 150.0);

    run(&mut app, |mut gear: Single<&mut Gear>| gear.0.clear());
    assert_eq!(current(&app), 100.0);
}

#[test]
fn a_game_that_doesnt_say_who_did_it_names_no_type_for_that() {
    let mut app = App::new();
    app.add_plugins(HealthPlugin::new());
    let entity = app.world_mut().spawn(Health::new(10.0)).id();

    app.world_mut()
        .run_system_once(move |mut health: ouranos_health::HealthMut| {
            health.kill(entity);
        })
        .unwrap();
    app.world_mut()
        .run_system_once(
            |mut messages: MessageReader<ouranos_health::HealthMessage>| {
                let died = messages.read().last().unwrap();
                assert_eq!((died.report, died.source), (Died, None));
            },
        )
        .unwrap();
}

#[test]
fn an_inspector_can_find_the_component() {
    let (app, _) = app();
    let types = app.world().resource::<AppTypeRegistry>().read();
    let health = types.get(core::any::TypeId::of::<Health>()).unwrap();
    assert!(health.data::<ReflectComponent>().is_some());
}
