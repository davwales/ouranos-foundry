//! A game outside the workspace, see outside-game.sh. A goblin dies and drops a sword.

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_health::{Health, HealthMessage, HealthMut, HealthPlugin, HealthReport};
use ouranos_loot::{Loot, LootEntry, LootTable, LootTableError};
use ouranos_rng::SeededRng;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Sword,
}

#[derive(Resource)]
struct Goblins {
    drops: LootTable<Item>,
    rng: SeededRng,
}

#[derive(Resource, Default)]
struct OnTheGround(Vec<Loot<Item>>);

fn strike(mut health: HealthMut, targets: Query<Entity, With<Health>>) {
    for target in &targets {
        health.damage(target, 20.0);
    }
}

fn drop_loot(
    mut messages: MessageReader<HealthMessage>,
    mut goblins: ResMut<Goblins>,
    mut ground: ResMut<OnTheGround>,
) {
    let Goblins { drops, rng } = &mut *goblins;
    for message in messages.read() {
        if message.report == HealthReport::Died {
            ground.0.extend(drops.roll(rng));
        }
    }
}

fn main() -> Result<(), LootTableError> {
    let drops = LootTable::pick(1..=1, [(1.0, LootEntry::One(Item::Sword))])?;
    let mut app = App::new();
    app.add_plugins(HealthPlugin::new())
        .insert_resource(Goblins {
            drops,
            rng: SeededRng::new(1, 2),
        })
        .init_resource::<OnTheGround>()
        .add_systems(Update, (strike, drop_loot).chain());
    let goblin = app.world_mut().spawn(Health::new(30.0)).id();

    app.update();
    assert_eq!(
        app.world().get::<Health>(goblin).map(Health::current),
        Some(10.0)
    );
    assert!(app.world().resource::<OnTheGround>().0.is_empty());

    app.update();
    let sword = Loot {
        item: Item::Sword,
        quantity: 1,
    };
    assert_eq!(app.world().resource::<OnTheGround>().0, [sword]);
    Ok(())
}
