//! The plugin: announcing every change, and settling what was loaded.
#![cfg(feature = "bevy")]
#![allow(clippy::unwrap_used)]

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{LogLevel, ScheduleBuildSettings};
use bevy_ecs::system::RunSystemOnce;
use ouranos_quests::QuestReportKind::{
    Abandoned, Completed, Failed, Forgotten, GoalDone, Progressed, Started,
};
use ouranos_quests::{Progress, QuestDef, QuestReportKind, QuestsPlugin, QuestsSystems};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Quest {
    Wolves,
    Boars,
    Undefined,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Achievement {
    Hunter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Goal {
    DefeatWolf,
    DefeatBoar,
}

type Quests = ouranos_quests::Quests<Quest, Goal>;
type QuestDefs = ouranos_quests::QuestDefs<Quest, Goal>;
type QuestsMut<'w, 's> = ouranos_quests::QuestsMut<'w, 's, Quest, Goal>;
type QuestMessage = ouranos_quests::QuestMessage<Quest, Goal>;

type Achievements = ouranos_quests::Quests<Achievement, Goal>;
type AchievementDefs = ouranos_quests::QuestDefs<Achievement, Goal>;
type AchievementsMut<'w, 's> = ouranos_quests::QuestsMut<'w, 's, Achievement, Goal>;
type AchievementMessage = ouranos_quests::QuestMessage<Achievement, Goal>;

#[derive(Resource, Default)]
struct Seen(Vec<(Quest, QuestReportKind<Goal>)>);

fn defs(wolves: f32) -> QuestDefs {
    QuestDefs::new([
        (Quest::Wolves, QuestDef::new([(Goal::DefeatWolf, wolves)])),
        (Quest::Boars, QuestDef::new([(Goal::DefeatBoar, 2.0)])),
    ])
    .unwrap()
}

fn app(defs: QuestDefs) -> (App, Entity) {
    app_with(defs, |_| {})
}

/// Messages are read in `Update` as a game would. `first` adds systems ahead of the plugin's, so
/// that only what they say about order puts them after it.
fn app_with(defs: QuestDefs, first: impl FnOnce(&mut App)) -> (App, Entity) {
    app_of(QuestsPlugin::new(defs), first)
}

fn app_of(plugin: QuestsPlugin<Quest, Goal>, first: impl FnOnce(&mut App)) -> (App, Entity) {
    let mut app = App::new();
    // An order that only happens to be right today is an error.
    app.edit_schedule(FixedUpdate, |schedule| {
        schedule.set_build_settings(ScheduleBuildSettings {
            ambiguity_detection: LogLevel::Error,
            ..Default::default()
        });
    });
    first(&mut app);
    app.add_plugins(plugin).init_resource::<Seen>().add_systems(
        Update,
        |mut messages: MessageReader<QuestMessage>, mut seen: ResMut<Seen>| {
            let messages = messages.read().cloned();
            seen.0
                .extend(messages.map(|m| (m.report.id, m.report.kind)));
        },
    );
    let entity = app.world_mut().spawn(Quests::default()).id();
    (app, entity)
}

/// One fixed step, and then the rest of the frame.
fn step(app: &mut App) {
    app.world_mut().run_schedule(FixedUpdate);
    app.update();
}

fn seen(app: &mut App) -> Vec<(Quest, QuestReportKind<Goal>)> {
    std::mem::take(&mut app.world_mut().resource_mut::<Seen>().0)
}

fn run<M>(app: &mut App, system: impl IntoSystem<(), (), M> + 'static) {
    app.world_mut().run_system_once(system).unwrap();
}

/// What a save has of someone who defeated this many wolves of many, and no boar.
fn saved(wolves: f32) -> Quests {
    let mut quests = Quests::default();
    let before = defs(100.0);
    let _ = quests.start(&before, Quest::Wolves);
    let _ = quests.start(&before, Quest::Boars);
    let _ = quests.count(&before, &Goal::DefeatWolf, wolves);
    quests
}

#[test]
fn a_loaded_quest_waits_for_definitions_that_come_later() {
    let (mut app, entity) = app_of(QuestsPlugin::without_defs(), |_| {});
    app.world_mut().entity_mut(entity).insert(saved(4.0));
    run(&mut app, move |mut quests: QuestsMut| {
        assert!(!quests.start(entity, Quest::Undefined));
        assert!(!quests.count(entity, &Goal::DefeatWolf, 1.0));
        assert!(!quests.abandon(entity, &Quest::Wolves));
    });
    step(&mut app);
    assert_eq!(app.world().get::<Quests>(entity), Some(&saved(4.0)));
    assert_eq!(seen(&mut app), []);

    app.insert_resource(defs(5.0));
    run(&mut app, move |mut quests: QuestsMut| {
        assert!(quests.count(entity, &Goal::DefeatWolf, 1.0));
    });
    step(&mut app);
    let progress = Progress {
        value: 5.0,
        target: 5.0,
    };
    assert_eq!(
        seen(&mut app),
        [
            (Quest::Wolves, Progressed(Goal::DefeatWolf, progress)),
            (Quest::Wolves, GoalDone(Goal::DefeatWolf)),
            (Quest::Wolves, Completed),
        ]
    );
}

#[test]
fn failing_and_forgetting_are_announced_too() {
    let (mut app, entity) = app(defs(2.0));
    run(&mut app, move |mut quests: QuestsMut| {
        assert!(quests.start(entity, Quest::Wolves));
        assert!(quests.fail(entity, &Quest::Wolves));
        assert!(!quests.start(entity, Quest::Wolves));
        assert!(quests.forget(entity, &Quest::Wolves));
        assert!(!quests.forget(entity, &Quest::Wolves));
        assert!(quests.start(entity, Quest::Wolves));
    });
    step(&mut app);
    let kinds: Vec<_> = seen(&mut app).into_iter().map(|(_, kind)| kind).collect();
    assert_eq!(kinds, [Started, Failed, Forgotten, Started]);
}

#[test]
fn every_change_is_announced_in_the_order_it_happened() {
    let (mut app, entity) = app(defs(2.0));

    run(&mut app, move |mut quests: QuestsMut| {
        assert!(quests.start(entity, Quest::Wolves));
        assert!(!quests.start(entity, Quest::Wolves));
        assert!(quests.start(entity, Quest::Boars));
        assert!(quests.count(entity, &Goal::DefeatWolf, 1.0));
        assert!(quests.abandon(entity, &Quest::Boars));
        assert!(!quests.reach(entity, &Goal::DefeatWolf, 1.0));
        assert!(quests.reach(entity, &Goal::DefeatWolf, 2.0));
    });
    step(&mut app);

    let wolves = |value| Progressed(Goal::DefeatWolf, Progress { value, target: 2.0 });
    assert_eq!(
        seen(&mut app),
        [
            (Quest::Wolves, Started),
            (Quest::Boars, Started),
            (Quest::Wolves, wolves(1.0)),
            (Quest::Boars, Abandoned),
            (Quest::Wolves, wolves(2.0)),
            (Quest::Wolves, GoalDone(Goal::DefeatWolf)),
            (Quest::Wolves, Completed),
        ]
    );
}

#[test]
fn a_loaded_quest_that_is_met_completes_on_the_next_step_and_only_once() {
    let (mut app, entity) = app(defs(3.0));

    // A target of 3, where the save has 5 done.
    app.world_mut().entity_mut(entity).insert(saved(5.0));
    app.update();
    assert_eq!(seen(&mut app), [], "loading reports nothing");

    step(&mut app);
    assert_eq!(seen(&mut app), [(Quest::Wolves, Completed)]);
    step(&mut app);
    assert_eq!(seen(&mut app), []);

    let quests = app.world().get::<Quests>(entity).unwrap();
    assert!(quests.is_completed(&Quest::Wolves));
    assert!(quests.is_active(&Quest::Boars));
}

#[test]
fn a_loaded_quest_that_is_no_longer_defined_is_abandoned_on_the_next_step() {
    let boars = [(Quest::Boars, QuestDef::new([(Goal::DefeatBoar, 2.0)]))];
    let (mut app, _) = app(QuestDefs::new(boars).unwrap());
    app.world_mut().spawn(saved(5.0));

    step(&mut app);
    step(&mut app);
    assert_eq!(seen(&mut app), [(Quest::Wolves, Abandoned)]);
}

#[test]
fn new_definitions_during_the_game_settle_too() {
    let (mut app, _) = app(defs(100.0));
    app.world_mut().spawn(saved(5.0));
    step(&mut app);
    assert_eq!(seen(&mut app), []);

    app.insert_resource(defs(5.0));
    step(&mut app);
    assert_eq!(seen(&mut app), [(Quest::Wolves, Completed)]);
}

#[test]
fn a_system_after_the_set_hears_of_it_in_the_same_step() {
    #[derive(Resource, Default)]
    struct Rewards(u32);

    let (mut app, _) = app_with(defs(3.0), |app| {
        app.init_resource::<Rewards>().add_systems(
            FixedUpdate,
            (|mut messages: MessageReader<QuestMessage>, mut rewards: ResMut<Rewards>| {
                rewards.0 += messages.read().count() as u32;
            })
            .after(QuestsSystems),
        );
    });
    app.world_mut().spawn(saved(5.0));

    app.world_mut().run_schedule(FixedUpdate);
    assert_eq!(app.world().resource::<Rewards>().0, 1);
}

#[test]
fn a_quest_can_start_the_next_one_when_it_completes() {
    fn next(mut params: ParamSet<(MessageReader<QuestMessage>, QuestsMut)>) {
        let completed: Vec<_> = params
            .p0()
            .read()
            .filter(|message| message.report.kind == Completed)
            .map(|message| (message.entity, message.report.id))
            .collect();
        for (entity, id) in completed {
            if id == Quest::Wolves {
                params.p1().start(entity, Quest::Boars);
            }
        }
    }

    let (mut app, entity) = app(defs(1.0));
    app.add_systems(PreUpdate, next);
    run(&mut app, move |mut quests: QuestsMut| {
        quests.start(entity, Quest::Wolves);
        quests.count(entity, &Goal::DefeatWolf, 1.0);
        quests.count(entity, &Goal::DefeatBoar, 1.0);
    });
    step(&mut app);

    let kinds = seen(&mut app);
    assert_eq!(
        kinds[kinds.len() - 2..],
        [(Quest::Wolves, Completed), (Quest::Boars, Started)]
    );
    // The boar came before the quest did.
    let quests = app.world().get::<Quests>(entity).unwrap();
    let (_, boars) = quests.progress(&defs(1.0), &Quest::Boars).next().unwrap();
    assert_eq!(boars.value, 0.0);
}

#[test]
fn achievements_run_beside_the_quests_on_the_same_goals() {
    let hunter = [(
        Achievement::Hunter,
        QuestDef::new([(Goal::DefeatWolf, 2.0)]),
    )];
    let hunter = AchievementDefs::new(hunter).unwrap();
    let (mut app, entity) = app_with(defs(5.0), move |app| {
        app.add_plugins(QuestsPlugin::new(hunter));
    });
    app.world_mut()
        .entity_mut(entity)
        .insert(Achievements::default());

    run(
        &mut app,
        move |mut quests: QuestsMut, mut achievements: AchievementsMut| {
            quests.start(entity, Quest::Wolves);
            assert!(achievements.change(entity, |all, defs| all.start_all(defs)));
            quests.count(entity, &Goal::DefeatWolf, 2.0);
            achievements.count(entity, &Goal::DefeatWolf, 2.0);
        },
    );
    step(&mut app);

    let unlocked = app.world().get::<Achievements>(entity).unwrap();
    assert!(unlocked.is_completed(&Achievement::Hunter));
    let messages = app.world().resource::<Messages<AchievementMessage>>();
    assert_eq!(messages.len(), 4);
    assert_eq!(seen(&mut app).len(), 2);
}

#[test]
fn nothing_happens_to_an_entity_that_is_gone_or_has_no_quests_or_for_an_unknown_quest() {
    let (mut app, entity) = app(defs(1.0));
    let bare = app.world_mut().spawn_empty().id();
    let gone = app.world_mut().spawn(Quests::default()).id();
    app.world_mut().despawn(gone);

    run(&mut app, move |mut quests: QuestsMut| {
        assert!(!quests.start(bare, Quest::Wolves));
        assert!(!quests.start(gone, Quest::Wolves));
        assert!(!quests.count(gone, &Goal::DefeatWolf, 1.0));
        assert!(!quests.start(entity, Quest::Undefined));
        assert!(!quests.abandon(entity, &Quest::Wolves));
        assert!(!quests.count(entity, &Goal::DefeatWolf, 1.0));
        assert!(quests.get(gone).is_none());
        assert!(quests.get(entity).is_some_and(|q| q.active().count() == 0));
    });
    step(&mut app);
    assert_eq!(seen(&mut app), []);
}

#[test]
fn an_entity_despawned_with_quests_leaves_readable_messages() {
    let (mut app, entity) = app(defs(1.0));
    run(&mut app, move |mut quests: QuestsMut| {
        quests.start(entity, Quest::Wolves);
    });
    app.world_mut().despawn(entity);
    step(&mut app);
    assert_eq!(seen(&mut app), [(Quest::Wolves, Started)]);
}

#[test]
fn only_what_is_reported_counts_as_a_change() {
    #[derive(Resource, Default)]
    struct Changes(u32);

    let (mut app, entity) = app(defs(10.0));
    app.init_resource::<Changes>()
        .add_systems(Update, move |mut quests: QuestsMut| {
            quests.reach(entity, &Goal::DefeatWolf, 4.0);
        })
        .add_systems(
            Last,
            |changed: Query<(), Changed<Quests>>, mut changes: ResMut<Changes>| {
                changes.0 += changed.iter().count() as u32;
            },
        );
    step(&mut app);
    app.world_mut().resource_mut::<Changes>().0 = 0;

    run(&mut app, move |mut quests: QuestsMut| {
        quests.start(entity, Quest::Wolves);
    });
    for _ in 0..5 {
        step(&mut app);
    }

    // Started and the first 4 wolves come in one frame. In the others nothing moves.
    assert_eq!(app.world().resource::<Changes>().0, 1);
}

#[test]
fn an_inspector_can_see_the_quests_of_ids_that_derive_reflect() {
    #[derive(bevy_reflect::Reflect, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Seen {
        Errand,
        Walk,
    }

    let mut app = App::new();
    app.register_type::<ouranos_quests::Quests<Seen, Seen>>();
    let walk = QuestDef::new([(Seen::Walk, 2.0)]);
    let defs = ouranos_quests::QuestDefs::new([(Seen::Errand, walk)]).unwrap();
    let mut quests = ouranos_quests::Quests::default();
    let _ = quests.start(&defs, Seen::Errand);
    let _ = quests.count(&defs, &Seen::Walk, 1.0);
    let quests: &dyn bevy_reflect::PartialReflect = &quests;
    let seen = format!("{quests:?}");
    assert!(seen.contains("Errand") && seen.contains("Walk"));
}
