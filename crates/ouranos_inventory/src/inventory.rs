use core::mem;
use std::collections::BTreeSet;

use crate::{ItemDefs, ItemId};

/// Slots, each empty or with a stack of one item.
///
/// Slots are counted from 0. An inventory that [grows](Self::growing) has one more than it shows:
/// whatever is put into the slot after the last one makes it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "bevy",
    derive(bevy_ecs::component::Component, bevy_reflect::Reflect)
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        from = "Saved<K>",
        bound(deserialize = "K: ItemId + serde::Deserialize<'de>, R: SlotRule<K>")
    )
)]
pub struct Inventory<K: ItemId, R: SlotRule<K> = ()> {
    slots: Vec<Option<Stack<K>>>,
    grows: bool,
    #[cfg_attr(feature = "serde", serde(skip))]
    rule: R,
}

/// An item, and how many of it. In an inventory, never 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Stack<K> {
    /// The item.
    pub item: K,
    /// How many of it.
    pub count: u32,
}

/// What the slots of an inventory accept: a type of the game's own. `()` accepts everything.
pub trait SlotRule<K>: Clone + Default + Send + Sync + 'static {
    /// The most of `item` that may lie in `slot`. 0 refuses it. More than the stack size of the
    /// item never fits, whatever this says.
    ///
    /// `others` is every slot, with this one empty: for a rule about the inventory as a whole, such
    /// as its weight.
    fn most(&self, slot: usize, item: &K, others: &[Option<Stack<K>>]) -> u32;
}

impl<K> SlotRule<K> for () {
    fn most(&self, _: usize, _: &K, _: &[Option<Stack<K>>]) -> u32 {
        u32::MAX
    }
}

/// An item came into an inventory, left it, or went to another slot in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryReport<K> {
    /// The item.
    pub id: K,
    /// How many of it there were, in all slots together.
    pub before: u32,
    /// How many there are now. The same as before if it only changed slots.
    pub after: u32,
}

impl<K: ItemId, R: SlotRule<K>> Inventory<K, R> {
    /// An empty inventory with this many slots.
    #[must_use]
    pub fn new(slots: usize) -> Self {
        Self {
            slots: vec![None; slots],
            grows: false,
            rule: R::default(),
        }
    }

    /// An empty inventory that always has as many slots as it needs.
    #[must_use]
    pub fn growing() -> Self {
        Self {
            grows: true,
            ..Self::new(0)
        }
    }

    /// Makes its slots accept only what this rule says.
    #[must_use]
    pub fn with_rule(mut self, rule: R) -> Self {
        self.rule = rule;
        self
    }

    /// Changes what its slots accept from now on. What is in them stays.
    pub fn set_rule(&mut self, rule: R) {
        self.rule = rule;
    }

    /// What its slots accept.
    #[must_use]
    pub fn rule(&self) -> &R {
        &self.rule
    }

    /// Every slot, in order.
    #[must_use]
    pub fn slots(&self) -> &[Option<Stack<K>>] {
        &self.slots
    }

    /// What is in a slot. `None` if it is empty, or if there is no such slot.
    #[must_use]
    pub fn get(&self, slot: usize) -> Option<&Stack<K>> {
        self.slots.get(slot)?.as_ref()
    }

    /// Whether every slot is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }

    /// How many of an item there are, in all slots together.
    #[must_use]
    pub fn count(&self, item: &K) -> u32 {
        let stacks = self.slots.iter().flatten();
        stacks
            .filter(|stack| stack.item == *item)
            .fold(0, |sum, stack| sum.saturating_add(stack.count))
    }

    /// Whether there are at least this many of an item.
    #[must_use]
    pub fn has(&self, item: &K, count: u32) -> bool {
        self.count(item) >= count
    }

    /// Puts items in: first onto the stacks there are, then into empty slots, from the first slot
    /// to the last. Returns how many didn't fit.
    #[must_use]
    pub fn add(&mut self, defs: &ItemDefs<K>, item: K, count: u32) -> u32 {
        let mut left = count;
        let (stacks, empty): (Vec<_>, Vec<_>) =
            (0..self.slots.len()).partition(|slot| self.get(*slot).is_some());
        for slot in stacks.into_iter().chain(empty) {
            if left == 0 {
                break;
            }
            left -= self.put(defs, slot, &item, left);
        }

        while self.grows && left > 0 {
            let slot = self.slots.len();
            self.reach(slot);
            let put = self.put(defs, slot, &item, left);
            if put == 0 {
                break;
            }
            left -= put;
        }
        self.trim();
        left
    }

    /// Takes away this many of an item, or all there are, from the last slot to the first. Returns
    /// how many.
    pub fn remove(&mut self, item: &K, count: u32) -> u32 {
        let mut left = count;
        for slot in (0..self.slots.len()).rev() {
            if self.get(slot).is_some_and(|stack| stack.item == *item) {
                left -= self.take_out(slot, left).map_or(0, |taken| taken.count);
            }
        }
        self.trim();
        count - left
    }

    /// Takes this many items out of one slot, or all there are. `None` if that is nothing.
    pub fn take(&mut self, slot: usize, count: u32) -> Option<Stack<K>> {
        let taken = self.take_out(slot, count);
        self.trim();
        taken
    }

    /// Moves this many items to another slot, or as many as fit there: nothing if there is another
    /// item in it. Returns how many.
    pub fn move_to(&mut self, defs: &ItemDefs<K>, from: usize, to: usize, count: u32) -> u32 {
        if from == to {
            return 0;
        }
        // Out first, or a rule about the whole inventory would count them twice.
        let Some(taken) = self.take_out(from, count) else {
            return 0;
        };
        self.reach(to);
        let moved = self.put(defs, to, &taken.item, taken.count);
        self.place(from, taken.item, taken.count - moved);
        self.trim();
        moved
    }

    /// The same as [`move_to`](Self::move_to), into a slot of another inventory.
    pub fn move_to_other(
        &mut self,
        defs: &ItemDefs<K>,
        from: usize,
        other: &mut Self,
        to: usize,
        count: u32,
    ) -> u32 {
        let Some(stack) = self.get(from) else {
            return 0;
        };
        other.reach(to);
        let moved = other.put(defs, to, &stack.item, count.min(stack.count));
        other.trim();
        self.take(from, moved);
        moved
    }

    /// Exchanges what is in two slots, one of which may be empty. Returns whether it did: not if
    /// one of them doesn't accept all it would get.
    pub fn swap(&mut self, defs: &ItemDefs<K>, a: usize, b: usize) -> bool {
        let before = self.slots.clone();
        self.reach(a);
        self.reach(b);
        let (from_a, from_b) = (self.take_out(a, u32::MAX), self.take_out(b, u32::MAX));
        let swapped = self.put_whole(defs, b, from_a) && self.put_whole(defs, a, from_b);
        if !swapped {
            self.slots = before;
        }
        self.trim();
        swapped
    }

    /// The same as [`swap`](Self::swap), with a slot of another inventory.
    pub fn swap_with_other(
        &mut self,
        defs: &ItemDefs<K>,
        slot: usize,
        other: &mut Self,
        other_slot: usize,
    ) -> bool {
        let before = (self.slots.clone(), other.slots.clone());
        self.reach(slot);
        other.reach(other_slot);
        let mine = self.take_out(slot, u32::MAX);
        let theirs = other.take_out(other_slot, u32::MAX);
        let swapped = self.put_whole(defs, slot, theirs) && other.put_whole(defs, other_slot, mine);
        if !swapped {
            (self.slots, other.slots) = before;
        }
        self.trim();
        other.trim();
        swapped
    }

    /// Moves a part of a stack to the first empty slot that accepts it. Returns which one. `None`
    /// if there is no such slot, or nothing would be left of the stack.
    pub fn split(&mut self, defs: &ItemDefs<K>, slot: usize, count: u32) -> Option<usize> {
        if self.get(slot)?.count <= count {
            return None;
        }
        let part = self.take_out(slot, count)?;
        self.reach(self.slots.len());

        let mut found = None;
        for to in 0..self.slots.len() {
            if self.get(to).is_none() && self.room(defs, to, &part.item) >= count {
                found = Some(to);
                break;
            }
        }
        self.place(found.unwrap_or(slot), part.item, count);
        self.trim();
        found
    }

    /// Puts the items in the order of their ids, as few stacks as possible, from the first slot on.
    /// Returns whether it did: if its rule would leave one of them without a slot, nothing changes.
    pub fn sort(&mut self, defs: &ItemDefs<K>) -> bool {
        let before = self.slots.clone();
        let mut stacks = Vec::new();
        for slot in &mut self.slots {
            // One without rules couldn't be put back.
            if slot.as_ref().is_some_and(|it| defs.get(&it.item).is_some()) {
                stacks.extend(mem::take(slot));
            }
        }
        stacks.sort_by(|a, b| a.item.cmp(&b.item));

        let sorted = stacks
            .into_iter()
            .all(|stack| self.add(defs, stack.item, stack.count) == 0);
        if !sorted {
            self.slots = before;
        }
        sorted
    }

    /// What happened to it since it was `before`, however many steps that took: one report for each
    /// item that came, went or changed slots, in the order of their ids.
    #[must_use]
    pub fn reports_since(&self, before: &Self) -> Vec<InventoryReport<K>> {
        let slots = 0..self.slots.len().max(before.slots.len());
        let touched: BTreeSet<&K> = slots
            .map(|slot| [before.get(slot), self.get(slot)])
            .filter(|[then, now]| then != now)
            .flat_map(|stacks| stacks.into_iter().flatten())
            .map(|stack| &stack.item)
            .collect();
        touched
            .into_iter()
            .map(|item| InventoryReport {
                id: item.clone(),
                before: before.count(item),
                after: self.count(item),
            })
            .collect()
    }

    /// How many more of an item go into a slot.
    fn room(&mut self, defs: &ItemDefs<K>, slot: usize, item: &K) -> u32 {
        let (Some(def), Some(place)) = (defs.get(item), self.slots.get_mut(slot)) else {
            return 0;
        };
        if place.as_ref().is_some_and(|stack| stack.item != *item) {
            return 0;
        }

        let there = place.take();
        let count = there.as_ref().map_or(0, |stack| stack.count);
        let most = self.rule.most(slot, item, &self.slots);
        if let Some(place) = self.slots.get_mut(slot) {
            *place = there;
        }
        most.min(def.stack.unwrap_or(u32::MAX))
            .saturating_sub(count)
            // So that `count` can always count them.
            .min(u32::MAX - self.count(item))
    }

    /// Puts as many as fit into a slot, and returns how many.
    fn put(&mut self, defs: &ItemDefs<K>, slot: usize, item: &K, count: u32) -> u32 {
        let put = count.min(self.room(defs, slot, item));
        self.place(slot, item.clone(), put);
        put
    }

    /// Whether all of it fit. If not, some of it may be in the slot.
    fn put_whole(&mut self, defs: &ItemDefs<K>, slot: usize, stack: Option<Stack<K>>) -> bool {
        match stack {
            Some(Stack { item, count }) => self.put(defs, slot, &item, count) == count,
            None => slot < self.slots.len(),
        }
    }

    /// Adds to a slot that is empty or has the same item, without asking whether it fits.
    fn place(&mut self, slot: usize, item: K, count: u32) {
        match self.slots.get_mut(slot) {
            Some(Some(stack)) => stack.count += count,
            Some(empty) if count > 0 => *empty = Some(Stack { item, count }),
            _ => {}
        }
    }

    fn take_out(&mut self, slot: usize, count: u32) -> Option<Stack<K>> {
        let place = self.slots.get_mut(slot)?;
        let stack = place.as_mut()?;
        let count = count.min(stack.count);
        let item = stack.item.clone();
        stack.count -= count;
        if stack.count == 0 {
            *place = None;
        }
        (count > 0).then_some(Stack { item, count })
    }

    /// Makes the slot after the last one, if that is the one to reach and the inventory grows.
    fn reach(&mut self, slot: usize) {
        if self.grows && slot == self.slots.len() {
            self.slots.push(None);
        }
    }

    /// An inventory that grows has no empty slots at its end.
    fn trim(&mut self) {
        while self.grows && self.slots.last().is_some_and(Option::is_none) {
            self.slots.pop();
        }
    }
}

/// A save may have been edited, or be damaged.
#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
struct Saved<K> {
    slots: Vec<Option<Stack<K>>>,
    grows: bool,
}

#[cfg(feature = "serde")]
impl<K: ItemId, R: SlotRule<K>> From<Saved<K>> for Inventory<K, R> {
    fn from(saved: Saved<K>) -> Self {
        let slots = saved.slots.into_iter();
        let mut inventory = Self {
            slots: slots
                .map(|slot| slot.filter(|stack| stack.count > 0))
                .collect(),
            grows: saved.grows,
            rule: R::default(),
        };
        inventory.trim();
        inventory
    }
}
