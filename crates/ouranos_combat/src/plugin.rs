use core::marker::PhantomData;

use bevy_app::{App, Plugin};
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{InternedScheduleLabel, ScheduleLabel};
use bevy_time::Time;

use crate::{CombatMessage, CombatMut, CombatRoot, Payload, Projectile, Team};

/// Finds out what every hitbox touches, flies the projectiles, and counts the time.
///
/// Add one, for the payload and the team the game uses.
pub struct CombatPlugin<P, T = ()> {
    detection: Detection,
    types: PhantomData<fn() -> (P, T)>,
}

enum Detection {
    #[cfg(feature = "avian2d")]
    Avian2d,
    #[cfg(feature = "avian3d")]
    Avian3d,
    ByTheGame(InternedScheduleLabel),
}

impl<P, T> CombatPlugin<P, T> {
    /// For a 2D game. Runs in the `PhysicsSchedule` of `avian2d`.
    #[cfg(feature = "avian2d")]
    #[must_use]
    pub fn new_2d() -> Self {
        Self::with(Detection::Avian2d)
    }

    /// For a 3D game. Runs in the `PhysicsSchedule` of `avian3d`.
    #[cfg(feature = "avian3d")]
    #[must_use]
    pub fn new_3d() -> Self {
        Self::with(Detection::Avian3d)
    }

    /// For a game that doesn't use Avian: only counts the time, in this schedule. The game finds
    /// out what touches, and calls [`CombatMut::touch`] and [`CombatMut::fly`].
    #[must_use]
    pub fn without_physics(schedule: impl ScheduleLabel) -> Self {
        Self::with(Detection::ByTheGame(schedule.intern()))
    }

    fn with(detection: Detection) -> Self {
        Self {
            detection,
            types: PhantomData,
        }
    }
}

impl<P: Payload, T: Team> Plugin for CombatPlugin<P, T> {
    fn build(&self, app: &mut App) {
        app.register_type::<CombatRoot>()
            .register_type::<Projectile>()
            .add_message::<CombatMessage<P>>();
        match self.detection {
            #[cfg(feature = "avian2d")]
            Detection::Avian2d => crate::physics_2d::physics::build::<P, T>(app),
            #[cfg(feature = "avian3d")]
            Detection::Avian3d => crate::physics_3d::physics::build::<P, T>(app),
            Detection::ByTheGame(schedule) => {
                app.add_systems(schedule, advance::<P, T>.in_set(CombatSystems));
            }
        }
    }
}

/// Where hits land and time passes. With Avian that is inside its `PhysicsSchedule`, so what reacts
/// in the same step runs after Avian's `PhysicsSystems::StepSimulation` instead.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CombatSystems;

pub(crate) fn advance<P: Payload, T: Team>(time: Res<Time>, mut combat: CombatMut<P, T>) {
    combat.advance(time.delta_secs_f64());
}
