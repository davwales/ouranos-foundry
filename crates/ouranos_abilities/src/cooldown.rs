/// Uses that come back one at a time, for what isn't an ability: a weapon's fire rate, a trap that
/// has to be set again. Time passes only in [`advance`](Self::advance), also when it is a
/// component.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "bevy",
    derive(bevy_ecs::component::Component, bevy_reflect::Reflect)
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Cooldown {
    seconds: f64,
    most: u32,
    recharge: Recharge,
}

impl Cooldown {
    /// Can be used once, and again this long after. With 0, or a time that makes no sense, it is
    /// always ready.
    #[must_use]
    pub fn new(seconds: f64) -> Self {
        Self::with_charges(seconds, 1)
    }

    /// Can be used this many times before it has to wait. All of them are there at the start.
    #[must_use]
    pub fn with_charges(seconds: f64, charges: u32) -> Self {
        Self {
            seconds: sane(seconds),
            most: charges.max(1),
            recharge: Recharge::default(),
        }
    }

    /// Takes a charge, if there is one. Returns whether there was.
    #[must_use]
    pub fn try_use(&mut self) -> bool {
        let is_ready = self.is_ready();
        if is_ready {
            self.recharge.spend(self.seconds);
        }
        is_ready
    }

    /// Lets time pass. Returns how many charges came back.
    pub fn advance(&mut self, dt: f64) -> u32 {
        self.recharge.advance(dt, self.most, self.seconds)
    }

    /// Whether it can be used now.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.charges() > 0
    }

    /// How many times it can be used now.
    #[must_use]
    pub fn charges(&self) -> u32 {
        self.recharge.charges(self.most)
    }

    /// The time until the next charge is back. 0 when none is missing.
    #[must_use]
    pub fn remaining(&self) -> f64 {
        self.recharge.remaining()
    }

    /// The same as a fraction, from 1 down to 0, as a shade over an icon wants it.
    #[must_use]
    pub fn fraction_left(&self) -> f64 {
        self.recharge.fraction_left()
    }
}

/// Counts the charges that are missing, not those that are there. So a save can't hold more than
/// there are, and one that was full still is when an update allows more.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Recharge {
    missing: u32,
    remaining: f64,
    /// How long the charge on its way takes in all. The cooldown may have changed since it began.
    length: f64,
}

impl Recharge {
    pub(crate) fn charges(&self, most: u32) -> u32 {
        most.saturating_sub(self.missing)
    }

    pub(crate) fn remaining(&self) -> f64 {
        self.remaining
    }

    pub(crate) fn fraction_left(&self) -> f64 {
        (self.remaining / self.length.max(f64::MIN_POSITIVE)).clamp(0.0, 1.0)
    }

    pub(crate) fn spend(&mut self, cooldown: f64) {
        if cooldown <= 0.0 {
            return;
        }
        if self.missing == 0 {
            self.length = cooldown;
            self.remaining = cooldown;
        }
        self.missing = self.missing.saturating_add(1);
    }

    /// Returns how many charges came back.
    pub(crate) fn advance(&mut self, dt: f64, most: u32, cooldown: f64) -> u32 {
        if !is_time(dt) {
            return 0;
        }

        self.missing = self.missing.min(most);
        let before = self.missing;
        self.remaining -= dt;
        while self.missing > 0 && self.remaining <= 0.0 {
            self.missing -= 1;
            self.length = cooldown;
            self.remaining += cooldown;
        }
        if self.missing == 0 {
            *self = Self::default();
        }
        before - self.missing
    }
}

/// Whether this much time can pass.
pub(crate) fn is_time(seconds: f64) -> bool {
    seconds > 0.0 && seconds.is_finite()
}

/// A time that can be counted down and saved: not negative, not infinite, and a number.
pub(crate) fn sane(seconds: f64) -> f64 {
    if seconds > 0.0 {
        seconds.min(f64::MAX)
    } else {
        0.0
    }
}
