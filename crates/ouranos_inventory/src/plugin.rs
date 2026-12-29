use core::marker::PhantomData;

use bevy_app::{App, Plugin};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemParam;

use crate::{Inventory, InventoryReport, ItemDefs, ItemId, SlotRule, Stack};

/// Makes [`InventoryMut`] and [`InventoryMessage`] work. It runs nothing: an inventory only changes
/// when something changes it.
///
/// `R` is what the slots accept, the same type for every inventory in the game.
pub struct InventoryPlugin<K: ItemId, R = ()> {
    defs: Option<ItemDefs<K>>,
    rule: PhantomData<fn() -> R>,
}

impl<K: ItemId, R> InventoryPlugin<K, R> {
    /// Takes the definitions, and makes them a resource.
    #[must_use]
    pub fn new(defs: ItemDefs<K>) -> Self {
        Self {
            defs: Some(defs),
            ..Self::without_defs()
        }
    }

    /// Waits until the game inserts the [`ItemDefs`], as when they are read from a file. Until then
    /// no inventory changes.
    #[must_use]
    pub fn without_defs() -> Self {
        Self {
            defs: None,
            rule: PhantomData,
        }
    }
}

impl<K: ItemId, R: SlotRule<K>> Plugin for InventoryPlugin<K, R> {
    fn build(&self, app: &mut App) {
        if let Some(defs) = &self.defs {
            app.insert_resource(defs.clone());
        }
        app.add_message::<InventoryMessage<K>>();
    }
}

/// An item came into the inventory of an entity, left it, or went to another slot in it. The entity
/// may be gone by the time this is read.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryMessage<K: ItemId> {
    /// Whose inventory.
    pub entity: Entity,
    /// What happened.
    pub report: InventoryReport<K>,
}

/// Changes inventories and announces it, for any system. An entity that is gone or has no inventory
/// is left alone, and the answer is then that nothing fit, moved or was there.
///
/// A change made straight to the [`Inventory`] component works too, but only its caller knows.
#[derive(SystemParam)]
pub struct InventoryMut<'w, 's, K: ItemId, R: SlotRule<K> = ()> {
    defs: Option<Res<'w, ItemDefs<K>>>,
    inventories: Query<'w, 's, &'static mut Inventory<K, R>>,
    messages: MessageWriter<'w, InventoryMessage<K>>,
}

impl<K: ItemId, R: SlotRule<K>> InventoryMut<'_, '_, K, R> {
    /// Puts items in, see [`Inventory::add`]. Returns how many didn't fit.
    #[must_use]
    pub fn add(&mut self, entity: Entity, item: K, count: u32) -> u32 {
        let defs = self.defs.as_deref();
        if defs.is_some_and(|defs| defs.get(&item).is_none()) {
            log::error!("no ItemDef for {item:?}, so it was not added");
        }
        self.change(entity, |inventory, defs| inventory.add(defs, item, count))
            .unwrap_or(count)
    }

    /// Takes away this many of an item, or all there are. Returns how many.
    pub fn remove(&mut self, entity: Entity, item: &K, count: u32) -> u32 {
        self.change(entity, |inventory, _| inventory.remove(item, count))
            .unwrap_or_default()
    }

    /// Takes this many items out of one slot, or all there are. `None` if that is nothing.
    pub fn take(&mut self, entity: Entity, slot: usize, count: u32) -> Option<Stack<K>> {
        self.change(entity, |inventory, _| inventory.take(slot, count))
            .flatten()
    }

    /// Moves this many items from a slot to another one, of the same entity or not, or as many as
    /// fit there: nothing if there is another item in it. Returns how many.
    pub fn move_to(&mut self, from: (Entity, usize), to: (Entity, usize), count: u32) -> u32 {
        if from.0 == to.0 {
            let within = |inventory: &mut Inventory<K, R>, defs: &ItemDefs<K>| {
                inventory.move_to(defs, from.1, to.1, count)
            };
            return self.change(from.0, within).unwrap_or_default();
        }
        self.change_both(from.0, to.0, |inventory, other, defs| {
            inventory.move_to_other(defs, from.1, other, to.1, count)
        })
        .unwrap_or_default()
    }

    /// Exchanges what is in two slots, of the same entity or not. Returns whether it did: not if
    /// one of them doesn't accept all it would get.
    pub fn swap(&mut self, a: (Entity, usize), b: (Entity, usize)) -> bool {
        if a.0 == b.0 {
            return self
                .change(a.0, |inventory, defs| inventory.swap(defs, a.1, b.1))
                .unwrap_or_default();
        }
        self.change_both(a.0, b.0, |inventory, other, defs| {
            inventory.swap_with_other(defs, a.1, other, b.1)
        })
        .unwrap_or_default()
    }

    /// Moves a part of a stack to the first empty slot that accepts it. Returns which one.
    pub fn split(&mut self, entity: Entity, slot: usize, count: u32) -> Option<usize> {
        self.change(entity, |inventory, defs| inventory.split(defs, slot, count))
            .flatten()
    }

    /// Puts the items in the order of their ids, see [`Inventory::sort`]. Returns whether it did.
    pub fn sort(&mut self, entity: Entity) -> bool {
        self.change(entity, |inventory, defs| inventory.sort(defs))
            .unwrap_or_default()
    }

    /// Does several things as one change, and announces what they come to. Returns what `change`
    /// does, or `None` if the entity has no inventory, or there are no [`ItemDefs`] yet.
    pub fn change<T>(
        &mut self,
        entity: Entity,
        change: impl FnOnce(&mut Inventory<K, R>, &ItemDefs<K>) -> T,
    ) -> Option<T> {
        let defs = inserted(self.defs.as_deref())?;
        let mut inventory = self.inventories.get_mut(entity).ok()?;
        let before = inventory.clone();
        let result = change(inventory.bypass_change_detection(), defs);
        announce(entity, inventory, &before, &mut self.messages);
        Some(result)
    }

    /// The inventory of an entity.
    #[must_use]
    pub fn get(&self, entity: Entity) -> Option<&Inventory<K, R>> {
        self.inventories.get(entity).ok()
    }

    fn change_both<T>(
        &mut self,
        a: Entity,
        b: Entity,
        change: impl FnOnce(&mut Inventory<K, R>, &mut Inventory<K, R>, &ItemDefs<K>) -> T,
    ) -> Option<T> {
        let defs = inserted(self.defs.as_deref())?;
        let [mut one, mut other] = self.inventories.get_many_mut([a, b]).ok()?;
        let before = (one.clone(), other.clone());
        let result = change(
            one.bypass_change_detection(),
            other.bypass_change_detection(),
            defs,
        );
        announce(a, one, &before.0, &mut self.messages);
        announce(b, other, &before.1, &mut self.messages);
        Some(result)
    }
}

fn inserted<K: ItemId>(defs: Option<&ItemDefs<K>>) -> Option<&ItemDefs<K>> {
    if defs.is_none() {
        log::error!("there are no ItemDefs yet, so no inventory was changed");
    }
    defs
}

fn announce<K: ItemId, R: SlotRule<K>>(
    entity: Entity,
    mut inventory: Mut<Inventory<K, R>>,
    before: &Inventory<K, R>,
    messages: &mut MessageWriter<InventoryMessage<K>>,
) {
    let reports = inventory.reports_since(before);
    // Something that didn't fit is no change.
    if !reports.is_empty() {
        inventory.set_changed();
    }
    let reports = reports.into_iter();
    messages.write_batch(reports.map(|report| InventoryMessage { entity, report }));
}
