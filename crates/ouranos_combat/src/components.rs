use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3};
use bevy_reflect::prelude::*;

use crate::{Payload, Team};

/// How early a time may run out. Steps add up to just under the time they should make, and one
/// step more would be too many.
const SLACK: f64 = 1e-4;

/// Something that hits: a sword, a spike, an arrow, the touch of a ghost.
///
/// It hits what its `Collider` overlaps. Make that a `Sensor`, or it pushes as well.
#[derive(Component, Reflect, Clone, Debug, PartialEq)]
pub struct Hitbox<P: Payload, T: Team = ()> {
    /// What every hit carries.
    pub payload: P,
    /// It spares hurtboxes of its own team. `None` spares nobody.
    pub team: Option<T>,
    /// Who is credited, and never hit by it. `None` is the nearest [`CombatRoot`] above, or else
    /// the topmost parent.
    pub source: Option<Entity>,
    /// How many seconds pass before it hits the same hurtbox again. `None` is once per swing.
    pub rehit_every: Option<f64>,
    /// The time left until it switches off.
    active: Option<f64>,
    /// Who was hit, and the time until they can be again.
    struck: Vec<(Entity, f64)>,
}

impl<P: Payload, T: Team> Hitbox<P, T> {
    /// A neutral hitbox that is on from the start, as spikes and projectiles are.
    #[must_use]
    pub fn new(payload: P) -> Self {
        Self {
            payload,
            team: None,
            source: None,
            rehit_every: None,
            active: Some(f64::INFINITY),
            struck: Vec::new(),
        }
    }

    /// Spares hurtboxes of this team.
    #[must_use]
    pub fn team(mut self, team: T) -> Self {
        self.team = Some(team);
        self
    }

    /// Credits this entity, and never hits it. Name the character, not the weapon.
    #[must_use]
    pub fn by(mut self, source: Entity) -> Self {
        self.source = Some(source);
        self
    }

    /// Hits whoever stays inside again and again, each on their own clock.
    #[must_use]
    pub fn rehit_every(mut self, seconds: f64) -> Self {
        self.rehit_every = Some(seconds);
        self
    }

    /// Leaves it off until [`CombatMut::swing`](crate::CombatMut::swing), as a sword is.
    #[must_use]
    pub fn inactive(mut self) -> Self {
        self.active = None;
        self
    }

    /// Whether it hits what it touches right now.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub(crate) fn swing(&mut self, seconds: f64) {
        self.active = Some(seconds.max(0.0));
        self.struck.clear();
    }

    pub(crate) fn stop(&mut self) {
        self.active = None;
    }

    pub(crate) fn can_strike(&self, hurtbox: Entity) -> bool {
        self.is_active() && self.struck.iter().all(|(struck, _)| *struck != hurtbox)
    }

    pub(crate) fn record(&mut self, hurtbox: Entity) {
        let again_in = self.rehit_every.unwrap_or(f64::INFINITY);
        self.struck.push((hurtbox, again_in));
    }

    /// Whether it switched off.
    pub(crate) fn advance(&mut self, dt: f64) -> bool {
        self.struck.retain_mut(|(_, left)| !runs_out(left, dt));
        let over = self.active.as_mut().is_some_and(|left| runs_out(left, dt));
        if over {
            self.stop();
        }
        over
    }
}

/// Something that can be hit: a character, a crate, a weak spot.
#[derive(Component, Reflect, Clone, Debug, PartialEq)]
pub struct Hurtbox<T: Team = ()> {
    /// Hitboxes of the same team spare it. `None` is hit by everyone.
    pub team: Option<T>,
    /// Whose it is. `None` is the nearest [`CombatRoot`] above, or else the topmost parent.
    pub owner: Option<Entity>,
    /// How many seconds it is invulnerable after every hit.
    pub invulnerable_after_hit: f64,
    /// The time left until it is vulnerable.
    invulnerable: Option<f64>,
}

// Derived, this would ask for a default team.
impl<T: Team> Default for Hurtbox<T> {
    fn default() -> Self {
        Self {
            team: None,
            owner: None,
            invulnerable_after_hit: 0.0,
            invulnerable: None,
        }
    }
}

impl<T: Team> Hurtbox<T> {
    /// Is spared by hitboxes of this team.
    #[must_use]
    pub fn team(mut self, team: T) -> Self {
        self.team = Some(team);
        self
    }

    /// Belongs to this entity: every hit names it as the target, and its own hitboxes spare it.
    #[must_use]
    pub fn of(mut self, owner: Entity) -> Self {
        self.owner = Some(owner);
        self
    }

    /// Makes it invulnerable for this long after every hit.
    #[must_use]
    pub fn invulnerable_after_hit(mut self, seconds: f64) -> Self {
        self.invulnerable_after_hit = seconds;
        self
    }

    /// Whether it refuses every hit right now.
    #[must_use]
    pub fn is_invulnerable(&self) -> bool {
        self.invulnerable.is_some()
    }

    /// Whether it was vulnerable before. A window that is open is only ever made longer.
    pub(crate) fn protect(&mut self, seconds: f64) -> bool {
        if seconds <= 0.0 || seconds.is_nan() {
            return false;
        }
        let started = self.invulnerable.is_none();
        self.invulnerable = Some(self.invulnerable.unwrap_or(0.0).max(seconds));
        started
    }

    /// Whether it was invulnerable.
    pub(crate) fn expose(&mut self) -> bool {
        self.invulnerable.take().is_some()
    }

    /// Whether its invulnerability ran out.
    pub(crate) fn advance(&mut self, dt: f64) -> bool {
        let over = self
            .invulnerable
            .as_mut()
            .is_some_and(|left| runs_out(left, dt));
        over && self.expose()
    }
}

/// Marks a character, or a barrel, that is itself a child of something, such as a level. The
/// hitboxes and hurtboxes below it are its own.
///
/// What has no parent needs no mark.
#[derive(Component, Reflect, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[reflect(Component)]
pub struct CombatRoot;

/// Makes a [`Hitbox`] fly, from the moment it is spawned until it is used up, blocked or expired.
/// Then it is despawned.
///
/// The fields say what is left of its flight. Change `velocity` for an arc or a homing missile.
#[derive(Component, Reflect, Clone, Debug, PartialEq)]
#[reflect(Component)]
pub struct Projectile {
    /// Where to and how fast, in units per second.
    pub velocity: Vec3,
    /// How much farther it flies.
    pub range: f32,
    /// How many more seconds it flies.
    pub lifetime: f64,
    /// How many more hits it lands before it is used up.
    pub pierce: u32,
}

impl Projectile {
    /// Flies across the X and Y axes, and is gone at the first hit, or after ten seconds.
    #[must_use]
    pub fn new_2d(velocity: Vec2) -> Self {
        Self::new_3d(velocity.extend(0.0))
    }

    /// Flies in any direction, and is gone at the first hit, or after ten seconds.
    #[must_use]
    pub fn new_3d(velocity: Vec3) -> Self {
        Self {
            velocity,
            range: f32::INFINITY,
            lifetime: 10.0,
            pierce: 1,
        }
    }

    /// Expires after this distance.
    #[must_use]
    pub fn range(mut self, distance: f32) -> Self {
        self.range = distance;
        self
    }

    /// Expires after this many seconds, instead of ten.
    #[must_use]
    pub fn lifetime(mut self, seconds: f64) -> Self {
        self.lifetime = seconds;
        self
    }

    /// Flies on until it has landed this many hits.
    #[must_use]
    pub fn pierce(mut self, hits: u32) -> Self {
        self.pierce = hits;
        self
    }
}

/// Counts a time down. Whether it is over.
pub(crate) fn runs_out(left: &mut f64, dt: f64) -> bool {
    *left -= dt;
    *left <= SLACK || left.is_nan()
}
