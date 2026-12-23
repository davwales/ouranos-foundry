//! What a good or a bad deed does to everyone around it, drawn as a tree.

use bevy::prelude::*;
use demos::{Log, Readout, demo, palette};
use ouranos_reputation::{ReputationPlugin, ScopeDef};

const CARD: Vec2 = Vec2::new(150.0, 84.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Scope {
    Vale,
    Oakham,
    Saltmere,
    Mira,
    Tobin,
    Ysolde,
    /// Nobody knows of her until N is pressed.
    Stranger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    Hostile,
    Neutral,
    Friendly,
}

type Reputation = ouranos_reputation::Reputation<Scope>;
type ReputationDefs = ouranos_reputation::ReputationDefs<Scope, Tier>;
type ReputationMut<'w, 's> = ouranos_reputation::ReputationMut<'w, 's, Scope, Tier>;
type ReputationMessage = ouranos_reputation::ReputationMessage<Scope, Tier>;

impl Scope {
    fn position(self) -> Vec2 {
        let (x, y) = match self {
            Self::Vale => (-60.0, 130.0),
            Self::Oakham => (-250.0, -10.0),
            Self::Saltmere => (130.0, -10.0),
            Self::Mira => (-345.0, -150.0),
            Self::Tobin => (-155.0, -150.0),
            Self::Ysolde => (35.0, -150.0),
            Self::Stranger => (225.0, -150.0),
        };
        Vec2::new(x, y)
    }
}

impl Tier {
    fn color(self) -> Color {
        match self {
            Self::Hostile => palette::ENEMY,
            Self::Neutral => palette::MUTED,
            Self::Friendly => palette::FRIEND,
        }
    }
}

#[derive(Resource)]
struct Selected(Scope);

/// One scope in the tree.
#[derive(Component)]
struct Card {
    scope: Scope,
    /// How far its standing moved the last time.
    moved: f32,
    /// Runs from 1 to 0 after that. It starts above 1 to wait for its turn.
    glow: f32,
}

fn main() {
    let defs = ouranos_reputation::ReputationDefs::new([
        (Scope::Vale, ScopeDef::top()),
        (Scope::Oakham, ScopeDef::under(Scope::Vale)),
        (Scope::Saltmere, ScopeDef::under(Scope::Vale).base(-12.0)),
        (Scope::Mira, ScopeDef::under(Scope::Oakham)),
        (Scope::Tobin, ScopeDef::under(Scope::Oakham)),
        (Scope::Ysolde, ScopeDef::under(Scope::Saltmere)),
    ])
    .expect("the scopes are defined above")
    .with_tiers([
        (Tier::Hostile, -50.0),
        (Tier::Neutral, -5.0),
        (Tier::Friendly, 5.0),
    ])
    .expect("the tiers are in order");

    demo(
        "Reputation",
        "Arrows  choose who\n\
         G  a good deed: +8, and half as much at each step up or down\n\
         B  a bad deed: -8\n\
         P  pin at 10: friendly whatever you do, until you press P again\n\
         N  a stranger moves to Saltmere, and has heard about you",
    )
    .add_plugins(ReputationPlugin::new(defs))
    .insert_resource(Selected(Scope::Mira))
    .add_systems(Startup, setup)
    .add_systems(
        Update,
        (
            select,
            act,
            welcome_stranger,
            react,
            draw_cards,
            draw_lines,
            read_out,
        )
            .chain(),
    )
    .run();
}

fn setup(mut commands: Commands, defs: Res<ReputationDefs>) {
    commands.spawn(Camera2d);
    commands.spawn(Reputation::default());
    for (scope, _) in defs.iter() {
        commands.spawn(card(*scope));
    }
}

fn card(scope: Scope) -> impl Bundle {
    (
        Card {
            scope,
            moved: 0.0,
            glow: 0.0,
        },
        Sprite::from_color(palette::SURFACE, CARD),
        Transform::from_translation(scope.position().extend(0.0)),
        children![(
            Text2d::default(),
            TextFont::from_font_size(16.0),
            TextColor(palette::TEXT),
            TextLayout::justify(Justify::Center),
            Transform::from_xyz(0.0, 0.0, 1.0),
        )],
    )
}

/// Goes to the nearest card in the direction of the arrow.
fn select(keys: Res<ButtonInput<KeyCode>>, cards: Query<&Card>, mut selected: ResMut<Selected>) {
    let arrows = [
        (KeyCode::ArrowUp, Vec2::Y),
        (KeyCode::ArrowDown, Vec2::NEG_Y),
        (KeyCode::ArrowLeft, Vec2::NEG_X),
        (KeyCode::ArrowRight, Vec2::X),
    ];
    for (key, direction) in arrows {
        if !keys.just_pressed(key) {
            continue;
        }
        let from = selected.0.position();
        let distance = |scope: Scope| {
            let way = scope.position() - from;
            let ahead = way.dot(direction);
            (ahead > 1.0).then(|| ahead + 3.0 * way.perp_dot(direction).abs())
        };
        let nearest = cards
            .iter()
            .filter_map(|card| Some((card.scope, distance(card.scope)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((scope, _)) = nearest {
            selected.0 = scope;
        }
    }
}

fn act(
    keys: Res<ButtonInput<KeyCode>>,
    selected: Res<Selected>,
    player: Single<Entity, With<Reputation>>,
    mut reputation: ReputationMut,
    mut log: ResMut<Log>,
) {
    let scope = selected.0;
    for (key, amount) in [(KeyCode::KeyG, 8.0), (KeyCode::KeyB, -8.0)] {
        if keys.just_pressed(key) {
            log.add(format!("{amount:+} at {scope:?}"));
            reputation.change(*player, scope, amount);
        }
    }
    if keys.just_pressed(KeyCode::KeyP) {
        let is_pinned = reputation
            .get(*player)
            .is_some_and(|reputation| reputation.pinned(&scope).is_some());
        if is_pinned {
            log.add(format!("{scope:?} let go"));
            reputation.unpin(*player, &scope);
        } else {
            log.add(format!("{scope:?} pinned"));
            reputation.pin(*player, scope, 10.0);
        }
    }
}

fn welcome_stranger(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut defs: ResMut<ReputationDefs>,
    mut log: ResMut<Log>,
) {
    if !keys.just_pressed(KeyCode::KeyN) {
        return;
    }
    match defs.add(Scope::Stranger, ScopeDef::under(Scope::Saltmere)) {
        Ok(()) => {
            commands.spawn(card(Scope::Stranger));
            log.add("a stranger moves in");
        }
        Err(error) => log.add(error.to_string()),
    }
}

fn react(
    mut messages: MessageReader<ReputationMessage>,
    mut cards: Query<&mut Card>,
    mut log: ResMut<Log>,
) {
    for (turn, ReputationMessage { report, .. }) in messages.read().enumerate() {
        let mut line = format!("{:?} {:.1} > {:.1}", report.id, report.before, report.after);
        if report.tier_after != report.tier_before {
            line += &format!(", now {:?}", report.tier_after);
        }
        log.add(line);

        for mut card in &mut cards {
            if card.scope == report.id {
                card.moved = report.after - report.before;
                card.glow = 1.0 + 0.15 * turn as f32;
            }
        }
    }
}

fn draw_cards(
    time: Res<Time>,
    defs: Res<ReputationDefs>,
    player: Single<&Reputation>,
    mut cards: Query<(&mut Card, &mut Sprite, &Children)>,
    mut texts: Query<&mut Text2d>,
) {
    for (mut card, mut sprite, children) in &mut cards {
        card.glow = (card.glow - time.delta_secs() / 1.5).max(0.0);
        let glow = if card.glow > 1.0 { 0.0 } else { card.glow };

        let tier = player.tier(&defs, &card.scope);
        sprite.color = palette::SURFACE.mix(&tier.color(), 0.25 + 0.5 * glow);

        let standing = player.standing(&defs, &card.scope);
        let moved = if glow > 0.0 {
            format!("  ({:+.1})", card.moved)
        } else {
            String::new()
        };
        for child in children {
            if let Ok(mut text) = texts.get_mut(*child) {
                text.0 = format!("{:?}\n{standing:.1}{moved}\n{tier:?}", card.scope);
            }
        }
    }
}

fn draw_lines(
    mut gizmos: Gizmos,
    defs: Res<ReputationDefs>,
    selected: Res<Selected>,
    player: Single<&Reputation>,
) {
    for (scope, def) in defs.iter() {
        let at = scope.position();
        if let Some(parent) = def.parent {
            let top = at + Vec2::Y * CARD.y / 2.0;
            let bottom = parent.position() - Vec2::Y * CARD.y / 2.0;
            gizmos.line_2d(top, bottom, palette::MUTED);
        }
        if player.pinned(scope).is_some() {
            gizmos.rect_2d(at, CARD + 4.0, palette::ACCENT);
        }
        if *scope == selected.0 {
            gizmos.rect_2d(at, CARD + 14.0, palette::TEXT);
        }
    }
}

fn read_out(
    defs: Res<ReputationDefs>,
    selected: Res<Selected>,
    player: Single<&Reputation>,
    mut readout: ResMut<Readout>,
) {
    let scope = selected.0;
    let price = if player.tier(&defs, &scope) >= Tier::Friendly {
        "5, because it is at least friendly"
    } else {
        "10"
    };
    let pinned = if player.pinned(&scope).is_some() {
        ", pinned"
    } else {
        ""
    };
    readout.0 = format!("{scope:?}{pinned}\nBread costs {price}");
}
