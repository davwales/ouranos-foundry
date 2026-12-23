//! The rules of loot tables: what a roll can drop, how often, and what a table refuses.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use ouranos_loot::LootEntry::{Many, Nothing, One, Table};
use ouranos_loot::{Loot, LootEntry, LootTableError};
use ouranos_rng::SeededRng;

use Item::{Arrow, Crown, Gold, Potion, Shield, Sword};

type LootTable = ouranos_loot::LootTable<Item>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Arrow,
    Crown,
    Gold,
    Potion,
    Shield,
    Sword,
}

const ROLLS: u32 = 20_000;

fn rng() -> SeededRng {
    SeededRng::new(2024, 1)
}

fn drops(rolled: Vec<Loot<Item>>) -> Vec<(Item, u32)> {
    let pair = |loot: Loot<_>| (loot.item, loot.quantity);
    rolled.into_iter().map(pair).collect()
}

/// The share of rolls that dropped each item.
fn shares(table: LootTable, reweigh: impl Fn(&Item, f32) -> f32) -> impl Fn(Item) -> f64 {
    let mut rng = rng();
    let mut counts = BTreeMap::<_, u32>::new();
    for _ in 0..ROLLS {
        let mut items = drops(table.roll_with(&mut rng, &reweigh));
        items.sort_unstable();
        items.dedup_by_key(|(item, _)| *item);
        for (item, _) in items {
            *counts.entry(item).or_default() += 1;
        }
    }
    move |item| f64::from(counts.get(&item).copied().unwrap_or(0)) / f64::from(ROLLS)
}

fn unchanged(_: &Item, weight: f32) -> f32 {
    weight
}

/// A game's rule for luck, and one for what drops at all.
fn lucky(item: &Item, weight: f32) -> f32 {
    if *item == Crown { weight * 2.0 } else { weight }
}

fn without(gone: Item) -> impl Fn(&Item, f32) -> f32 {
    move |item, weight| if *item == gone { 0.0 } else { weight }
}

#[track_caller]
fn assert_near(share: f64, expected: f64) {
    assert!(
        (share - expected).abs() < 0.012,
        "{share} should be about {expected}"
    );
}

/// Recorded once. Games rely on it, so fix the code and never the drops.
#[test]
fn a_seed_always_gives_the_same_drops() {
    let entries = || {
        [
            (2.0, Nothing),
            (3.0, Many(Arrow, 1..=8)),
            (2.0, One(Potion)),
            (0.5, One(Crown)),
        ]
    };
    let picks = LootTable::pick(1..=4, entries()).unwrap();
    let distinct = LootTable::pick_distinct(1..=4, entries()).unwrap();
    let chest = LootTable::chances([
        (1.0, Many(Gold, 10..=50)),
        (0.4, One(Sword)),
        (0.5, Table(distinct.clone())),
    ])
    .unwrap();

    let rolled = |table: LootTable| -> Vec<_> {
        let mut rng = rng();
        (0..8).map(|_| drops(table.roll(&mut rng))).collect()
    };
    let expected: [&[(Item, u32)]; 8] = [
        &[(Potion, 1), (Arrow, 3)],
        &[(Potion, 1)],
        &[(Arrow, 1), (Potion, 1)],
        &[(Arrow, 3), (Arrow, 2)],
        &[(Arrow, 1), (Arrow, 8), (Potion, 1), (Arrow, 1)],
        &[(Arrow, 3), (Potion, 1)],
        &[(Crown, 1)],
        &[(Arrow, 4), (Arrow, 2)],
    ];
    assert_eq!(rolled(picks), expected);
    let expected: [&[(Item, u32)]; 8] = [
        &[(Potion, 1), (Arrow, 3)],
        &[(Potion, 1)],
        &[(Arrow, 1), (Potion, 1)],
        &[(Arrow, 3), (Potion, 1)],
        &[(Arrow, 1), (Potion, 1), (Crown, 1)],
        &[(Arrow, 3), (Potion, 1)],
        &[(Crown, 1)],
        &[(Arrow, 4)],
    ];
    assert_eq!(rolled(distinct), expected);
    let expected: [&[(Item, u32)]; 8] = [
        &[(Gold, 15)],
        &[(Gold, 50), (Arrow, 4), (Potion, 1)],
        &[(Gold, 27), (Sword, 1), (Arrow, 1), (Potion, 1)],
        &[(Gold, 46)],
        &[(Gold, 27), (Sword, 1)],
        &[(Gold, 26), (Sword, 1)],
        &[(Gold, 41), (Arrow, 2)],
        &[(Gold, 47), (Sword, 1), (Crown, 1), (Arrow, 6)],
    ];
    assert_eq!(rolled(chest), expected);
}

#[test]
fn picks_follow_their_weights() {
    let table = LootTable::pick(
        1..=1,
        [
            (5.0, Nothing),
            (3.0, One(Sword)),
            (0.0, One(Crown)),
            (2.0, One(Shield)),
        ],
    );
    let share = shares(table.unwrap(), unchanged);
    assert_near(share(Sword), 0.3);
    assert_near(share(Shield), 0.2);
    assert_eq!(share(Crown), 0.0);
}

#[test]
fn it_makes_as_many_picks_as_its_range_says() {
    let table = LootTable::pick(2..=4, [(1.0, One(Arrow))]).unwrap();
    let mut rng = rng();
    let mut counts = [0; 6];
    for _ in 0..3_000 {
        counts[table.roll(&mut rng).len()] += 1;
    }
    assert_eq!(counts.iter().sum::<u32>(), counts[2..=4].iter().sum());
    assert!(
        counts[2..=4]
            .iter()
            .all(|count| count.abs_diff(1_000) < 100)
    );
}

#[test]
fn a_quantity_is_any_number_in_its_range_but_zero_is_not_a_drop() {
    let quantities = |range: RangeInclusive<u32>| {
        let table = LootTable::chances([(1.0, Many(Gold, range))]).unwrap();
        let mut rng = rng();
        let rolled = (0..1_000).map(|_| match drops(table.roll(&mut rng))[..] {
            [] => None,
            [(Gold, quantity)] => Some(quantity),
            _ => panic!("one entry drops once"),
        });
        let mut rolled: Vec<_> = rolled.collect();
        rolled.sort_unstable();
        rolled.dedup();
        rolled
    };

    assert_eq!(quantities(2..=4), [Some(2), Some(3), Some(4)]);
    assert_eq!(quantities(0..=2), [None, Some(1), Some(2)]);
    assert_eq!(quantities(u32::MAX..=u32::MAX), [Some(u32::MAX)]);
    let any = quantities(0..=u32::MAX);
    assert!(any.first() < Some(&Some(1 << 24)) && any.last() > Some(&Some(u32::MAX - (1 << 24))));
}

#[test]
fn distinct_picks_never_repeat_an_entry_and_stop_when_none_is_left() {
    let entries = [(9.0, One(Arrow)), (1.0, One(Arrow)), (1.0, One(Crown))];
    let table = LootTable::pick_distinct(9..=9, entries).unwrap();
    let mut rng = rng();
    for _ in 0..100 {
        let mut rolled = drops(table.roll(&mut rng));
        rolled.sort_unstable();
        // Two entries may well drop the same item.
        assert_eq!(rolled, [(Arrow, 1), (Arrow, 1), (Crown, 1)]);
    }
}

#[test]
fn distinct_picks_can_come_up_with_nothing_every_time() {
    let entries = [(90.0, Nothing), (5.0, One(Sword)), (5.0, One(Shield))];
    let table = LootTable::pick_distinct(3..=3, entries).unwrap();
    let mut rng = rng();
    let empty = (0..ROLLS).filter(|_| table.roll(&mut rng).is_empty());
    assert_near(empty.count() as f64 / f64::from(ROLLS), 0.9_f64.powi(3));
}

#[test]
fn chances_are_independent_and_drop_in_the_order_of_the_table() {
    let entries = [(1.0, One(Gold)), (0.3, One(Potion)), (0.1, One(Crown))];
    let table = LootTable::chances(entries).unwrap();
    let share = shares(table.clone(), unchanged);
    assert_eq!(share(Gold), 1.0);
    assert_near(share(Potion), 0.3);
    assert_near(share(Crown), 0.1);

    let mut rng = rng();
    let all = [(Gold, 1), (Potion, 1), (Crown, 1)];
    let every_one = (0..ROLLS).filter(|_| drops(table.roll(&mut rng)) == all);
    assert_near(every_one.count() as f64 / f64::from(ROLLS), 0.03);
}

#[test]
fn a_nested_table_is_rolled_by_its_own_rules() {
    let gear = LootTable::pick(2..=2, [(3.0, One(Sword)), (1.0, One(Crown))]).unwrap();
    let table = LootTable::pick(1..=1, [(1.0, One(Gold)), (1.0, Table(gear))]).unwrap();

    let share = shares(table.clone(), unchanged);
    assert_near(share(Gold), 0.5);
    // In half of the rolls, at least one of two picks.
    assert_near(share(Crown), 0.5 * (1.0 - 0.75 * 0.75));

    let mut rng = rng();
    for _ in 0..100 {
        let rolled = drops(table.roll(&mut rng));
        assert!(rolled == [(Gold, 1)] || rolled.len() == 2 && !rolled.contains(&(Gold, 1)));
    }
}

#[test]
fn an_item_with_its_weight_set_to_zero_leaves_its_share_to_the_others() {
    let entries = [(1.0, One(Sword)), (1.0, One(Shield)), (2.0, One(Crown))];
    let share = shares(LootTable::pick(1..=1, entries).unwrap(), without(Crown));
    assert_eq!(share(Crown), 0.0);
    assert_near(share(Sword), 0.5);

    let entries = [(0.5, One(Sword)), (0.5, One(Crown))];
    let share = shares(LootTable::chances(entries).unwrap(), without(Crown));
    assert_eq!(share(Crown), 0.0);
    assert_near(share(Sword), 0.5);
}

#[test]
fn a_nested_table_with_nothing_left_in_it_is_never_picked() {
    let only_crowns = [
        LootTable::pick(1..=1, [(1.0, One(Crown)), (4.0, Many(Crown, 1..=2))]),
        LootTable::pick_distinct(1..=1, [(1.0, One(Crown))]),
        LootTable::chances([(0.1, One(Crown))]),
    ];
    for crowns in only_crowns {
        let deeper = LootTable::chances([(1.0, Table(crowns.unwrap()))]).unwrap();
        let entries = [(9.0, Table(deeper)), (1.0, One(Sword))];
        let share = shares(LootTable::pick(1..=1, entries).unwrap(), without(Crown));
        assert_eq!(share(Sword), 1.0);
    }
}

#[test]
fn luck_works_in_every_kind_of_table() {
    let picks = [(19.0, One(Sword)), (1.0, One(Crown))];
    let share = shares(LootTable::pick(1..=1, picks).unwrap(), lucky);
    assert_near(share(Crown), 2.0 / 21.0);

    let chances = [(1.0, One(Sword)), (0.2, One(Crown))];
    let share = shares(LootTable::chances(chances).unwrap(), lucky);
    assert_near(share(Crown), 0.4);
    assert_eq!(share(Sword), 1.0);
}

/// A table that drops a sword or a crown, equally often.
fn sword_or_crown() -> LootTable {
    LootTable::pick(1..=1, [(3.0, One(Sword)), (3.0, One(Crown))]).unwrap()
}

#[test]
fn luck_makes_a_nested_item_as_much_likelier_as_one_that_is_not_nested() {
    let nested = LootTable::chances([(0.2, Table(sword_or_crown()))]).unwrap();
    let share = shares(nested, lucky);
    assert_near(share(Crown), 0.2);
    assert_near(share(Sword), 0.1);

    let entries = [(1.0, Table(sword_or_crown())), (1.0, Nothing)];
    let deeper = LootTable::pick(1..=1, entries).unwrap();
    let nested = LootTable::chances([(0.4, Table(deeper))]).unwrap();
    let share = shares(nested.clone(), lucky);
    assert_near(share(Crown), 0.2);
    assert_near(share(Sword), 0.1);

    let share = shares(nested, |_, weight| weight / 2.0);
    assert_near(share(Crown), 0.05);
}

#[test]
fn luck_does_not_count_twice_for_a_nested_table_of_chances() {
    let own = LootTable::chances([(1.0, One(Sword)), (0.2, One(Crown))]).unwrap();
    let nested = LootTable::pick(1..=1, [(1.0, Table(own)), (1.0, Nothing)]).unwrap();
    let share = shares(nested, lucky);
    assert_near(share(Sword), 0.5);
    assert_near(share(Crown), 0.2);
}

#[test]
fn a_nested_item_that_is_left_out_leaves_its_share_to_the_others_in_its_table() {
    let nested = LootTable::chances([(0.5, Table(sword_or_crown()))]).unwrap();
    let share = shares(nested, without(Crown));
    assert_near(share(Sword), 0.5);

    // Also when it leaves it to one that has no weight without the game's help.
    let entries = [(1.0, One(Sword)), (0.0, One(Crown))];
    let boss = LootTable::pick(1..=1, entries).unwrap();
    let nested = LootTable::chances([(0.5, Table(boss))]).unwrap();
    let share = shares(nested, |item, _| if *item == Crown { 5.0 } else { 0.0 });
    assert_near(share(Crown), 0.5);
}

#[test]
fn a_nested_table_that_always_drops_does_so_whatever_the_weights_in_it() {
    let nested = LootTable::chances([(1.0, Table(sword_or_crown()))]).unwrap();
    let mut rng = rng();
    for _ in 0..100 {
        let rolled = nested.roll_with(&mut rng, |_, weight| weight / 2.0);
        assert_eq!(rolled.len(), 1);
    }
}

#[test]
fn weights_that_make_no_sense_count_as_zero() {
    let picks = LootTable::pick(1..=1, [(1.0, One(Sword)), (1.0, One(Crown))]).unwrap();
    let chances = LootTable::chances([(1.0, One(Sword)), (1.0, One(Crown))]).unwrap();
    for table in [picks, chances] {
        for nonsense in [-1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut rng = rng();
            for _ in 0..20 {
                let rolled =
                    table.roll_with(
                        &mut rng,
                        |item, weight| {
                            if *item == Crown { nonsense } else { weight }
                        },
                    );
                assert_eq!(drops(rolled), [(Sword, 1)]);
            }
            assert_eq!(table.roll_with(&mut rng, |_, _| nonsense), []);
        }
    }
}

#[test]
fn a_roll_uses_one_number_whatever_drops() {
    let gear = LootTable::pick(1..=3, [(1.0, Many(Sword, 1..=9)), (1.0, Nothing)]).unwrap();
    let table = LootTable::chances([(0.5, Table(gear)), (0.5, One(Crown))]).unwrap();

    let (mut rolled, mut skipped) = (rng(), rng());
    for _ in 0..50 {
        let _ = table.roll(&mut rolled);
        let _ = table.roll_with(&mut rolled, |_, _| 0.0);
        let _ = (skipped.derive(), skipped.derive());
        assert_eq!(rolled, skipped);
    }
}

#[test]
fn a_change_to_one_entry_leaves_the_drops_of_the_others_as_they_were() {
    let table = |first: (f32, LootEntry<Item>)| {
        LootTable::chances([first, (0.5, Many(Gold, 1..=99)), (0.5, One(Crown))]).unwrap()
    };
    let gear = LootTable::pick(2..=2, [(1.0, Many(Sword, 1..=9))]).unwrap();
    let (before, after) = (table((0.5, One(Sword))), table((1.0, Table(gear))));

    let (mut one, mut other) = (rng(), rng());
    for _ in 0..100 {
        let mut rolled = [before.roll(&mut one), after.roll(&mut other)].map(drops);
        for drops in &mut rolled {
            drops.retain(|(item, _)| *item != Sword);
        }
        assert_eq!(rolled[0], rolled[1]);
    }
}

#[test]
fn a_table_that_makes_no_sense_is_refused() {
    use LootTableError::{AllZero, Chance, NoEntries, Quantity, Rolls, Weight};

    let sword = || One(Sword);
    #[expect(clippy::reversed_empty_ranges, reason = "the case under test")]
    let backwards = 3..=1;

    for pick in [LootTable::pick, LootTable::pick_distinct] {
        let problem = |rolls, entries: Vec<_>| pick(rolls, entries).unwrap_err();
        assert_eq!(problem(1..=1, vec![]), NoEntries);
        assert_eq!(
            problem(1..=1, vec![(0.0, sword()), (0.0, sword())]),
            AllZero
        );
        for rolls in [0..=0, backwards.clone()] {
            assert_eq!(problem(rolls.clone(), vec![(1.0, sword())]), Rolls(rolls));
        }
        for weight in [-1.0, f32::INFINITY] {
            let entries = vec![(1.0, sword()), (weight, sword())];
            assert_eq!(problem(1..=1, entries), Weight { entry: 1, weight });
        }
        let error = problem(1..=1, vec![(f32::NAN, sword())]);
        assert!(matches!(error, Weight { entry: 0, weight } if weight.is_nan()));
        assert!(pick(0..=1, vec![(7.0, sword()), (0.0, sword())]).is_ok());
    }

    let problem = |entries: Vec<_>| LootTable::chances(entries).unwrap_err();
    assert_eq!(problem(vec![]), NoEntries);
    assert_eq!(problem(vec![(0.0, sword())]), AllZero);
    for chance in [-0.1, 1.1] {
        let entries = vec![(0.0, sword()), (chance, sword())];
        assert_eq!(problem(entries), Chance { entry: 1, chance });
    }
    let error = problem(vec![(f32::NAN, sword())]);
    assert!(matches!(error, Chance { entry: 0, chance } if chance.is_nan()));
    for quantity in [0..=0, backwards] {
        let entries = vec![(1.0, sword()), (1.0, Many(Gold, quantity.clone()))];
        assert_eq!(problem(entries), Quantity { entry: 1, quantity });
    }

    let error = LootTable::pick(1..=1, [(1.0, sword()), (-1.0, sword())]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "a loot table can't have a weight of -1 (entry 1)"
    );
}
