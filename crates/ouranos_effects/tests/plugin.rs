//! The plugin: counting down in a schedule, and announcing every change.
#![cfg(feature = "bevy")]
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{LogLevel, ScheduleBuildSettings};
use bevy_ecs::system::RunSystemOnce;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use ouranos_effects::{
    EffectDef, EffectDefs,
    EffectReportKind::{self, Applied, Expired, Refreshed, Removed, Ticked},
    EffectsPlugin, EffectsSystems,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Effect {
    Poison,
    Undefined,
}

type Effects = ouranos_effects::Effects<Effect>;
type EffectsMut<'w, 's> = ouranos_effects::EffectsMut<'w, 's, Effect>;
type EffectMessage = ouranos_effects::EffectMessage<Effect>;

#[derive(Resource, Default)]
struct Seen(Vec<(Entity, EffectReportKind)>);

fn defs() -> EffectDefs<Effect> {
    let poison = EffectDef::timed(1.0).tick_every(0.5);
    EffectDefs::new([(Effect::Poison, poison)]).unwrap()
}

fn plugin() -> EffectsPlugin<Effect> {
    EffectsPlugin::new(defs())
}

fn app(plugin: EffectsPlugin<Effect>) -> (App, Entity) {
    app_with(plugin, |_| {})
}

/// Frames of a quarter of a second, read in `Update` as a game would. `first` adds systems ahead
/// of the plugin's, so that only what they say about order puts them after it.
fn app_with(plugin: EffectsPlugin<Effect>, first: impl FnOnce(&mut App)) -> (App, Entity) {
    let mut app = App::new();
    first(&mut app);
    app.add_plugins((TimePlugin, plugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            250,
        )))
        .init_resource::<Seen>()
        .add_systems(
            Update,
            |mut messages: MessageReader<EffectMessage>, mut seen: ResMut<Seen>| {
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
    let entity = app.world_mut().spawn(Effects::default()).id();
    app.update();
    (app, entity)
}

fn seen(app: &App) -> Vec<EffectReportKind> {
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

#[test]
fn changes_and_the_countdown_are_announced_in_the_order_they_happened() {
    let (mut app, entity) = app(plugin());

    run(&mut app, move |mut effects: EffectsMut| {
        assert!(effects.apply(entity, Effect::Poison));
        assert!(effects.apply(entity, Effect::Poison));
    });
    for _ in 0..8 {
        app.update();
    }

    assert_eq!(seen(&app), [Applied, Refreshed, Ticked, Ticked, Expired]);
    assert!(app.world().get::<Effects>(entity).unwrap().is_empty());
}

#[test]
fn a_loaded_effect_waits_for_definitions_that_come_later() {
    let (mut app, entity) = app(EffectsPlugin::without_defs());
    let mut loaded = Effects::default();
    let _ = loaded.apply(&defs(), Effect::Poison);
    app.world_mut().entity_mut(entity).insert(loaded.clone());
    run(&mut app, move |mut effects: EffectsMut| {
        assert!(!effects.apply(entity, Effect::Poison));
        assert!(!effects.remove(entity, &Effect::Poison));
    });
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(app.world().get::<Effects>(entity), Some(&loaded));
    assert_eq!(seen(&app), []);

    app.insert_resource(defs());
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(seen(&app), [Ticked, Ticked, Expired]);
}

#[test]
fn a_system_after_the_set_reads_a_tick_in_the_same_step() {
    #[derive(Resource, Default)]
    struct TicksSeen(u32);

    let (mut app, entity) = app_with(plugin(), |app| {
        app.init_resource::<TicksSeen>().add_systems(
            FixedUpdate,
            (|mut messages: MessageReader<EffectMessage>,
              effects: Query<&Effects>,
              mut ticks: ResMut<TicksSeen>| {
                for message in messages.read() {
                    if message.report.kind == Ticked {
                        let effect = effects.get(message.entity).unwrap();
                        let left = effect.get(&Effect::Poison).and_then(|e| e.remaining());
                        // The second tick comes together with the end.
                        assert!(left.is_none_or(|left| (left - 0.5).abs() < 0.01));
                        ticks.0 += 1;
                    }
                }
            })
            .after(EffectsSystems),
        );
    });

    run(&mut app, move |mut effects: EffectsMut| {
        effects.apply(entity, Effect::Poison);
    });
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(app.world().resource::<TicksSeen>().0, 2);
}

#[test]
fn a_manual_plugin_waits_for_the_game() {
    let (mut app, entity) = app(plugin().manual());
    run(&mut app, move |mut effects: EffectsMut| {
        effects.apply(entity, Effect::Poison);
    });
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(seen(&app), [Applied]);

    run(&mut app, move |mut effects: EffectsMut| {
        assert!(effects.change(entity, |effects, defs| effects.advance(defs, 1.0)));
    });
    app.update();
    assert_eq!(seen(&app), [Applied, Ticked, Ticked, Expired]);
}

#[test]
fn it_counts_down_in_the_schedule_it_is_given() {
    let (mut app, entity) = app(plugin().in_schedule(PostUpdate));
    run(&mut app, move |mut effects: EffectsMut| {
        effects.apply(entity, Effect::Poison);
    });
    // Four frames of a quarter of a second, and one to read about the last.
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(seen(&app), [Applied, Ticked, Ticked, Expired]);
}

#[test]
fn nothing_happens_to_an_entity_that_is_gone_or_has_no_effects_or_for_an_unknown_effect() {
    let (mut app, entity) = app(plugin());
    let bare = app.world_mut().spawn_empty().id();
    let gone = app.world_mut().spawn(Effects::default()).id();
    app.world_mut().despawn(gone);

    run(&mut app, move |mut effects: EffectsMut| {
        assert!(!effects.apply(bare, Effect::Poison));
        assert!(!effects.apply(gone, Effect::Poison));
        assert!(!effects.apply(entity, Effect::Undefined));
        assert!(!effects.remove(entity, &Effect::Poison));
        assert!(effects.get(gone).is_none());
        assert!(effects.get(entity).is_some_and(Effects::is_empty));
    });
    app.update();
    assert_eq!(seen(&app), []);
}

#[test]
fn an_entity_despawned_with_effects_leaves_readable_messages() {
    let (mut app, entity) = app(plugin());
    run(&mut app, move |mut effects: EffectsMut| {
        effects.apply(entity, Effect::Poison);
        effects.remove(entity, &Effect::Poison);
    });
    app.world_mut().despawn(entity);
    app.update();
    assert_eq!(seen(&app), [Applied, Removed]);
}

#[test]
fn only_what_is_reported_counts_as_a_change() {
    #[derive(Resource, Default)]
    struct Changes(u32);

    let (mut app, entity) = app(plugin().in_schedule(PreUpdate));
    app.init_resource::<Changes>().add_systems(
        Last,
        |changed: Query<(), Changed<Effects>>, mut changes: ResMut<Changes>| {
            changes.0 += changed.iter().count() as u32;
        },
    );
    app.update();
    app.world_mut().resource_mut::<Changes>().0 = 0;

    run(&mut app, move |mut effects: EffectsMut| {
        effects.apply(entity, Effect::Poison);
    });
    for _ in 0..8 {
        app.update();
    }

    // Applied, a tick, and a tick with the end. The other frames only move the clock.
    assert_eq!(app.world().resource::<Changes>().0, 3);
}

#[test]
fn an_inspector_can_see_the_effects_of_an_id_that_derives_reflect() {
    #[derive(bevy_reflect::Reflect, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Seen {
        Glow,
    }

    let mut app = App::new();
    app.register_type::<ouranos_effects::Effects<Seen>>();
    let defs = EffectDefs::new([(Seen::Glow, EffectDef::lasting())]).unwrap();
    let mut effects = ouranos_effects::Effects::<Seen>::default();
    let _ = effects.apply(&defs, Seen::Glow);
    let effects: &dyn bevy_reflect::PartialReflect = &effects;
    assert!(format!("{effects:?}").contains("Glow"));
}
