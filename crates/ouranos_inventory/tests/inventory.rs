//! The rules of an inventory: stacking, what doesn't fit, moving, splitting, sorting, and rules for
//! slots.
#![allow(clippy::unwrap_used)]

use ouranos_inventory::{BadItem, InventoryReport, ItemDef, ItemDefs, SlotRule, Stack};
use ouranos_rng::{Draw, SeededRng};

type Inventory<R = ()> = ouranos_inventory::Inventory<&'static str, R>;

/// Potions stack to 10, and swords not at all. In the order of their ids: gold, potion, sword.
fn defs() -> ItemDefs<&'static str> {
    ItemDefs::new([
        ("potion", ItemDef::stacks_to(10)),
        ("sword", ItemDef::single()),
        ("gold", ItemDef::unlimited()),
    ])
    .unwrap()
}

/// Puts these into its first slots.
fn with<R: SlotRule<&'static str>>(
    mut inventory: Inventory<R>,
    slots: &[(&'static str, u32)],
) -> Inventory<R> {
    let mut hand = Inventory::<R>::new(1);
    for (slot, &(item, count)) in slots.iter().enumerate() {
        assert_eq!(hand.add(&defs(), item, count), 0);
        assert_eq!(
            hand.move_to_other(&defs(), 0, &mut inventory, slot, count),
            count
        );
    }
    inventory
}

fn shown<R: SlotRule<&'static str>>(inventory: &Inventory<R>) -> Vec<(&'static str, u32)> {
    let slots = inventory.slots().iter();
    slots
        .map(|slot| slot.as_ref().map_or(("", 0), |it| (it.item, it.count)))
        .collect()
}

fn report(id: &'static str, before: u32, after: u32) -> InventoryReport<&'static str> {
    InventoryReport { id, before, after }
}

#[test]
fn adding_fills_stacks_first_and_then_empty_slots_in_order() {
    let mut bag = with(Inventory::<()>::new(5), &[("sword", 1)]);
    assert_eq!(bag.add(&defs(), "potion", 4), 0);
    assert_eq!(bag.add(&defs(), "gold", 7), 0);
    assert_eq!(bag.move_to(&defs(), 1, 4, 4), 4);

    assert_eq!(bag.add(&defs(), "potion", 9), 0);

    let expected = [
        ("sword", 1),
        ("potion", 3),
        ("gold", 7),
        ("", 0),
        ("potion", 10),
    ];
    assert_eq!(shown(&bag), expected);
}

#[test]
fn what_does_not_fit_is_returned() {
    let mut bag = Inventory::<()>::new(2);
    assert_eq!(bag.add(&defs(), "potion", 25), 5);
    assert_eq!(shown(&bag), [("potion", 10), ("potion", 10)]);
    assert_eq!(bag.add(&defs(), "sword", 1), 1);
    assert_eq!(bag.add(&defs(), "potion", 0), 0);
}

#[test]
fn an_item_without_a_limit_needs_one_slot() {
    let mut bag = Inventory::<()>::new(2);
    assert_eq!(bag.add(&defs(), "gold", 4_000_000_000), 0);
    assert_eq!(shown(&bag), [("gold", 4_000_000_000), ("", 0)]);
}

#[test]
fn no_more_of_an_item_fits_than_can_be_counted() {
    let mut bag = Inventory::<()>::new(2);
    assert_eq!(bag.add(&defs(), "gold", u32::MAX - 1), 0);
    assert_eq!(bag.add(&defs(), "gold", 5), 4);
    assert_eq!(bag.count(&"gold"), u32::MAX);
}

#[test]
fn an_item_without_rules_is_not_added_or_moved_but_can_be_taken_out() {
    let mut bag = Inventory::<()>::new(2);
    assert_eq!(bag.add(&defs(), "unheard of", 3), 3);
    assert!(bag.is_empty());

    let old = ItemDefs::new([("relic", ItemDef::stacks_to(5))]).unwrap();
    assert_eq!(bag.add(&old, "relic", 2), 0);
    assert_eq!(bag.move_to(&defs(), 0, 1, 2), 0);
    assert!(!bag.swap(&defs(), 0, 1));
    assert_eq!(bag.split(&defs(), 0, 1), None);
    assert_eq!(shown(&bag), [("relic", 2), ("", 0)]);
    assert_eq!(bag.remove(&"relic", 1), 1);
    assert_eq!(bag.take(0, 1).unwrap().item, "relic");
    assert!(bag.is_empty());
}

#[test]
fn removing_takes_from_the_last_slot_and_says_how_many_there_were() {
    let slots = [("potion", 10), ("sword", 1), ("potion", 10), ("potion", 3)];
    let mut bag = with(Inventory::<()>::new(4), &slots);

    assert_eq!(bag.remove(&"potion", 5), 5);
    let expected = [("potion", 10), ("sword", 1), ("potion", 8), ("", 0)];
    assert_eq!(shown(&bag), expected);
    assert_eq!(bag.remove(&"potion", 100), 18);
    assert_eq!(bag.remove(&"potion", 1), 0);
    assert_eq!(shown(&bag), [("", 0), ("sword", 1), ("", 0), ("", 0)]);
}

#[test]
fn counting_goes_over_all_slots() {
    let slots = [("potion", 10), ("sword", 1), ("potion", 2)];
    let bag = with(Inventory::<()>::new(3), &slots);
    assert_eq!(bag.count(&"potion"), 12);
    assert!(bag.has(&"potion", 12));
    assert!(!bag.has(&"potion", 13));
    assert!(bag.has(&"gold", 0));
}

#[test]
fn taking_empties_only_that_slot() {
    let mut bag = with(Inventory::<()>::new(2), &[("potion", 10), ("potion", 4)]);
    let taken = |item, count| Some(Stack { item, count });

    assert_eq!(bag.take(0, 3), taken("potion", 3));
    assert_eq!(bag.take(1, 99), taken("potion", 4));
    assert_eq!(shown(&bag), [("potion", 7), ("", 0)]);
    assert_eq!(bag.take(0, 0), None);
    assert_eq!(bag.take(1, 1), None);
    assert_eq!(bag.take(2, 1), None);
}

#[test]
fn moving_goes_to_an_empty_slot_or_onto_the_same_item() {
    let mut bag = with(Inventory::<()>::new(3), &[("potion", 8), ("potion", 5)]);

    assert_eq!(bag.move_to(&defs(), 1, 2, 2), 2);
    assert_eq!(shown(&bag), [("potion", 8), ("potion", 3), ("potion", 2)]);
    // Two fit, and the third stays.
    assert_eq!(bag.move_to(&defs(), 1, 0, 3), 2);
    assert_eq!(shown(&bag), [("potion", 10), ("potion", 1), ("potion", 2)]);
    assert_eq!(bag.move_to(&defs(), 1, 2, u32::MAX), 1);
    assert_eq!(shown(&bag), [("potion", 10), ("", 0), ("potion", 3)]);
}

#[test]
fn moving_nowhere_or_onto_another_item_does_nothing() {
    let mut bag = with(Inventory::<()>::new(3), &[("potion", 8), ("sword", 1)]);
    let before = bag.clone();
    for (from, to) in [(0, 1), (1, 0), (0, 0), (2, 0), (0, 3), (7, 0)] {
        assert_eq!(bag.move_to(&defs(), from, to, 9), 0, "{from} to {to}");
    }
    assert_eq!(bag, before);
}

#[test]
fn moving_to_another_inventory_takes_only_what_fits_there() {
    let mut chest = with(Inventory::<()>::new(2), &[("potion", 7), ("sword", 1)]);
    let mut bag = with(Inventory::<()>::new(1), &[("potion", 6)]);

    assert_eq!(chest.move_to_other(&defs(), 0, &mut bag, 0, 5), 4);
    assert_eq!(chest.move_to_other(&defs(), 1, &mut bag, 0, 1), 0);
    assert_eq!(chest.move_to_other(&defs(), 0, &mut bag, 1, 1), 0);

    assert_eq!(shown(&chest), [("potion", 3), ("sword", 1)]);
    assert_eq!(shown(&bag), [("potion", 10)]);
}

#[test]
fn swapping_exchanges_two_slots_also_with_an_empty_one() {
    let mut bag = with(Inventory::<()>::new(3), &[("potion", 8), ("sword", 1)]);

    assert!(bag.swap(&defs(), 0, 1));
    assert_eq!(shown(&bag), [("sword", 1), ("potion", 8), ("", 0)]);
    assert!(bag.swap(&defs(), 2, 1));
    assert_eq!(shown(&bag), [("sword", 1), ("", 0), ("potion", 8)]);
    // There is no slot 3, and nothing to exchange with it either.
    for (a, b) in [(0, 3), (3, 0), (1, 3), (3, 1)] {
        assert!(!bag.swap(&defs(), a, b), "{a} with {b}");
    }
    assert_eq!(shown(&bag), [("sword", 1), ("", 0), ("potion", 8)]);
}

#[test]
fn swapping_works_between_inventories() {
    let mut chest = with(Inventory::<()>::new(1), &[("gold", 90)]);
    let mut bag = with(Inventory::<()>::new(1), &[("sword", 1)]);

    assert!(chest.swap_with_other(&defs(), 0, &mut bag, 0));
    assert_eq!(
        (shown(&chest), shown(&bag)),
        (vec![("sword", 1)], vec![("gold", 90)])
    );
    assert!(!chest.swap_with_other(&defs(), 0, &mut bag, 1));
    assert!(!chest.swap_with_other(&defs(), 1, &mut bag, 0));
    assert_eq!(
        (shown(&chest), shown(&bag)),
        (vec![("sword", 1)], vec![("gold", 90)])
    );
}

#[test]
fn splitting_puts_a_part_into_the_first_empty_slot() {
    let mut bag = with(Inventory::<()>::new(4), &[("potion", 9), ("sword", 1)]);

    assert_eq!(bag.split(&defs(), 0, 4), Some(2));
    let expected = [("potion", 5), ("sword", 1), ("potion", 4), ("", 0)];
    assert_eq!(shown(&bag), expected);

    // Nothing, everything, one that can't be split, an empty slot, and none.
    for (slot, count) in [(0, 0), (0, 5), (0, 6), (1, 1), (3, 1), (4, 1)] {
        assert_eq!(
            bag.split(&defs(), slot, count),
            None,
            "{count} of slot {slot}"
        );
    }
    assert_eq!(shown(&bag), expected);
    assert_eq!(bag.split(&defs(), 0, 1), Some(3));
    assert_eq!(bag.split(&defs(), 0, 1), None);
    assert_eq!(bag.count(&"potion"), 9);
}

#[test]
fn sorting_orders_by_id_and_makes_whole_stacks() {
    let slots = [
        ("sword", 1),
        ("potion", 6),
        ("sword", 1),
        ("gold", 3),
        ("potion", 7),
    ];
    let mut bag = with(Inventory::<()>::new(6), &slots);
    assert!(bag.sort(&defs()));
    let expected = [
        ("gold", 3),
        ("potion", 10),
        ("potion", 3),
        ("sword", 1),
        ("sword", 1),
        ("", 0),
    ];
    assert_eq!(shown(&bag), expected);
}

#[test]
fn sorting_leaves_an_item_without_rules_where_it_is() {
    let old = ItemDefs::new([("relic", ItemDef::stacks_to(5))]).unwrap();
    let mut bag = with(Inventory::<()>::new(3), &[("sword", 1)]);
    assert_eq!(bag.add(&old, "relic", 2), 0);
    assert_eq!(bag.add(&defs(), "gold", 1), 0);

    assert!(bag.sort(&defs()));
    assert_eq!(shown(&bag), [("gold", 1), ("relic", 2), ("sword", 1)]);
}

#[test]
fn a_stack_that_is_too_large_by_new_rules_only_gets_smaller() {
    let mut bag = with(Inventory::<()>::new(2), &[("potion", 10)]);
    let stricter = ItemDefs::new([("potion", ItemDef::stacks_to(4))]).unwrap();

    assert_eq!(bag.add(&stricter, "potion", 5), 1);
    assert_eq!(shown(&bag), [("potion", 10), ("potion", 4)]);
    assert_eq!(bag.move_to(&stricter, 1, 0, 1), 0);
    // Three stacks of 4 and one of 2 don't fit in two slots.
    assert!(!bag.sort(&stricter));
    assert_eq!(shown(&bag), [("potion", 10), ("potion", 4)]);
}

#[test]
fn a_growing_inventory_makes_slots_and_drops_empty_ones_at_its_end() {
    let mut store = Inventory::<()>::growing();
    assert_eq!(store.slots().len(), 0);
    assert_eq!(store.add(&defs(), "potion", 25), 0);
    assert_eq!(store.add(&defs(), "sword", 2), 0);
    assert_eq!(store.slots().len(), 5);

    // An empty slot in the middle stays, so the others keep their numbers.
    assert_eq!(store.remove(&"potion", 25), 25);
    let expected = [("", 0), ("", 0), ("", 0), ("sword", 1), ("sword", 1)];
    assert_eq!(shown(&store), expected);
    assert!(store.take(4, 1).is_some());
    assert_eq!(store.slots().len(), 4);
    assert!(store.take(3, 1).is_some());
    assert_eq!(store, Inventory::growing());
}

#[test]
fn a_growing_inventory_can_be_moved_into_just_after_its_end() {
    let mut store = with(Inventory::<()>::growing(), &[("potion", 5), ("sword", 1)]);

    assert_eq!(store.move_to(&defs(), 0, 3, 1), 0);
    assert_eq!(store.move_to(&defs(), 0, 2, 1), 1);
    assert_eq!(shown(&store), [("potion", 4), ("sword", 1), ("potion", 1)]);
    assert_eq!(store.split(&defs(), 0, 1), Some(3));
    assert!(store.swap(&defs(), 1, 4));
    let expected = [
        ("potion", 3),
        ("", 0),
        ("potion", 1),
        ("potion", 1),
        ("sword", 1),
    ];
    assert_eq!(shown(&store), expected);
    assert!(store.sort(&defs()));
    assert_eq!(shown(&store), [("potion", 5), ("sword", 1)]);
}

#[test]
fn a_growing_inventory_swaps_its_last_two_slots() {
    let mut store = with(
        Inventory::<()>::growing(),
        &[("gold", 5), ("potion", 2), ("sword", 1)],
    );
    assert!(store.swap(&defs(), 1, 2));
    assert_eq!(shown(&store), [("gold", 5), ("sword", 1), ("potion", 2)]);
}

#[test]
fn a_growing_inventory_reaches_its_next_slot_from_either_side_of_a_swap() {
    let mut store = with(Inventory::<()>::growing(), &[("potion", 5), ("sword", 1)]);
    assert!(store.swap(&defs(), 2, 0));
    assert_eq!(shown(&store), [("", 0), ("sword", 1), ("potion", 5)]);

    let mut bag = with(Inventory::<()>::new(2), &[("gold", 1), ("gold", 2)]);
    assert!(store.swap_with_other(&defs(), 3, &mut bag, 0));
    assert!(bag.swap_with_other(&defs(), 1, &mut store, 4));
    assert!(bag.is_empty());
    let expected = [
        ("", 0),
        ("sword", 1),
        ("potion", 5),
        ("gold", 1),
        ("gold", 2),
    ];
    assert_eq!(shown(&store), expected);
}

#[test]
fn a_growing_inventory_keeps_no_empty_slot_that_nothing_went_into() {
    let old = ItemDefs::new([("relic", ItemDef::stacks_to(5))]).unwrap();
    let mut store = Inventory::<()>::growing();
    assert_eq!(store.add(&old, "relic", 5), 0);
    let before = store.clone();

    assert_eq!(store.move_to(&defs(), 0, 1, 1), 0);
    assert_eq!(store, before);
    assert_eq!(store.split(&defs(), 0, 1), None);
    assert_eq!(store, before);
    assert!(!store.swap(&defs(), 0, 1));
    assert_eq!(store, before);
    let mut bag = with(Inventory::<()>::new(1), &[("gold", 1)]);
    assert_eq!(bag.move_to_other(&defs(), 0, &mut store, 1, 0), 0);
    assert_eq!(store, before);

    // Nor one that the last stack left.
    let mut store = with(Inventory::<()>::growing(), &[("potion", 5), ("potion", 3)]);
    assert_eq!(store.move_to(&defs(), 1, 0, 3), 3);
    assert_eq!(shown(&store), [("potion", 8)]);
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Accepts {
    #[default]
    Anything,
    /// Slot 0 is for a sword, and slot 1 for three potions.
    Belt,
    /// A sword weighs 5, and anything else 1.
    UpToWeight(u32),
}

fn weight(item: &str) -> u32 {
    if item == "sword" { 5 } else { 1 }
}

impl SlotRule<&'static str> for Accepts {
    fn most(
        &self,
        slot: usize,
        item: &&'static str,
        others: &[Option<Stack<&'static str>>],
    ) -> u32 {
        match self {
            Self::Anything => u32::MAX,
            Self::Belt => match (slot, *item) {
                (0, "sword") => 1,
                (1, "potion") => 3,
                _ => 0,
            },
            Self::UpToWeight(limit) => {
                assert_eq!(
                    others.get(slot),
                    Some(&None),
                    "the slot in question is empty"
                );
                let others = others.iter().flatten();
                let carried: u32 = others.map(|stack| weight(stack.item) * stack.count).sum();
                limit.saturating_sub(carried) / weight(item)
            }
        }
    }
}

#[test]
fn a_rule_decides_what_goes_into_which_slot_and_how_much() {
    let mut belt = Inventory::new(3).with_rule(Accepts::Belt);
    assert_eq!(belt.add(&defs(), "gold", 1), 1);
    assert_eq!(belt.add(&defs(), "potion", 5), 2);
    assert_eq!(belt.add(&defs(), "sword", 2), 1);
    assert_eq!(shown(&belt), [("sword", 1), ("potion", 3), ("", 0)]);

    assert_eq!(belt.move_to(&defs(), 1, 2, 1), 0);
    assert!(!belt.swap(&defs(), 0, 1));
    assert_eq!(belt.split(&defs(), 1, 1), None);
    assert!(belt.sort(&defs()));
    assert_eq!(shown(&belt), [("sword", 1), ("potion", 3), ("", 0)]);
}

#[test]
fn a_rule_holds_for_both_sides_of_a_swap() {
    let slots = [("sword", 1), ("gold", 1), ("potion", 4)];
    let mut bag = with(Inventory::<Accepts>::new(3), &slots);
    let mut belt = Inventory::new(2).with_rule(Accepts::Belt);
    assert_eq!(belt.add(&defs(), "sword", 1), 0);
    assert_eq!(belt.add(&defs(), "potion", 2), 0);
    let before = (bag.clone(), belt.clone());

    // The bag would take the sword, but the belt doesn't take gold, nor all four potions.
    assert!(!bag.swap_with_other(&defs(), 1, &mut belt, 0));
    assert!(!belt.swap_with_other(&defs(), 0, &mut bag, 1));
    assert!(!bag.swap_with_other(&defs(), 2, &mut belt, 1));
    assert_eq!((&bag, &belt), (&before.0, &before.1));
    assert!(bag.swap_with_other(&defs(), 0, &mut belt, 0));

    assert_eq!(bag.move_to_other(&defs(), 2, &mut belt, 1, 4), 1);
    assert_eq!(shown(&belt), [("sword", 1), ("potion", 3)]);
}

#[test]
fn a_rule_can_be_about_the_inventory_as_a_whole() {
    let mut bag = Inventory::new(4).with_rule(Accepts::UpToWeight(12));
    assert_eq!(bag.add(&defs(), "sword", 1), 0);
    assert_eq!(bag.add(&defs(), "potion", 9), 2);
    assert_eq!(bag.add(&defs(), "sword", 1), 1);

    // It is full, and nothing gets heavier by changing slots.
    assert_eq!(bag.move_to(&defs(), 1, 3, 7), 7);
    assert!(bag.swap(&defs(), 0, 3));
    assert_eq!(bag.split(&defs(), 0, 3), Some(1));
    assert!(bag.sort(&defs()));
    assert_eq!(shown(&bag), [("potion", 7), ("sword", 1), ("", 0), ("", 0)]);
}

#[test]
fn an_inventory_over_its_limit_keeps_everything_and_things_only_come_out() {
    let mut bag = Inventory::new(3).with_rule(Accepts::UpToWeight(12));
    assert_eq!(bag.add(&defs(), "sword", 1), 0);
    assert_eq!(bag.add(&defs(), "potion", 7), 0);
    let before = bag.clone();

    bag.set_rule(Accepts::UpToWeight(5));
    assert_eq!(bag.rule(), &Accepts::UpToWeight(5));
    assert_eq!(bag.add(&defs(), "potion", 1), 1);
    assert_eq!(bag.move_to(&defs(), 1, 2, 7), 0);
    assert!(!bag.swap(&defs(), 0, 1));
    assert!(!bag.sort(&defs()));
    assert_eq!(bag.slots(), before.slots());

    assert_eq!(bag.take(1, 7).unwrap().count, 7);
    assert_eq!(bag.move_to(&defs(), 0, 2, 1), 1);
}

#[test]
fn splitting_skips_a_slot_that_does_not_accept_the_whole_part() {
    /// Slot 1 takes only one of anything.
    #[derive(Clone, Debug, Default, PartialEq)]
    struct Narrow;

    impl SlotRule<&'static str> for Narrow {
        fn most(&self, slot: usize, _: &&'static str, _: &[Option<Stack<&'static str>>]) -> u32 {
            if slot == 1 { 1 } else { u32::MAX }
        }
    }

    let mut bag = with(Inventory::<Narrow>::new(3), &[("potion", 9)]);
    assert_eq!(bag.split(&defs(), 0, 4), Some(2));
    assert_eq!(bag.split(&defs(), 0, 2), None);
    assert_eq!(bag.split(&defs(), 0, 1), Some(1));
    assert_eq!(shown(&bag), [("potion", 4), ("potion", 1), ("potion", 4)]);
}

#[test]
fn a_growing_inventory_stops_where_its_rule_does() {
    let mut store = Inventory::growing().with_rule(Accepts::UpToWeight(12));
    assert_eq!(store.add(&defs(), "sword", 100), 98);
    assert_eq!(shown(&store), [("sword", 1), ("sword", 1)]);
}

#[test]
fn sorting_that_a_rule_forbids_changes_nothing() {
    /// Slot 1 is only for swords.
    #[derive(Clone, Debug, Default, PartialEq)]
    struct Second;

    impl SlotRule<&'static str> for Second {
        fn most(&self, slot: usize, item: &&'static str, _: &[Option<Stack<&'static str>>]) -> u32 {
            if slot != 1 || *item == "sword" {
                u32::MAX
            } else {
                0
            }
        }
    }

    let defs = ItemDefs::new([("sword", ItemDef::single()), ("wand", ItemDef::single())]).unwrap();
    let mut rack = Inventory::<Second>::new(2);
    assert_eq!(rack.add(&defs, "wand", 1), 0);
    assert_eq!(rack.add(&defs, "sword", 1), 0);

    // The sword would come first, and then the wand would have no slot.
    assert!(!rack.sort(&defs));
    assert_eq!(shown(&rack), [("wand", 1), ("sword", 1)]);
}

#[test]
fn a_report_has_each_item_once_in_the_order_of_their_ids() {
    let mut bag = with(Inventory::<()>::new(5), &[("sword", 1), ("potion", 5)]);
    let before = bag.clone();
    assert_eq!(bag.reports_since(&before), []);

    assert_eq!(bag.add(&defs(), "potion", 12), 0);
    assert_eq!(bag.add(&defs(), "gold", 3), 0);
    bag.remove(&"sword", 1);
    let expected = [
        report("gold", 0, 3),
        report("potion", 5, 17),
        report("sword", 1, 0),
    ];
    assert_eq!(bag.reports_since(&before), expected);
}

#[test]
fn slots_that_a_growing_inventory_makes_or_drops_are_reported_too() {
    let mut store = Inventory::<()>::growing();
    let empty = store.clone();
    assert_eq!(store.add(&defs(), "sword", 2), 0);
    assert_eq!(store.reports_since(&empty), [report("sword", 0, 2)]);
    assert_eq!(empty.reports_since(&store), [report("sword", 2, 0)]);
}

#[test]
fn an_item_that_only_changed_slots_is_reported_with_equal_numbers() {
    let mut bag = with(
        Inventory::<()>::new(4),
        &[("sword", 1), ("potion", 5), ("gold", 1)],
    );

    let before = bag.clone();
    bag.move_to(&defs(), 1, 3, 2);
    assert_eq!(bag.reports_since(&before), [report("potion", 5, 5)]);

    let before = bag.clone();
    bag.swap(&defs(), 0, 2);
    assert_eq!(
        bag.reports_since(&before),
        [report("gold", 1, 1), report("sword", 1, 1)]
    );
}

#[test]
fn rules_that_make_no_sense_are_an_error() {
    let error = |defs: &[(&'static str, ItemDef)]| ItemDefs::new(defs.to_vec()).unwrap_err();

    let empty = error(&[("gold", ItemDef::default()), ("air", ItemDef::stacks_to(0))]);
    assert_eq!((empty.id, empty.problem), ("air", BadItem::NoStack));
    assert_eq!(empty.to_string(), r#"item "air" can't have stacks of 0"#);
    let twice = error(&[("gold", ItemDef::unlimited()), ("gold", ItemDef::single())]);
    assert_eq!((twice.id, twice.problem), ("gold", BadItem::Twice));
    assert_eq!(twice.to_string(), r#"item "gold" is defined twice"#);
}

#[test]
fn nothing_is_ever_lost_or_made_or_put_where_it_does_not_fit() {
    let defs = defs();
    let mut rng = SeededRng::new(68, 0);
    let mut pick = |most: usize| rng.int(0..=most as i32) as usize;
    let items = ["gold", "potion", "sword"];

    for round in 0..300 {
        let mut all = [
            Inventory::growing(),
            Inventory::new(4),
            Inventory::new(3).with_rule(Accepts::Belt),
            Inventory::new(6).with_rule(Accepts::UpToWeight(20)),
        ];
        let mut there = [0; 3];
        for step in 0..60 {
            let (one, slot, to, count) = (pick(3), pick(6), pick(6), pick(12) as u32);
            let mut inventory = all[one].clone();
            let mut other = all[(one + 1) % 4].clone();
            match pick(7) {
                0 | 1 => {
                    let item = pick(2);
                    there[item] += count - inventory.add(&defs, items[item], count);
                }
                2 => {
                    let item = pick(2);
                    there[item] -= inventory.remove(&items[item], count);
                }
                3 => drop(inventory.move_to(&defs, slot, to, count)),
                4 => drop(inventory.move_to_other(&defs, slot, &mut other, to, count)),
                5 => drop(inventory.swap(&defs, slot, to)),
                6 => drop(inventory.swap_with_other(&defs, slot, &mut other, to)),
                _ => {
                    inventory.split(&defs, slot, count);
                    inventory.sort(&defs);
                }
            }
            all[one] = inventory;
            all[(one + 1) % 4] = other;

            let at = format!("round {round}, step {step}: {all:?}");
            for (item, there) in items.iter().zip(there) {
                let found: u32 = all.iter().map(|inventory| inventory.count(item)).sum();
                assert_eq!(found, there, "{item} in {at}");
            }
            assert_ne!(all[0].slots().last(), Some(&None), "{at}");
            assert_eq!([all[1].slots().len(), all[2].slots().len()], [4, 3], "{at}");
            for (index, inventory) in all.iter().enumerate() {
                for (slot, stack) in inventory.slots().iter().enumerate() {
                    let Some(Stack { item, count }) = stack else {
                        continue;
                    };
                    let mut others = inventory.slots().to_vec();
                    others[slot] = None;
                    let most = inventory.rule().most(slot, item, &others);
                    let stack = defs.get(item).unwrap().stack.unwrap_or(u32::MAX);
                    assert!(
                        (1..=most.min(stack)).contains(count),
                        "{index}/{slot} in {at}"
                    );
                }
            }
        }
    }
}
