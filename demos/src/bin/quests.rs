//! A quest log: quests that share goals, one that follows another, one that can be lost, and an
//! achievement.

use bevy::prelude::*;
use demos::{Log, Readout, demo, palette};
use ouranos_quests::{Id, QuestDef, QuestReportKind, QuestsPlugin};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Quest {
    Wolves,
    Hides,
    Orchard,
    Roof,
    Lamb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Achievement {
    Hunter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Goal {
    DefeatWolf,
    DefeatBoar,
    DefeatAny,
    HoldGold,
    TalkToElder,
}

type Quests = ouranos_quests::Quests<Quest, Goal>;
type QuestDefs = ouranos_quests::QuestDefs<Quest, Goal>;
type QuestsMut<'w, 's> = ouranos_quests::QuestsMut<'w, 's, Quest, Goal>;
type QuestMessage = ouranos_quests::QuestMessage<Quest, Goal>;

type Achievements = ouranos_quests::Quests<Achievement, Goal>;
type AchievementDefs = ouranos_quests::QuestDefs<Achievement, Goal>;
type AchievementsMut<'w, 's> = ouranos_quests::QuestsMut<'w, 's, Achievement, Goal>;
type AchievementMessage = ouranos_quests::QuestMessage<Achievement, Goal>;

impl Quest {
    fn title(self) -> &'static str {
        match self {
            Self::Wolves => "Wolves at the gate",
            Self::Hides => "Hides for the tanner",
            Self::Orchard => "Boars in the orchard",
            Self::Roof => "A new roof",
            Self::Lamb => "Keep the lamb alive",
        }
    }

    fn next(self) -> Option<Self> {
        (self == Self::Wolves).then_some(Self::Orchard)
    }
}

impl Goal {
    fn text(self) -> &'static str {
        match self {
            Self::DefeatWolf => "Defeat wolves",
            Self::DefeatBoar => "Defeat boars",
            Self::DefeatAny => "Defeat anything",
            Self::HoldGold => "Hold gold",
            Self::TalkToElder => "Talk to the elder",
        }
    }
}

#[derive(Component)]
struct Purse(f32);

#[derive(Component)]
struct QuestLog;

fn main() {
    let quests = QuestDefs::new([
        (
            Quest::Wolves,
            QuestDef::new([(Goal::DefeatWolf, 3.0), (Goal::TalkToElder, 1.0)]),
        ),
        (
            Quest::Hides,
            QuestDef::new([(Goal::DefeatWolf, 2.0), (Goal::DefeatBoar, 2.0)]),
        ),
        (
            Quest::Orchard,
            QuestDef::new([(Goal::DefeatBoar, 3.0), (Goal::TalkToElder, 1.0)]),
        ),
        (Quest::Roof, QuestDef::new([(Goal::HoldGold, 200.0)])),
        (Quest::Lamb, QuestDef::new([(Goal::DefeatWolf, 5.0)])),
    ])
    .expect("the quests are defined above");
    let hunter = QuestDef::new([(Goal::DefeatAny, 8.0)]);
    let achievements = AchievementDefs::new([(Achievement::Hunter, hunter)])
        .expect("the achievement is defined above");

    demo(
        "Quests",
        "W  defeat a wolf: moves two quests\n\
         B  defeat a boar\n\
         E  talk to the elder\n\
         G  find 30 gold\n\
         S  spend 30 gold: the bar stays\n\
         A  abandon the roof, or start it again\n\
         D  the lamb dies, or there is a new one\n\
         \n\
         Three wolves and a talk to the elder\n\
         start a new quest. 8 of anything\n\
         unlock the achievement.",
    )
    .add_plugins((QuestsPlugin::new(quests), QuestsPlugin::new(achievements)))
    .add_systems(Startup, (setup, first_quests).chain())
    .add_systems(
        Update,
        (keys, react, next_quest, draw_log, read_out).chain(),
    )
    .run();
}

fn setup(mut commands: Commands, defs: Res<AchievementDefs>) {
    commands.spawn(Camera2d);

    let mut achievements = Achievements::default();
    let _ = achievements.start_all(&defs);
    commands.spawn((Quests::default(), achievements, Purse(0.0)));

    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: px(62),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_child((
            QuestLog,
            Node {
                width: px(400),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                ..default()
            },
        ));
}

fn first_quests(mut quests: QuestsMut, player: Single<Entity, With<Quests>>) {
    for quest in [Quest::Wolves, Quest::Hides, Quest::Roof, Quest::Lamb] {
        quests.start(*player, quest);
    }
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut quests: QuestsMut,
    mut achievements: AchievementsMut,
    mut player: Single<(Entity, &mut Purse)>,
) {
    let (player, purse) = &mut *player;
    let deeds: [(KeyCode, &[Goal]); 3] = [
        (KeyCode::KeyW, &[Goal::DefeatWolf, Goal::DefeatAny]),
        (KeyCode::KeyB, &[Goal::DefeatBoar, Goal::DefeatAny]),
        (KeyCode::KeyE, &[Goal::TalkToElder]),
    ];
    for (key, goals) in deeds {
        if keys.just_pressed(key) {
            for goal in goals {
                quests.count(*player, goal, 1.0);
                achievements.count(*player, goal, 1.0);
            }
        }
    }

    if keys.just_pressed(KeyCode::KeyG) {
        purse.0 += 30.0;
    }
    if keys.just_pressed(KeyCode::KeyS) {
        purse.0 = (purse.0 - 30.0).max(0.0);
    }
    if keys.just_pressed(KeyCode::KeyA) && !quests.abandon(*player, &Quest::Roof) {
        quests.start(*player, Quest::Roof);
    }
    if keys.just_pressed(KeyCode::KeyD) && !quests.fail(*player, &Quest::Lamb) {
        quests.forget(*player, &Quest::Lamb);
        quests.start(*player, Quest::Lamb);
    }
    quests.reach(*player, &Goal::HoldGold, purse.0);
}

fn react(
    mut quests: MessageReader<QuestMessage>,
    mut achievements: MessageReader<AchievementMessage>,
    mut purses: Query<&mut Purse>,
    mut log: ResMut<Log>,
) {
    for QuestMessage { entity, report } in quests.read() {
        let title = report.id.title();
        log.add(match &report.kind {
            QuestReportKind::Started => format!("{title}: started"),
            QuestReportKind::Progressed(goal, progress) => {
                format!("{} {}/{}", goal.text(), progress.value, progress.target)
            }
            QuestReportKind::GoalDone(goal) => format!("{}: done", goal.text()),
            QuestReportKind::Completed => format!("{title}: completed, +50 gold"),
            QuestReportKind::Failed => format!("{title}: failed"),
            QuestReportKind::Abandoned => format!("{title}: abandoned"),
            QuestReportKind::Forgotten => format!("{title}: can be done again"),
        });
        if report.kind == QuestReportKind::Completed
            && let Ok(mut purse) = purses.get_mut(*entity)
        {
            purse.0 += 50.0;
        }
    }
    for AchievementMessage { report, .. } in achievements.read() {
        if report.kind == QuestReportKind::Completed {
            log.add(format!("Achievement: {:?}!", report.id));
        }
    }
}

fn next_quest(mut params: ParamSet<(MessageReader<QuestMessage>, QuestsMut)>) {
    let next: Vec<_> = params
        .p0()
        .read()
        .filter(|message| message.report.kind == QuestReportKind::Completed)
        .filter_map(|message| Some((message.entity, message.report.id.next()?)))
        .collect();
    for (player, quest) in next {
        params.p1().start(player, quest);
    }
}

fn draw_log(
    mut commands: Commands,
    log: Single<Entity, With<QuestLog>>,
    player: Single<(&Quests, &Achievements), Or<(Changed<Quests>, Changed<Achievements>)>>,
    quest_defs: Res<QuestDefs>,
    achievement_defs: Res<AchievementDefs>,
) {
    let (quests, achievements) = *player;
    commands
        .entity(*log)
        .despawn_children()
        .with_children(|log| {
            let ended = quests.completed().chain(quests.failed());
            for quest in quests.active().chain(ended) {
                draw_quest(log, quest.title(), quests, &quest_defs, quest);
            }
            log.spawn((
                Text::new("Achievements"),
                TextFont::from_font_size(16.0),
                TextColor(palette::MUTED),
            ));
            for (id, _) in achievement_defs.iter() {
                let title = format!("{id:?}");
                draw_quest(log, &title, achievements, &achievement_defs, id);
            }
        });
}

fn draw_quest<Q: Id>(
    log: &mut ChildSpawnerCommands,
    title: &str,
    quests: &ouranos_quests::Quests<Q, Goal>,
    defs: &ouranos_quests::QuestDefs<Q, Goal>,
    id: &Q,
) {
    let ended = if quests.is_completed(id) {
        Some(("done", palette::FRIEND))
    } else if quests.is_failed(id) {
        Some(("failed", palette::ENEMY))
    } else {
        None
    };
    log.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            padding: px(12).all(),
            row_gap: px(6),
            ..default()
        },
        BackgroundColor(palette::SURFACE.with_alpha(if ended.is_some() { 0.4 } else { 1.0 })),
    ))
    .with_children(|card| {
        card.spawn((
            Text::new(match ended {
                Some((how, _)) => format!("{title}: {how}"),
                None => title.to_owned(),
            }),
            TextFont::from_font_size(18.0),
            TextColor(ended.map_or(palette::TEXT, |(_, color)| color)),
        ));
        if ended.is_some() {
            return;
        }
        for (goal, progress) in quests.progress(defs, id) {
            let color = if progress.is_done() {
                palette::FRIEND
            } else {
                palette::ACCENT
            };
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|line| {
                for text in [
                    goal.text().to_owned(),
                    format!("{}/{}", progress.value, progress.target),
                ] {
                    line.spawn((
                        Text::new(text),
                        TextFont::from_font_size(15.0),
                        TextColor(palette::MUTED),
                    ));
                }
            });
            card.spawn((
                Node {
                    height: px(5),
                    ..default()
                },
                BackgroundColor(palette::BACKGROUND),
            ))
            .with_child((
                Node {
                    width: percent(100.0 * progress.fraction()),
                    ..default()
                },
                BackgroundColor(color),
            ));
        }
    });
}

fn read_out(purse: Single<&Purse>, mut readout: ResMut<Readout>) {
    readout.0 = format!("Gold {}", purse.0);
}
