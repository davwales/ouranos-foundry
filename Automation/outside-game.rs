//! A game outside the workspace, see outside-game.sh.

use std::time::Duration;

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use ouranos_effects::{EffectDef, EffectDefs, EffectsPlugin};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Effect {
    Burning,
}

type Effects = ouranos_effects::Effects<Effect>;
type EffectsMut<'w, 's> = ouranos_effects::EffectsMut<'w, 's, Effect>;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let defs = EffectDefs::new([(Effect::Burning, EffectDef::timed(1.0))])?;
    let mut app = App::new();
    app.add_plugins((TimePlugin, EffectsPlugin::<Effect>::new(defs)))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(Effects::default());
        })
        .add_systems(
            PostStartup,
            |mut effects: EffectsMut, player: Single<Entity, With<Effects>>| {
                assert!(effects.apply(*player, Effect::Burning));
            },
        );

    let mut effects = app.world_mut().query::<&Effects>();
    app.update();
    assert!(effects.single(app.world())?.has(&Effect::Burning));
    for _ in 0..12 {
        app.update();
    }
    assert!(effects.single(app.world())?.is_empty());
    Ok(())
}
