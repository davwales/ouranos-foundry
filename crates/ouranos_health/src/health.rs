#[cfg(feature = "bevy")]
use bevy_ecs::reflect::ReflectComponent;

/// How much health someone has, and how much they can have. 0 is dead.
///
/// No number breaks it: one below 0 counts as 0, an infinite one as all there is, and one that is
/// not a number does nothing.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "bevy",
    derive(bevy_ecs::component::Component, bevy_reflect::Reflect),
    reflect(Component)
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(from = "Saved"))]
pub struct Health {
    current: f32,
    max: f32,
    #[cfg_attr(feature = "serde", serde(skip))]
    invulnerable: bool,
}

/// One thing that happened to a [`Health`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HealthReport {
    /// It lost this much.
    Damaged(f32),
    /// It gained this much.
    Healed(f32),
    /// Its maximum is another one. What that did to the current health is part of it, and not
    /// reported as damage or healing.
    MaxChanged,
    /// It was alive and now it is dead.
    Died,
    /// It was dead and now it is alive.
    Revived,
}

impl Health {
    /// Full health. The maximum is at least 1.
    #[must_use]
    pub fn new(max: f32) -> Self {
        let max = at_least_1(max);
        Self {
            current: max,
            max,
            invulnerable: false,
        }
    }

    /// What is left, from 0 to [`max`](Self::max).
    #[must_use]
    pub fn current(&self) -> f32 {
        self.current
    }

    /// The most it can be.
    #[must_use]
    pub fn max(&self) -> f32 {
        self.max
    }

    /// How much of the maximum is left, from 0 to 1, as a bar wants it.
    #[must_use]
    pub fn fraction(&self) -> f32 {
        self.current / self.max
    }

    /// Whether nothing is left.
    #[must_use]
    pub fn is_dead(&self) -> bool {
        self.current <= 0.0
    }

    /// Whether [`damage`](Self::damage) does nothing.
    #[must_use]
    pub fn is_invulnerable(&self) -> bool {
        self.invulnerable
    }

    /// Takes health away, unless it is dead or invulnerable. Returns how much really came off: 0
    /// for a hit that did nothing.
    pub fn damage(&mut self, amount: f32) -> f32 {
        if self.invulnerable {
            return 0.0;
        }
        let before = self.current;
        self.current = (before - positive(amount)).max(0.0);
        before - self.current
    }

    /// Gives health back, unless it is dead. Returns how much it really gained.
    pub fn heal(&mut self, amount: f32) -> f32 {
        if self.is_dead() {
            return 0.0;
        }
        let before = self.current;
        self.current = (before + positive(amount)).min(self.max);
        self.current - before
    }

    /// Takes all health away, even from the invulnerable. Returns whether it was alive.
    pub fn kill(&mut self) -> bool {
        self.set(0.0)
    }

    /// Brings the dead back with this much health. Returns whether it did.
    pub fn revive(&mut self, health: f32) -> bool {
        self.is_dead() && self.set(health)
    }

    /// Makes the current health this much, whether it is alive, dead or invulnerable. Returns
    /// whether anything changed.
    pub fn set(&mut self, health: f32) -> bool {
        let before = self.current;
        if !health.is_nan() {
            self.current = health.clamp(0.0, self.max);
        }
        self.current != before
    }

    /// The same as [`set`](Self::set) to the maximum, so it brings back the dead too.
    pub fn reset_to_full(&mut self) -> bool {
        self.set(self.max)
    }

    /// Changes the maximum, to 1 at least. The current health stays what it is, unless that is
    /// more than the new maximum. Returns whether anything changed.
    pub fn set_max(&mut self, max: f32) -> bool {
        let before = self.max;
        if !max.is_nan() {
            self.max = at_least_1(max);
            self.current = self.current.min(self.max);
        }
        self.max != before
    }

    /// Makes [`damage`](Self::damage) do nothing, or work again. Returns whether anything changed.
    pub fn set_invulnerable(&mut self, invulnerable: bool) -> bool {
        core::mem::replace(&mut self.invulnerable, invulnerable) != invulnerable
    }

    /// What happened to it since it was `before`, however many steps that took: `Damaged`,
    /// `Healed` or `MaxChanged`, and then `Died` or `Revived`.
    pub fn reports_since(&self, before: &Self) -> impl Iterator<Item = HealthReport> + use<> {
        let change = if self.max != before.max {
            Some(HealthReport::MaxChanged)
        } else if self.current < before.current {
            Some(HealthReport::Damaged(before.current - self.current))
        } else if self.current > before.current {
            Some(HealthReport::Healed(self.current - before.current))
        } else {
            None
        };
        let turn = match (before.is_dead(), self.is_dead()) {
            (false, true) => Some(HealthReport::Died),
            (true, false) => Some(HealthReport::Revived),
            _ => None,
        };
        change.into_iter().chain(turn)
    }
}

/// A save may have been edited, or be damaged.
#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
struct Saved {
    current: f32,
    max: f32,
}

#[cfg(feature = "serde")]
impl From<Saved> for Health {
    fn from(saved: Saved) -> Self {
        let mut health = Self::new(saved.max);
        health.set(saved.current);
        health
    }
}

fn positive(amount: f32) -> f32 {
    // This turns NaN into 0 too.
    amount.max(0.0)
}

fn at_least_1(max: f32) -> f32 {
    positive(max).clamp(1.0, f32::MAX)
}
