//! Hurt, heal, kill and revive a few targets. The bars over their heads are this demo's own.

use bevy::prelude::*;
use demos::{Log, demo, palette};
use ouranos_health::{Health, HealthPlugin};

/// What the game wants to know about a change. Here it has no attacker to name.
#[derive(Clone, Copy, Debug)]
enum Cause {
    Sword,
    Fire,
    Blood,
}

type HealthMut<'w, 's> = ouranos_health::HealthMut<'w, 's, Cause>;
type HealthMessage = ouranos_health::HealthMessage<Cause>;

/// Someone to hurt. The vector is the size of their body.
#[derive(Component)]
struct Target(Vec2);

#[derive(Component)]
enum Part {
    Body,
    BarBack,
    BarFill,
}

/// Every target from left to right, and which one the keys are for.
#[derive(Resource)]
struct Targets {
    all: Vec<Entity>,
    chosen: usize,
}

const BAR_HEIGHT: f32 = 12.0;

fn main() {
    demo(
        "Health",
        "Left Right  choose a target\n\
         S  sword: 15 damage\n\
         F  fire: 25 damage to everyone\n\
         B  blood magic: pay 30 health, and what you really paid hurts the others\n\
         H  heal 20, but not the dead\n\
         K  kill, even the invulnerable\n\
         R  revive with 30 health\n\
         I  invulnerable, on and off: the bar is yellow\n\
         Up Down  maximum +50, -50\n\
         Backspace  everyone back to full",
    )
    .add_plugins(HealthPlugin::<Cause>::default())
    .add_systems(Startup, setup)
    .add_systems(Update, (choose, keys, tell, draw, mark).chain())
    .run();
}

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);

    let targets = [
        ("Goblin", 40.0, vec2(50.0, 60.0)),
        ("Knight", 100.0, vec2(60.0, 90.0)),
        ("Ogre", 200.0, vec2(100.0, 120.0)),
        ("Barrel", 25.0, vec2(50.0, 60.0)),
    ];
    let mut all = Vec::new();
    for (index, (name, max, size)) in targets.into_iter().enumerate() {
        let mut target = commands.spawn((
            Name::new(name),
            Target(size),
            Health::new(max),
            Transform::from_xyz(-440.0 + 200.0 * index as f32, -150.0, 0.0),
            Visibility::default(),
        ));
        target.with_children(|target| {
            target.spawn((
                Text2d::new(name),
                TextFont::from_font_size(16.0),
                TextColor(palette::MUTED),
                Transform::from_xyz(0.0, -24.0, 0.0),
            ));
            for part in [Part::Body, Part::BarBack, Part::BarFill] {
                target.spawn((part, Sprite::default()));
            }
        });
        all.push(target.id());
    }
    commands.insert_resource(Targets { all, chosen: 1 });
}

fn choose(keys: Res<ButtonInput<KeyCode>>, mut targets: ResMut<Targets>) {
    let count = targets.all.len();
    if keys.just_pressed(KeyCode::ArrowRight) {
        targets.chosen = (targets.chosen + 1) % count;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) {
        targets.chosen = (targets.chosen + count - 1) % count;
    }
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    targets: Res<Targets>,
    mut health: HealthMut,
    mut log: ResMut<Log>,
) {
    let target = targets.all[targets.chosen];
    let pressed = |key| keys.just_pressed(key);

    if pressed(KeyCode::KeyS) && health.by(Cause::Sword).damage(target, 15.0) == 0.0 {
        log.add("the sword does nothing");
    }
    if pressed(KeyCode::KeyF) {
        let mut fire = health.by(Cause::Fire);
        for &target in &targets.all {
            fire.damage(target, 25.0);
        }
    }
    if pressed(KeyCode::KeyB) {
        let mut blood = health.by(Cause::Blood);
        let paid = blood.damage(target, 30.0);
        if paid == 0.0 {
            log.add("the spell is refused: nothing was paid");
        }
        for &other in targets.all.iter().filter(|other| **other != target) {
            blood.damage(other, paid);
        }
    }
    if pressed(KeyCode::KeyH) && health.heal(target, 20.0) == 0.0 {
        log.add("healing does nothing");
    }
    if pressed(KeyCode::KeyK) {
        health.kill(target);
    }
    if pressed(KeyCode::KeyR) && !health.revive(target, 30.0) {
        log.add("only the dead can be revived");
    }
    if pressed(KeyCode::KeyI) {
        health.change(target, |health| {
            health.set_invulnerable(!health.is_invulnerable());
        });
    }
    if pressed(KeyCode::ArrowUp) {
        health.change(target, |health| health.set_max(health.max() + 50.0));
    }
    if pressed(KeyCode::ArrowDown) {
        health.change(target, |health| health.set_max(health.max() - 50.0));
    }
    if pressed(KeyCode::Backspace) {
        for &target in &targets.all {
            health.reset_to_full(target);
        }
    }
}

fn tell(mut messages: MessageReader<HealthMessage>, names: Query<&Name>, mut log: ResMut<Log>) {
    for message in messages.read() {
        let Ok(name) = names.get(message.entity) else {
            continue;
        };
        let mut line = format!("{name} {:?}", message.report);
        if let Some(cause) = message.source {
            line += &format!(" by {cause:?}");
        }
        let health = &message.health;
        log.add(line + &format!(": {} of {}", health.current(), health.max()));
    }
}

/// Everything is drawn from how the health is now, so nothing has to be kept up to date.
fn draw(
    targets: Query<(&Target, &Health)>,
    mut parts: Query<(&ChildOf, &Part, &mut Sprite, &mut Transform)>,
) {
    for (parent, part, mut sprite, mut at) in &mut parts {
        let Ok((Target(size), health)) = targets.get(parent.0) else {
            continue;
        };
        let bar = (health.max() * 0.7).min(180.0);
        let above = size.y + 24.0;
        let (color, size, middle) = match part {
            // The dead lie down.
            Part::Body if health.is_dead() => {
                let size = vec2(size.y, size.x / 2.0);
                (palette::MUTED, size, vec3(0.0, size.y / 2.0, 0.0))
            }
            Part::Body => (palette::ENEMY, *size, vec3(0.0, size.y / 2.0, 0.0)),
            Part::BarBack => (
                palette::SURFACE,
                vec2(bar, BAR_HEIGHT),
                vec3(0.0, above, 1.0),
            ),
            Part::BarFill => {
                let filled = bar * health.fraction();
                let color = if health.is_invulnerable() {
                    palette::ACCENT
                } else {
                    palette::FRIEND
                };
                (
                    color,
                    vec2(filled, BAR_HEIGHT),
                    vec3((filled - bar) / 2.0, above, 2.0),
                )
            }
        };
        sprite.color = color;
        sprite.custom_size = Some(size);
        at.translation = middle;
    }
}

fn mark(mut gizmos: Gizmos, targets: Res<Targets>, at: Query<&Transform, With<Target>>) {
    if let Ok(at) = at.get(targets.all[targets.chosen]) {
        let middle = at.translation.xy() - Vec2::Y * 44.0;
        gizmos.rect_2d(middle, vec2(90.0, 2.0), palette::TEXT);
    }
}
