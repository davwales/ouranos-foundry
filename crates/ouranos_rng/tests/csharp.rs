//! Numbers recorded by running Foundry's C# `SeededRng` and `WeightedRandom` at `v4.6.3.29`.
//! They are the contract with every seed already saved: fix the code, never the numbers.

use ouranos_rng::{Draw, SeededRng};

struct Recorded {
    seed: u64,
    salt: u64,
    unit: [f64; 3],
    unit_f32: [f32; 3],
    between: [f32; 3],
    one_of_ten: [usize; 8],
    dice: [i32; 8],
    any_int: [i32; 3],
    coin: [bool; 8],
    shuffled: [u8; 10],
    derived: [i32; 4],
    coords: [[i32; 4]; 3],
    weighted: [usize; 16],
}

const RECORDED: [Recorded; 3] = [
    Recorded {
        seed: 0,
        salt: 0,
        unit: [0.5663427087955009, 0.9462913236525211, 0.8964980074636977],
        unit_f32: [0.5663427, 0.9462913, 0.896498],
        between: [3.0218415, 6.7263403, 6.2408557],
        one_of_ten: [5, 9, 8, 8, 1, 4, 8, 0],
        dice: [1, 5, 4, 4, -4, -1, 3, -5],
        any_int: [284939764, 1916806639, 1702945974],
        coin: [true, true, true, true, false, false, true, false],
        shuffled: [1, 4, 6, 3, 2, 0, 9, 7, 8, 5],
        derived: [214, 909, 842, 896],
        coords: [
            [225, 439, 314, 870],
            [365, 77, 521, 544],
            [414, 659, 677, 422],
        ],
        weighted: [7, 7, 7, 7, 2, 5, 7, 0, 2, 0, 2, 0, 7, 7, 2, 7],
    },
    Recorded {
        seed: 42,
        salt: 7,
        unit: [0.7414578850496182, 0.828470096722775, 0.8942003795057542],
        unit_f32: [0.7414579, 0.8284701, 0.8942004],
        between: [4.729214, 5.5775833, 6.218454],
        one_of_ten: [7, 8, 8, 7, 4, 9, 1, 4],
        dice: [3, 4, 4, 3, -1, 5, -4, -1],
        any_int: [1037053719, 1410768323, 1693077738],
        coin: [true, true, true, true, false, true, false, false],
        shuffled: [6, 3, 1, 0, 4, 2, 5, 8, 9, 7],
        derived: [439, 159, 334, 894],
        coords: [
            [79, 104, 710, 960],
            [355, 215, 224, 918],
            [220, 208, 887, 373],
        ],
        weighted: [7, 7, 7, 7, 7, 7, 2, 5, 2, 7, 7, 2, 7, 7, 7, 5],
    },
    Recorded {
        seed: u64::MAX,
        salt: 123456789,
        unit: [0.37681513501796327, 0.2311302715726734, 0.8129925184622881],
        unit_f32: [0.37681514, 0.23113027, 0.8129925],
        between: [1.1739476, -0.24647985, 5.426677],
        one_of_ten: [3, 2, 8, 5, 2, 9, 2, 7],
        dice: [-1, -3, 3, 1, -3, 5, -2, 3],
        any_int: [-529074967, -1154786691, 1344292630],
        coin: [false, false, true, true, false, true, false, true],
        shuffled: [7, 0, 8, 5, 4, 1, 9, 6, 2, 3],
        derived: [210, 47, 880, 812],
        coords: [
            [990, 666, 645, 583],
            [509, 522, 427, 557],
            [374, 377, 837, 465],
        ],
        weighted: [2, 2, 7, 7, 2, 7, 2, 7, 2, 2, 0, 2, 2, 7, 2, 2],
    },
];

#[test]
fn every_draw_gives_the_number_the_csharp_version_gave() {
    for recorded in &RECORDED {
        let Recorded { seed, salt, .. } = *recorded;
        let start = || SeededRng::new(seed, salt);

        let mut rng = start();
        assert_eq!(recorded.unit.map(|_| rng.unit()), recorded.unit);
        let mut rng = start();
        assert_eq!(recorded.unit_f32.map(|_| rng.unit_f32()), recorded.unit_f32);
        let mut rng = start();
        assert_eq!(
            recorded.between.map(|_| rng.between(-2.5, 7.25)),
            recorded.between
        );
        let mut rng = start();
        assert_eq!(
            recorded.one_of_ten.map(|_| rng.index(10)),
            recorded.one_of_ten.map(Some)
        );
        let mut rng = start();
        assert_eq!(recorded.dice.map(|_| rng.int(-5..=5)), recorded.dice);
        let mut rng = start();
        assert_eq!(
            recorded.any_int.map(|_| rng.int(i32::MIN..=i32::MAX)),
            recorded.any_int
        );
        let mut rng = start();
        assert_eq!(recorded.coin.map(|_| rng.coin()), recorded.coin);

        let mut items: [u8; 10] = core::array::from_fn(|index| index as u8);
        start().shuffle(&mut items);
        assert_eq!(items, recorded.shuffled);
    }
}

#[test]
fn derived_streams_are_the_ones_the_csharp_version_derived() {
    for recorded in &RECORDED {
        let mut rng = SeededRng::new(recorded.seed, recorded.salt);
        let mut first = rng.derive();
        let mut second = rng.derive();
        let drawn = [
            first.int(0..=999),
            first.int(0..=999),
            second.int(0..=999),
            rng.int(0..=999),
        ];
        assert_eq!(drawn, recorded.derived);
    }
}

#[test]
fn coordinates_start_the_streams_the_csharp_version_started() {
    for recorded in &RECORDED {
        let coords = [(0, 0), (-3, 12), (i32::MAX, i32::MIN)];
        for ((x, y), expected) in coords.into_iter().zip(recorded.coords) {
            let mut rng = SeededRng::for_coords(recorded.seed, x, y, recorded.salt);
            assert_eq!(expected.map(|_| rng.int(0..=999)), expected);
        }
    }
}

#[test]
fn weighted_picks_are_the_ones_the_csharp_version_made() {
    let weights = [1.0, 0.0, 3.0, -1.0, f32::NAN, 0.5, f32::INFINITY, 6.0];
    for recorded in &RECORDED {
        let mut rng = SeededRng::new(recorded.seed, recorded.salt);
        assert_eq!(
            recorded.weighted.map(|_| rng.pick_weighted(weights)),
            recorded.weighted.map(Some)
        );
    }
}
