//! The plugin: changing standings from any system, and announcing every one that moved.
#![cfg(feature = "bevy")]
#![allow(clippy::unwrap_used)]

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_ecs::system::RunSystemOnce;
use ouranos_reputation::{ReputationPlugin, ScopeDef};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Scope {
    Oakham,
    Mira,
    Tobin,
    /// Has no rules at first.
    Stranger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    Neutral,
    Friendly,
}

type Reputation = ouranos_reputation::Reputation<Scope>;
type ReputationDefs = ouranos_reputation::ReputationDefs<Scope, Tier>;
type ReputationMut<'w, 's> = ouranos_reputation::ReputationMut<'w, 's, Scope, Tier>;
type ReputationMessage = ouranos_reputation::ReputationMessage<Scope, Tier>;

/// Who, which scope, its standing and its tier, as each message had them.
#[derive(Resource, Default)]
struct Seen(Vec<(Entity, Scope, f32, Tier)>);

#[derive(Resource, Default)]
struct Changes(usize);

/// Reads in `Update`, as a game would, and counts what `Changed` sees.
fn app() -> (App, Entity) {
    let defs = ouranos_reputation::ReputationDefs::new([
        (Scope::Oakham, ScopeDef::top()),
        (Scope::Mira, ScopeDef::under(Scope::Oakham)),
        (Scope::Tobin, ScopeDef::under(Scope::Oakham)),
    ])
    .unwrap()
    .with_tiers([(Tier::Neutral, 0.0), (Tier::Friendly, 10.0)])
    .unwrap();

    let mut app = App::new();
    app.add_plugins(ReputationPlugin::new(defs))
        .init_resource::<Seen>()
        .init_resource::<Changes>()
        .add_systems(
            Update,
            |mut messages: MessageReader<ReputationMessage>,
             changed: Query<(), Changed<Reputation>>,
             mut seen: ResMut<Seen>,
             mut changes: ResMut<Changes>| {
                for ReputationMessage { entity, report } in messages.read() {
                    let seen = &mut seen.0;
                    seen.push((*entity, report.id, report.after, report.tier_after));
                }
                changes.0 += changed.iter().count();
            },
        );
    let entity = app.world_mut().spawn(Reputation::default()).id();
    app.update();
    app.world_mut().resource_mut::<Changes>().0 = 0;
    (app, entity)
}

fn run<M>(app: &mut App, system: impl IntoSystem<(), (), M> + 'static) {
    app.world_mut().run_system_once(system).unwrap();
    app.update();
}

#[test]
fn nothing_changes_until_the_definitions_are_there() {
    let mut app = App::new();
    app.add_plugins(ReputationPlugin::<Scope, Tier>::without_defs());
    let entity = app.world_mut().spawn(Reputation::default()).id();
    run(&mut app, move |mut reputation: ReputationMut| {
        assert!(!reputation.change(entity, Scope::Mira, 8.0));
        assert!(!reputation.pin(entity, Scope::Mira, 8.0));
        assert_eq!(reputation.get(entity), Some(&Reputation::default()));
    });

    let defs = ouranos_reputation::ReputationDefs::new([(Scope::Mira, ScopeDef::top())]);
    let tiers = [(Tier::Neutral, 0.0)];
    app.insert_resource(defs.unwrap().with_tiers(tiers).unwrap());
    run(&mut app, move |mut reputation: ReputationMut| {
        assert!(reputation.change(entity, Scope::Mira, 8.0));
    });
}

#[test]
fn changes_and_pins_are_announced_in_the_order_they_happened() {
    let (mut app, entity) = app();

    run(&mut app, move |mut reputation: ReputationMut| {
        assert!(reputation.change(entity, Scope::Mira, 8.0));
        assert!(reputation.pin(entity, Scope::Tobin, 12.0));
        assert!(reputation.change(entity, Scope::Oakham, 6.0));
        assert!(reputation.unpin(entity, &Scope::Tobin));
    });

    let expected = [
        (entity, Scope::Mira, 8.0, Tier::Neutral),
        (entity, Scope::Oakham, 4.0, Tier::Neutral),
        (entity, Scope::Tobin, 12.0, Tier::Friendly),
        (entity, Scope::Oakham, 10.0, Tier::Friendly),
        (entity, Scope::Mira, 11.0, Tier::Friendly),
        (entity, Scope::Tobin, 3.0, Tier::Neutral),
    ];
    assert_eq!(app.world().resource::<Seen>().0, expected);
}

#[test]
fn every_entity_has_a_reputation_of_its_own() {
    let (mut app, first) = app();
    let second = app.world_mut().spawn(Reputation::default()).id();

    run(&mut app, move |mut reputation: ReputationMut| {
        reputation.change(second, Scope::Mira, 8.0);
        assert_eq!(reputation.get(first), Some(&Reputation::default()));
        assert_ne!(reputation.get(second), Some(&Reputation::default()));
    });

    let who = &app.world().resource::<Seen>().0;
    assert!(who.len() == 2 && who.iter().all(|seen| seen.0 == second));
}

#[test]
fn a_change_made_in_answer_to_another_is_announced_once_and_after_it() {
    let (mut app, entity) = app();
    app.add_systems(
        PostUpdate,
        |mut params: ParamSet<(MessageReader<ReputationMessage>, ReputationMut)>| {
            let mut answers: Vec<_> = params.p0().read().cloned().collect();
            answers.retain(|message| message.report.id == Scope::Mira);
            for message in answers {
                params.p1().change(message.entity, Scope::Tobin, -4.0);
            }
        },
    );

    run(&mut app, move |mut reputation: ReputationMut| {
        reputation.change(entity, Scope::Mira, 8.0);
    });
    for _ in 0..3 {
        app.update();
    }

    let seen = app.world().resource::<Seen>().0.iter();
    let seen: Vec<_> = seen.map(|seen| (seen.1, seen.2)).collect();
    let expected = [
        (Scope::Mira, 8.0),
        (Scope::Oakham, 4.0),
        (Scope::Tobin, -4.0),
        (Scope::Oakham, 2.0),
    ];
    assert_eq!(seen, expected);
}

#[test]
fn nothing_happens_to_an_entity_that_is_gone_or_has_no_reputation_or_for_an_unknown_scope() {
    let (mut app, entity) = app();
    let bare = app.world_mut().spawn_empty().id();
    let gone = app.world_mut().spawn(Reputation::default()).id();
    app.world_mut().despawn(gone);

    run(&mut app, move |mut reputation: ReputationMut| {
        for entity in [bare, gone] {
            assert!(!reputation.change(entity, Scope::Mira, 8.0));
            assert!(!reputation.pin(entity, Scope::Mira, 8.0));
            assert!(!reputation.unpin(entity, &Scope::Mira));
            assert!(reputation.get(entity).is_none());
        }
        assert!(!reputation.change(entity, Scope::Stranger, 8.0));
        assert!(!reputation.pin(entity, Scope::Stranger, 8.0));
    });
    assert_eq!(app.world().resource::<Seen>().0, []);
}

#[test]
fn an_entity_despawned_after_a_change_leaves_readable_messages() {
    let (mut app, entity) = app();
    run(
        &mut app,
        move |mut reputation: ReputationMut, mut commands: Commands| {
            reputation.change(entity, Scope::Mira, 8.0);
            commands.entity(entity).despawn();
        },
    );
    assert_eq!(app.world().resource::<Seen>().0.len(), 2);
}

#[test]
fn a_scope_can_be_added_while_the_game_runs() {
    let (mut app, entity) = app();
    run(&mut app, move |mut reputation: ReputationMut| {
        reputation.change(entity, Scope::Oakham, 20.0);
    });
    run(
        &mut app,
        |mut defs: ResMut<ReputationDefs>, player: Single<&Reputation>| {
            let stranger = ScopeDef::under(Scope::Oakham);
            defs.add(Scope::Stranger, stranger).unwrap();
            assert!(player.tier(&defs, &Scope::Stranger) >= Tier::Friendly);
        },
    );
    run(&mut app, move |mut reputation: ReputationMut| {
        assert!(reputation.change(entity, Scope::Stranger, 1.0));
    });
}

#[test]
fn only_what_is_recorded_counts_as_a_change() {
    let (mut app, entity) = app();
    let changes = |app: &App| app.world().resource::<Changes>().0;

    run(&mut app, move |mut reputation: ReputationMut| {
        reputation.change(entity, Scope::Mira, 0.0);
        reputation.change(entity, Scope::Mira, f32::NAN);
        reputation.unpin(entity, &Scope::Mira);
    });
    assert_eq!(changes(&app), 0);

    run(&mut app, move |mut reputation: ReputationMut| {
        for scope in [Scope::Oakham, Scope::Mira, Scope::Tobin] {
            reputation.pin(entity, scope, 5.0);
        }
    });
    assert_eq!(changes(&app), 1);

    // Behind the pins no standing moves, but a save has to have it.
    run(&mut app, move |mut reputation: ReputationMut| {
        assert!(!reputation.change(entity, Scope::Mira, 8.0));
    });
    assert_eq!(changes(&app), 2);
}

#[test]
fn a_game_without_tiers_never_mentions_them() {
    type Reputation = ouranos_reputation::Reputation<&'static str>;
    type ReputationDefs = ouranos_reputation::ReputationDefs<&'static str>;
    type ReputationMut<'w, 's> = ouranos_reputation::ReputationMut<'w, 's, &'static str>;
    type ReputationMessage = ouranos_reputation::ReputationMessage<&'static str>;

    let defs = ReputationDefs::new([("mira", ScopeDef::top())]).unwrap();
    let mut app = App::new();
    app.add_plugins(ReputationPlugin::new(defs));
    let entity = app.world_mut().spawn(Reputation::default()).id();
    run(&mut app, move |mut reputation: ReputationMut| {
        reputation.change(entity, "mira", 8.0);
    });
    run(
        &mut app,
        |mut messages: MessageReader<ReputationMessage>| {
            let reports: Vec<_> = messages.read().map(|message| message.report).collect();
            assert_eq!((reports[0].before, reports[0].after), (0.0, 8.0));
        },
    );
}

#[test]
fn an_inspector_can_see_the_changes_of_an_id_that_derives_reflect() {
    #[derive(bevy_reflect::Reflect, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Seen {
        Mira,
    }

    let mut app = App::new();
    app.register_type::<ouranos_reputation::Reputation<Seen>>();
    let defs = ouranos_reputation::ReputationDefs::new([(Seen::Mira, ScopeDef::top())]).unwrap();
    let mut reputation = ouranos_reputation::Reputation::<Seen>::default();
    let _ = reputation.change(&defs, Seen::Mira, 8.0);
    let reputation: &dyn bevy_reflect::PartialReflect = &reputation;
    assert!(format!("{reputation:?}").contains("Mira"));
}
