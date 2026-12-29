//! What each draw promises: its range, how many numbers it uses, and that it is fair.

use std::collections::BTreeSet;

use ouranos_rng::{Draw, SeededRng};

fn rng() -> SeededRng {
    SeededRng::new(2024, 1)
}

/// What `draw` leaves behind, next to a stream that drew nothing.
fn uses_a_number(draw: impl FnOnce(&mut SeededRng)) -> bool {
    let mut used = rng();
    draw(&mut used);
    used != rng()
}

#[test]
fn a_seed_or_a_salt_of_its_own_gives_other_numbers() {
    let first = |mut rng: SeededRng| rng.unit();
    assert_eq!(first(SeededRng::new(1, 1)), first(SeededRng::new(1, 1)));
    assert_ne!(first(SeededRng::new(1, 1)), first(SeededRng::new(2, 1)));
    assert_ne!(first(SeededRng::new(1, 1)), first(SeededRng::new(1, 2)));
}

#[test]
fn every_coordinate_has_a_stream_of_its_own() {
    let streams: BTreeSet<u64> = (-60..60)
        .flat_map(|x| (-60..60).map(move |y| (x, y)))
        .map(|(x, y)| SeededRng::for_coords(9, x, y, 3).unit().to_bits())
        .collect();
    assert_eq!(streams.len(), 120 * 120);
}

/// It can't be mended, or the numbers of every seed would change. If this fails, they have.
#[test]
fn two_seeds_can_share_a_stream() {
    assert_eq!(SeededRng::new(895, 7), SeededRng::new(896, 7));
}

#[test]
fn numbers_stay_inside_their_range() {
    let mut rng = rng();
    let mut dice = BTreeSet::new();
    for _ in 0..10_000 {
        assert!((0.0..1.0).contains(&rng.unit()));
        assert!((0.0..1.0).contains(&rng.unit_f32()));
        assert!((-3.0..-1.0).contains(&rng.between(-3.0, -1.0)));
        assert!((f32::MIN..f32::MAX).contains(&rng.between(f32::MIN, f32::MAX)));
        dice.insert(rng.int(1..=6));
    }
    assert_eq!(dice, BTreeSet::from([1, 2, 3, 4, 5, 6]));
}

#[test]
fn an_empty_range_gives_its_start_and_uses_no_number() {
    #[expect(clippy::reversed_empty_ranges, reason = "the case under test")]
    let backwards = 5..=1;
    assert!(!uses_a_number(|rng| {
        assert_eq!(rng.int(4..=4), 4);
        assert_eq!(rng.int(backwards), 5);
        assert_eq!(rng.between(2.0, 2.0), 2.0);
        assert_eq!(rng.between(2.0, 1.0), 2.0);
        assert_eq!(rng.between(2.0, f32::NAN), 2.0);
        assert_eq!(rng.between(2.0, f32::INFINITY), 2.0);
    }));
}

#[test]
fn picking_from_nothing_gives_nothing_and_uses_no_number() {
    assert!(!uses_a_number(|rng| {
        assert_eq!(rng.index(0), None);
        assert_eq!(rng.pick::<u8>(&[]), None);
        assert_eq!(rng.pick_weighted([]), None);
        assert_eq!(rng.pick_weighted([0.0, -1.0, f32::NAN]), None);
        rng.shuffle::<u8>(&mut []);
        rng.shuffle(&mut [1]);
    }));
}

#[test]
fn a_chance_uses_one_number_even_when_it_is_certain() {
    for probability in [0.0, 1.0, 0.5, -3.0, f32::NAN] {
        let (mut rolled, mut skipped) = (rng(), rng());
        let _ = rolled.chance(probability);
        let _ = skipped.unit();
        assert_eq!(rolled, skipped);
    }

    let mut rng = rng();
    assert!((0..1_000).all(|_| rng.chance(1.0) && !rng.chance(0.0)));
}

#[test]
fn picks_follow_their_weights() {
    let mut rng = rng();
    let mut counts = [0_u32; 4];
    for _ in 0..40_000 {
        let index = rng.pick_weighted([1.0, 0.0, 2.0, 5.0]).unwrap();
        counts[index] += 1;
    }

    assert_eq!(counts[1], 0);
    for (count, share) in [(counts[0], 0.125), (counts[2], 0.25), (counts[3], 0.625)] {
        assert!((f64::from(count) / 40_000.0 - share).abs() < 0.01);
    }
}

#[test]
fn every_order_of_a_shuffle_is_equally_likely() {
    let mut rng = rng();
    let mut counts = std::collections::BTreeMap::<[u8; 3], u32>::new();
    for _ in 0..30_000 {
        let mut items = [1, 2, 3];
        rng.shuffle(&mut items);
        *counts.entry(items).or_default() += 1;
    }

    assert_eq!(counts.len(), 6);
    assert!(counts.values().all(|count| count.abs_diff(5_000) < 300));
}

#[test]
fn filled_bytes_are_the_same_numbers() {
    use rand_core::Rng;

    let mut bytes = [0; 12];
    rng().fill_bytes(&mut bytes);
    let mut rng = rng();
    assert_eq!(bytes[..8], rng.next_u64().to_le_bytes());
    assert_eq!(bytes[8..], rng.next_u64().to_le_bytes()[..4]);
}

#[cfg(feature = "serde")]
#[test]
fn a_saved_stream_carries_on_where_it_was() {
    let mut rng = rng();
    let _ = rng.unit();
    let saved = serde_json::to_string(&rng).unwrap();
    let mut loaded: SeededRng = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded.unit(), rng.unit());
}
