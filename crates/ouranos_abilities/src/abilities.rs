use crate::cooldown::{Recharge, is_time, sane};
use crate::{AbilityDef, AbilityDefs, AbilityId, HoldCost, HoldDef, SlotId};

/// The abilities of one character, in the order they were granted.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "bevy",
    derive(bevy_ecs::component::Component, bevy_reflect::Reflect)
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct Abilities<K: AbilityId, S: SlotId = ()> {
    granted: Vec<GrantedAbility<K, S>>,
    // Both follow from something else the game saves, such as a stun or a stat.
    #[cfg_attr(feature = "serde", serde(skip))]
    is_enabled: bool,
    #[cfg_attr(feature = "serde", serde(skip))]
    cooldown_factor: f64,
}

/// One ability a character has.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GrantedAbility<K, S = ()> {
    id: K,
    /// Kept here and not in a list of slots, so that no ability can be in two of them.
    slot: Option<S>,
    recharge: Recharge,
    #[cfg_attr(feature = "serde", serde(skip))]
    hold: Option<Hold>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
struct Hold {
    held: f64,
    /// How much of that time is paid for, if it is paid by the second.
    paid: f64,
    longest: Option<f64>,
}

/// One thing that happened to an ability.
#[derive(Clone, Debug, PartialEq)]
pub struct AbilityReport<K> {
    /// The ability.
    pub id: K,
    /// What happened.
    pub kind: AbilityReportKind,
}

/// What can happen to an ability. Each hold that starts ends once, by being activated or by being
/// cancelled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AbilityReportKind {
    /// The character has it from now on.
    Granted,
    /// The character has lost it, and the slot it was in is empty.
    Revoked,
    /// It is in a slot, or in another one than before.
    Equipped,
    /// It is in no slot any more.
    Unequipped,
    /// It was used. This is the one to react to.
    Activated {
        /// How far it was held, from 0 to 1. Always 1 for one that isn't held, or has no longest
        /// hold.
        power: f32,
    },
    /// It is being held, and used when it is let go.
    HoldStarted,
    /// Its hold ended and it was not used.
    HoldCancelled,
    /// One use came back.
    Recharged {
        /// How many it has now. At 1 it has just become ready.
        charges: u32,
    },
}

/// Why an ability can't be activated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The character doesn't have it, or has no abilities at all, or it has no rules.
    Unknown,
    /// All abilities of the character are disabled.
    Disabled,
    /// It is being held already.
    Held,
    /// Every charge is used up.
    OnCooldown,
    /// The game said that it can't be paid for.
    CantPay,
}

/// Pays for nothing. Pass it for an ability without a cost, or to waive the cost this once:
/// `abilities.activate(player, &Spell::Bolt, free)`.
#[must_use]
pub fn free(_cost: f32) -> bool {
    true
}

// Derived, this would ask for a default id, and start disabled.
impl<K: AbilityId, S: SlotId> Default for Abilities<K, S> {
    fn default() -> Self {
        Self {
            granted: Vec::new(),
            is_enabled: true,
            cooldown_factor: 1.0,
        }
    }
}

impl<K: AbilityId, S: SlotId> Abilities<K, S> {
    /// Starts with these abilities, all of them ready.
    #[must_use]
    pub fn new(ids: impl IntoIterator<Item = K>) -> Self {
        let mut abilities = Self::default();
        for id in ids {
            abilities.add(id);
        }
        abilities
    }

    /// Adds an ability with all its charges. `None` means that nothing changed: the character has
    /// it already, or `defs` doesn't.
    #[must_use]
    pub fn grant(&mut self, defs: &AbilityDefs<K>, id: K) -> Option<AbilityReport<K>> {
        defs.get(&id)?;
        self.add(id)
    }

    /// Takes an ability away, and with it its cooldown and its place in a slot. Cancels its hold.
    #[must_use]
    pub fn revoke(&mut self, id: &K) -> Vec<AbilityReport<K>> {
        let Some(index) = self.granted.iter().position(|ability| ability.id == *id) else {
            return Vec::new();
        };
        let mut ability = self.granted.remove(index);
        let cancelled = ability.cancel();
        cancelled
            .into_iter()
            .chain([ability.report(AbilityReportKind::Revoked)])
            .collect()
    }

    /// Uses an ability, or starts to hold it if it is one that is held.
    ///
    /// `pay` gets the cost and returns whether it was paid. It is called last, when nothing else
    /// is in the way, and at most once: not for an ability that costs nothing, and not at the
    /// start of a hold, when nothing is due yet. Without a cost, pass [`free`].
    ///
    /// # Errors
    ///
    /// When the ability can't be used now. Then nothing was paid and nothing changed.
    pub fn activate(
        &mut self,
        defs: &AbilityDefs<K>,
        id: &K,
        pay: impl FnOnce(f32) -> bool,
    ) -> Result<AbilityReport<K>, Refusal> {
        self.can_activate(defs, id)?;
        let factor = self.cooldown_factor;
        let (Some(def), Some(ability)) = (defs.get(id), self.find_mut(id)) else {
            return Err(Refusal::Unknown);
        };

        if let Some(rules) = def.hold {
            ability.hold = Some(Hold {
                held: 0.0,
                paid: 0.0,
                longest: rules.longest,
            });
            return Ok(ability.report(AbilityReportKind::HoldStarted));
        }
        if !is_paid(def.cost, pay) {
            return Err(Refusal::CantPay);
        }
        Ok(ability.use_up(def, factor, 1.0))
    }

    /// Whether [`activate`](Self::activate) would get as far as paying, for greying out a button.
    /// Compare the cost in the [`AbilityDef`] yourself.
    ///
    /// # Errors
    ///
    /// When it would not, with the first reason it finds, in the order of [`Refusal`].
    pub fn can_activate(&self, defs: &AbilityDefs<K>, id: &K) -> Result<(), Refusal> {
        let (Some(def), Some(ability)) = (defs.get(id), self.get(id)) else {
            return Err(Refusal::Unknown);
        };
        if !self.is_enabled {
            Err(Refusal::Disabled)
        } else if ability.hold.is_some() {
            Err(Refusal::Held)
        } else if ability.recharge.charges(def.charges) == 0 {
            Err(Refusal::OnCooldown)
        } else {
            Ok(())
        }
    }

    /// Lets go of an ability that is being held. `None` if it isn't, so any button may call this
    /// when it comes up.
    ///
    /// Either activates it, or cancels it when it was held too short or `pay` returns false. `pay`
    /// gets what is due now, see [`HoldCost`]. For a drained hold that is only what
    /// [`pay_holds`](Self::pay_holds) hasn't collected, and it is let go as `pay_holds` would.
    #[must_use]
    pub fn release(
        &mut self,
        defs: &AbilityDefs<K>,
        id: &K,
        pay: impl FnOnce(f32) -> bool,
    ) -> Option<AbilityReport<K>> {
        let factor = self.cooldown_factor;
        self.find_mut(id)?.let_go(defs.get(id), factor, pay)
    }

    /// Collects what [`HoldCost::Drained`] holds cost since the last time. Call it after every
    /// [`advance`](Self::advance).
    ///
    /// `pay` gets the ability and what it costs, and returns whether it was paid. If not, the
    /// ability is let go, and the time that isn't paid for doesn't count.
    #[must_use]
    pub fn pay_holds(
        &mut self,
        defs: &AbilityDefs<K>,
        mut pay: impl FnMut(&GrantedAbility<K, S>, f32) -> bool,
    ) -> Vec<AbilityReport<K>> {
        let factor = self.cooldown_factor;
        let mut reports = Vec::new();
        for ability in &mut self.granted {
            let (Some(def), Some(hold)) = (defs.get(&ability.id), ability.hold) else {
                continue;
            };
            let is_drained = def
                .hold
                .is_some_and(|rules| rules.pays == HoldCost::Drained);
            let cost = hold.unpaid(def.cost);
            if !is_drained || cost <= 0.0 {
                continue;
            }
            if pay(ability, cost) {
                ability.hold = Some(Hold {
                    paid: hold.held,
                    ..hold
                });
            } else {
                reports.extend(ability.let_go(Some(def), factor, |_| false));
            }
        }
        reports
    }

    /// Ends the hold of an ability without using it. `None` if it isn't being held.
    #[must_use]
    pub fn cancel(&mut self, id: &K) -> Option<AbilityReport<K>> {
        self.find_mut(id)?.cancel()
    }

    /// Ends every hold without using anything, as when the character dies.
    #[must_use]
    pub fn cancel_all(&mut self) -> Vec<AbilityReport<K>> {
        self.granted
            .iter_mut()
            .filter_map(GrantedAbility::cancel)
            .collect()
    }

    /// Refuses every activation from now on, or allows them again. Disabling cancels every hold.
    /// Cooldowns run on.
    #[must_use]
    pub fn set_enabled(&mut self, is_enabled: bool) -> Vec<AbilityReport<K>> {
        self.is_enabled = is_enabled;
        if is_enabled {
            Vec::new()
        } else {
            self.cancel_all()
        }
    }

    /// Makes every cooldown this many times as long, from the next charge on. The charge that is
    /// on its way keeps its time. A factor that makes no sense changes nothing.
    pub fn set_cooldown_factor(&mut self, factor: f64) {
        if factor >= 0.0 && factor.is_finite() {
            self.cooldown_factor = factor;
        }
    }

    /// Puts an ability in a slot, and takes out what was there. One that was in another slot
    /// leaves that one empty. Cancels the hold of every ability that moves. Reports nothing if the
    /// character doesn't have it, or it is there already.
    #[must_use]
    pub fn equip(&mut self, slot: S, id: &K) -> Vec<AbilityReport<K>> {
        if self.get(id).is_none_or(|ability| ability.is_in(&slot)) {
            return Vec::new();
        }

        let mut reports = self.unequip(&slot);
        if let Some(ability) = self.find_mut(id) {
            ability.move_to(Some(slot), &mut reports);
        }
        reports
    }

    /// Empties a slot, and cancels the hold of the ability that was in it.
    #[must_use]
    pub fn unequip(&mut self, slot: &S) -> Vec<AbilityReport<K>> {
        let mut reports = Vec::new();
        for ability in &mut self.granted {
            if ability.is_in(slot) {
                ability.move_to(None, &mut reports);
            }
        }
        reports
    }

    /// Exchanges what two slots hold. Either may be empty. Cancels the hold of both abilities,
    /// because the button that held one means the other now.
    #[must_use]
    pub fn swap(&mut self, first: &S, second: &S) -> Vec<AbilityReport<K>> {
        let mut reports = Vec::new();
        if first == second {
            return reports;
        }
        for ability in &mut self.granted {
            if ability.is_in(first) {
                ability.move_to(Some(second.clone()), &mut reports);
            } else if ability.is_in(second) {
                ability.move_to(Some(first.clone()), &mut reports);
            }
        }
        reports
    }

    /// Lets time pass, and tells what came back in it, ability by ability. Holds go on and
    /// cooldowns run down.
    #[must_use]
    pub fn advance(&mut self, defs: &AbilityDefs<K>, dt: f64) -> Vec<AbilityReport<K>> {
        let mut reports = Vec::new();
        if !is_time(dt) {
            return reports;
        }

        for ability in &mut self.granted {
            let Some(def) = defs.get(&ability.id) else {
                continue;
            };
            if let Some(hold) = &mut ability.hold {
                hold.held = sane(hold.held + dt);
            }
            let cooldown = sane(def.cooldown * self.cooldown_factor);
            let restored = ability.recharge.advance(dt, def.charges, cooldown);
            let charges = ability.recharge.charges(def.charges);
            for charges in (charges - restored..charges).map(|before| before + 1) {
                reports.push(ability.report(AbilityReportKind::Recharged { charges }));
            }
        }
        reports
    }

    /// An ability the character has.
    #[must_use]
    pub fn get(&self, id: &K) -> Option<&GrantedAbility<K, S>> {
        self.granted.iter().find(|ability| ability.id == *id)
    }

    /// The ability in a slot.
    #[must_use]
    pub fn in_slot(&self, slot: &S) -> Option<&GrantedAbility<K, S>> {
        self.granted.iter().find(|ability| ability.is_in(slot))
    }

    /// How many times an ability can be used before it has to wait. 0 if the character doesn't
    /// have it.
    #[must_use]
    pub fn charges(&self, defs: &AbilityDefs<K>, id: &K) -> u32 {
        match (defs.get(id), self.get(id)) {
            (Some(def), Some(ability)) => ability.recharge.charges(def.charges),
            _ => 0,
        }
    }

    /// Whether anything is being held, for a character that can hold only one at a time.
    #[must_use]
    pub fn is_holding(&self) -> bool {
        self.granted.iter().any(|ability| ability.hold.is_some())
    }

    /// Whether abilities can be used at all, see [`set_enabled`](Self::set_enabled).
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.is_enabled
    }

    /// Every ability the character has, in the order they were granted.
    pub fn iter(&self) -> impl Iterator<Item = &GrantedAbility<K, S>> {
        self.granted.iter()
    }

    fn add(&mut self, id: K) -> Option<AbilityReport<K>> {
        if self.get(&id).is_some() {
            return None;
        }
        let ability = GrantedAbility {
            id,
            slot: None,
            recharge: Recharge::default(),
            hold: None,
        };
        let report = ability.report(AbilityReportKind::Granted);
        self.granted.push(ability);
        Some(report)
    }

    fn find_mut(&mut self, id: &K) -> Option<&mut GrantedAbility<K, S>> {
        self.granted.iter_mut().find(|ability| ability.id == *id)
    }
}

impl<K, S> GrantedAbility<K, S> {
    /// Which ability it is.
    #[must_use]
    pub fn id(&self) -> &K {
        &self.id
    }

    /// The slot it is in.
    #[must_use]
    pub fn slot(&self) -> Option<&S> {
        self.slot.as_ref()
    }

    /// The time until its next charge is back. 0 when none is missing.
    #[must_use]
    pub fn remaining(&self) -> f64 {
        self.recharge.remaining()
    }

    /// The same as a fraction, from 1 down to 0, as a shade over an icon wants it.
    #[must_use]
    pub fn fraction_left(&self) -> f64 {
        self.recharge.fraction_left()
    }

    /// How far it is held, from 0 to 1. `None` while it isn't being held.
    #[must_use]
    pub fn power(&self) -> Option<f32> {
        self.hold.map(|hold| hold.power())
    }
}

impl<K: Clone, S: PartialEq> GrantedAbility<K, S> {
    fn is_in(&self, slot: &S) -> bool {
        self.slot.as_ref() == Some(slot)
    }

    fn move_to(&mut self, slot: Option<S>, reports: &mut Vec<AbilityReport<K>>) {
        reports.extend(self.cancel());
        let kind = if slot.is_some() {
            AbilityReportKind::Equipped
        } else {
            AbilityReportKind::Unequipped
        };
        self.slot = slot;
        reports.push(self.report(kind));
    }

    fn cancel(&mut self) -> Option<AbilityReport<K>> {
        self.hold.take()?;
        Some(self.report(AbilityReportKind::HoldCancelled))
    }

    fn let_go(
        &mut self,
        def: Option<&AbilityDef>,
        factor: f64,
        pay: impl FnOnce(f32) -> bool,
    ) -> Option<AbilityReport<K>> {
        let mut hold = self.hold.take()?;
        if let Some(def) = def
            && let Some(rules) = def.hold
            && hold.settle(def.cost, rules, pay)
        {
            return Some(self.use_up(def, factor, hold.power()));
        }
        Some(self.report(AbilityReportKind::HoldCancelled))
    }

    fn use_up(&mut self, def: &AbilityDef, factor: f64, power: f32) -> AbilityReport<K> {
        self.recharge.spend(sane(def.cooldown * factor));
        self.report(AbilityReportKind::Activated { power })
    }

    fn report(&self, kind: AbilityReportKind) -> AbilityReport<K> {
        AbilityReport {
            id: self.id.clone(),
            kind,
        }
    }
}

impl Hold {
    fn power(&self) -> f32 {
        self.longest
            .map_or(1.0, |longest| (self.held / longest).min(1.0) as f32)
    }

    fn unpaid(&self, cost: f32) -> f32 {
        (f64::from(cost) * (self.held - self.paid)) as f32
    }

    /// Pays what is due when it is let go. Returns whether the hold counts.
    fn settle(&mut self, cost: f32, rules: HoldDef, pay: impl FnOnce(f32) -> bool) -> bool {
        if self.held < rules.shortest {
            return false;
        }
        match rules.pays {
            HoldCost::Fixed => is_paid(cost, pay),
            HoldCost::Scaled => is_paid(cost * self.power(), pay),
            HoldCost::Drained => {
                if !is_paid(self.unpaid(cost), pay) {
                    self.held = self.paid;
                }
                self.held > 0.0 && self.held >= rules.shortest
            }
        }
    }
}

fn is_paid(cost: f32, pay: impl FnOnce(f32) -> bool) -> bool {
    cost <= 0.0 || pay(cost)
}
