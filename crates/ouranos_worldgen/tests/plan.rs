//! The rules of a planned world: where regions, towns and roads go, and what is at a tile.
#![allow(clippy::unwrap_used)]

use std::sync::LazyLock;

use glam::IVec2;
use ouranos_worldgen::{BiomeRules, Region, Road, Town, WorldRules};

type WorldPlan = ouranos_worldgen::WorldPlan<char>;

fn rules() -> WorldRules<char> {
    WorldRules {
        biomes: vec![
            BiomeRules {
                weight: 2.0,
                ..BiomeRules::new('f')
            },
            BiomeRules {
                towns: 0..=2,
                ..BiomeRules::new('d')
            },
        ],
        ..WorldRules::default()
    }
}

/// An ordinary world, a crowded one and a huge one, each for a few seeds.
fn plans() -> &'static [(WorldPlan, WorldRules<char>)] {
    static PLANS: LazyLock<Vec<(WorldPlan, WorldRules<char>)>> = LazyLock::new(make_plans);
    &PLANS
}

fn make_plans() -> Vec<(WorldPlan, WorldRules<char>)> {
    let crowded = WorldRules {
        size: 700,
        regions: 40,
        region_distance: 60,
        town_distance: 0,
        road_stray: 60,
        ..rules()
    };
    let huge = WorldRules {
        size: 1 << 24,
        regions: 30,
        region_distance: 1_000_000,
        town_distance: 200_000,
        road_bend_every: 100_000,
        road_stray: 30_000,
        ..rules()
    };
    [rules(), crowded, huge]
        .into_iter()
        .flat_map(|rules| {
            (0..3).map(move |seed| (WorldPlan::new(seed, &rules).unwrap(), rules.clone()))
        })
        .collect()
}

fn distance_squared(a: IVec2, b: IVec2) -> i64 {
    a.as_i64vec2().distance_squared(b.as_i64vec2())
}

/// Tiles all over the world, the last ones around everything the plan has.
fn some_tiles(plan: &WorldPlan) -> Vec<IVec2> {
    let last = plan.size() - 1;
    let spread = (0..30).flat_map(|y| (0..30).map(move |x| IVec2::new(x, y)));
    let centers = plan.regions().iter().map(|region| region.center);
    let towns = plan.towns().iter().map(|town| town.at);
    let bends = plan
        .roads()
        .iter()
        .flat_map(|road| road.path.iter().copied());
    spread
        .map(|tile| (tile.as_i64vec2() * i64::from(last) / 29).as_ivec2())
        .chain(centers.chain(towns).chain(bends).flat_map(|at| {
            let around = (-2..=2).flat_map(|y| (-2..=2).map(move |x| IVec2::new(x * 4, y * 4)));
            around.map(move |away| (at + away).clamp(IVec2::ZERO, IVec2::splat(last)))
        }))
        .collect()
}

#[test]
fn a_world_never_changes_for_a_seed() {
    let rules = WorldRules {
        size: 300,
        regions: 3,
        region_distance: 90,
        town_radii: vec![(4, 2.0), (9, 1.0)],
        ..rules()
    };
    let plan = WorldPlan::new(7, &rules).unwrap();
    let regions: Vec<_> = plan
        .regions()
        .iter()
        .map(|region| (region.center.into(), region.biome))
        .collect();
    assert_eq!(
        regions,
        [((102, 127), 'd'), ((227, 236), 'd'), ((56, 229), 'f')]
    );

    let towns: Vec<_> = plan
        .towns()
        .iter()
        .map(|town| (town.at.into(), town.radius, town.region))
        .collect();
    let expected = [
        ((94, 135), 9, 0),
        ((157, 33), 9, 0),
        ((219, 151), 4, 1),
        ((254, 136), 4, 1),
        ((133, 280), 9, 2),
        ((68, 257), 9, 2),
    ];
    assert_eq!(towns, expected);

    let path = |road: &Road| road.path.iter().map(|at| (*at).into()).collect::<Vec<_>>();
    let roads: Vec<_> = plan
        .roads()
        .iter()
        .map(|road| (road.from, road.to, road.main, path(road)))
        .collect();
    let expected = [
        (
            0,
            2,
            true,
            vec![(94, 135), (137, 150), (186, 138), (219, 151)],
        ),
        (
            0,
            4,
            true,
            vec![(94, 135), (105, 193), (114, 227), (133, 280)],
        ),
        (0, 1, false, vec![(94, 135), (124, 76), (157, 33)]),
        (2, 3, false, vec![(219, 151), (254, 136)]),
        (4, 5, false, vec![(133, 280), (68, 257)]),
    ];
    assert_eq!(roads, expected);
}

#[test]
fn another_seed_is_another_world() {
    let plan = |seed| WorldPlan::new(seed, &rules()).unwrap();
    assert_eq!(plan(1), plan(1));
    assert_ne!(plan(1).regions(), plan(2).regions());
}

#[test]
fn regions_keep_their_distance() {
    for (plan, rules) in plans() {
        for (i, region) in plan.regions().iter().enumerate() {
            for other in plan.regions().iter().skip(i + 1) {
                let apart = distance_squared(region.center, other.center);
                assert!(apart >= i64::from(rules.region_distance).pow(2));
            }
        }
    }
}

#[test]
fn a_town_lies_in_its_region_and_in_the_world_and_touches_no_other() {
    for (plan, rules) in plans() {
        assert!(!plan.towns().is_empty());
        for (i, town) in plan.towns().iter().enumerate() {
            assert_eq!(plan.region_at(town.at).unwrap().0, town.region);
            assert!((town.at - town.radius).cmpge(IVec2::ZERO).all());
            assert!(
                (town.at + town.radius)
                    .cmplt(IVec2::splat(plan.size()))
                    .all()
            );
            for other in plan.towns().iter().skip(i + 1) {
                let apart = i64::from(town.radius + other.radius + rules.town_distance);
                assert!(distance_squared(town.at, other.at) > apart.pow(2));
            }
        }
    }
}

#[test]
fn no_tile_is_in_two_towns_however_crowded_it_is() {
    let rules = WorldRules {
        size: 60,
        regions: 1,
        biomes: vec![BiomeRules {
            towns: 500..=500,
            ..BiomeRules::new('f')
        }],
        town_distance: 0,
        town_radii: vec![(1, 1.0), (2, 1.0)],
        ..rules()
    };
    let plan = WorldPlan::new(1, &rules).unwrap();
    assert!(plan.towns().len() > 100);
    for tile in (0..3600).map(|i| IVec2::new(i % 60, i / 60)) {
        let covers =
            |town: &&Town| distance_squared(town.at, tile) <= i64::from(town.radius).pow(2);
        assert!(plan.towns().iter().filter(covers).count() <= 1);
    }
}

#[test]
fn a_biome_has_as_many_towns_as_it_says() {
    let rules = WorldRules {
        size: 4000,
        regions: 60,
        region_distance: 300,
        biomes: vec![
            BiomeRules {
                towns: 0..=0,
                ..BiomeRules::new('n')
            },
            BiomeRules {
                towns: 2..=3,
                ..BiomeRules::new('t')
            },
            BiomeRules {
                weight: 0.0,
                ..BiomeRules::new('!')
            },
        ],
        ..rules()
    };
    let plan = WorldPlan::new(3, &rules).unwrap();
    assert_eq!(plan.regions().len(), 60);

    let mut seen = Vec::new();
    for (i, region) in plan.regions().iter().enumerate() {
        let towns = plan.towns().iter().filter(|town| town.region == i).count();
        seen.push((region.biome, towns));
    }
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen, [('n', 0), ('t', 2), ('t', 3)]);
}

#[test]
fn every_town_can_be_reached_from_every_other_without_a_road_too_many() {
    for (plan, _) in plans() {
        // Everything starts on its own, and each road has to join two parts that weren't yet.
        let mut part: Vec<usize> = (0..plan.towns().len()).collect();
        for road in plan.roads() {
            let (from, to) = (part[road.from], part[road.to]);
            assert_ne!(from, to, "a road goes in a circle");
            part.iter_mut()
                .filter(|p| **p == from)
                .for_each(|p| *p = to);
        }
        assert!(part.iter().all(|p| *p == part[0]));
    }
}

#[test]
fn main_roads_come_first_and_join_the_largest_towns_of_two_regions() {
    for (plan, _) in plans() {
        let towns = plan.towns();
        let largest = |region| {
            towns
                .iter()
                .filter(|t| t.region == region)
                .map(|t| t.radius)
                .max()
        };
        assert!(plan.roads().is_sorted_by_key(|road| !road.main));
        for road in plan.roads() {
            let (from, to) = (towns[road.from], towns[road.to]);
            assert_eq!(road.main, from.region != to.region);
            if road.main {
                assert_eq!(Some(from.radius), largest(from.region));
                assert_eq!(Some(to.radius), largest(to.region));
            }
        }
    }
}

#[test]
fn towns_are_joined_by_the_shortest_roads() {
    // Each town goes to the one nearest to it, or there is a shorter way to join them.
    for (plan, _) in plans() {
        for (i, town) in plan.towns().iter().enumerate() {
            let neighbours = plan.towns().iter().enumerate();
            let nearest = neighbours
                .filter(|(j, other)| *j != i && other.region == town.region)
                .min_by_key(|(_, other)| distance_squared(other.at, town.at));
            if let Some((nearest, _)) = nearest {
                let joins =
                    |road: &Road| [(i, nearest), (nearest, i)].contains(&(road.from, road.to));
                assert!(plan.roads().iter().any(joins));
            }
        }
    }
}

#[test]
fn a_road_bends_as_often_and_as_far_as_it_may_and_stays_in_the_world() {
    for (plan, rules) in plans() {
        for road in plan.roads() {
            let (from, to) = (plan.towns()[road.from].at, plan.towns()[road.to].at);
            assert_eq!(
                (road.path.first(), road.path.last()),
                (Some(&from), Some(&to))
            );
            assert!(road.path.iter().all(|at| plan.region_at(*at).is_some()));

            let length = distance_squared(from, to).isqrt();
            let stretches = road.path.len() as i64 - 1;
            assert_eq!(
                stretches,
                (length / i64::from(rules.road_bend_every)).max(1)
            );
            for (i, bend) in road.path.iter().enumerate() {
                let straight = (to - from).as_i64vec2() * i as i64 / stretches;
                let strayed = (*bend - from - straight.as_ivec2()).abs();
                assert!(strayed.max_element() <= rules.road_stray);
            }
        }
    }
}

#[test]
fn a_tile_belongs_to_the_nearest_centre() {
    for (plan, _) in plans() {
        for tile in some_tiles(plan) {
            let away = |region: &Region<char>| distance_squared(region.center, tile);
            let nearest = plan.regions().iter().map(away).min().unwrap();
            let (index, region) = plan.region_at(tile).unwrap();
            assert_eq!(away(region), nearest);
            assert_eq!(&plan.regions()[index], region);
            assert_eq!(plan.biome_at(tile), Some(&region.biome));
        }
    }
}

#[test]
fn a_town_is_a_disc_around_its_middle() {
    for (plan, _) in plans() {
        for tile in some_tiles(plan) {
            let covers =
                |town: &Town| distance_squared(town.at, tile) <= i64::from(town.radius).pow(2);
            let town = plan
                .towns()
                .iter()
                .enumerate()
                .find(|(_, town)| covers(town));
            assert_eq!(plan.town_at(tile), town);
        }
    }
}

#[test]
fn a_road_is_found_from_as_far_as_is_asked_and_a_main_road_first() {
    /// In `f64`, which is close enough to check with.
    fn distance(road: &Road, tile: IVec2) -> f64 {
        let ends = road.path.iter().zip(road.path.iter().skip(1));
        let away = ends.map(|(from, to)| {
            let (from, along) = (from.as_i64vec2(), (*to - *from).as_i64vec2());
            let (x, y) = (along.x as f64, along.y as f64);
            let tile = tile.as_i64vec2() - from;
            let (px, py) = (tile.x as f64, tile.y as f64);
            let t = ((px * x + py * y) / (x * x + y * y).max(1.0)).clamp(0.0, 1.0);
            (px - t * x).hypot(py - t * y)
        });
        away.fold(f64::INFINITY, f64::min)
    }

    let mut found = [0; 3];
    for (plan, _) in plans() {
        for tile in some_tiles(plan).into_iter().step_by(7) {
            for (i, within) in [0, 1, 40].into_iter().enumerate() {
                let near =
                    |road: &Road, more: f64| distance(road, tile) <= f64::from(within) + 0.5 + more;
                match plan.road_at(tile, within) {
                    Some((index, road)) => {
                        found[i] += 1;
                        assert_eq!(&plan.roads()[index], road);
                        assert!(near(road, 1e-3));
                        assert!(!plan.roads()[..index].iter().any(|other| near(other, -1e-3)));
                    }
                    None => assert!(!plan.roads().iter().any(|road| near(road, -1e-3))),
                }
            }
        }
    }
    assert!(found[0] > 100 && found[0] < found[1] && found[1] < found[2]);
}

#[test]
fn a_road_one_tile_wide_has_no_gaps() {
    let plan = WorldPlan::new(5, &rules()).unwrap();
    let road = &plan.roads()[0];
    let (mut at, to) = (road.path[0], *road.path.last().unwrap());
    let mut walked = vec![at];
    while at != to {
        let steps = (-1..=1).flat_map(|y| (-1..=1).map(move |x| IVec2::new(x, y)));
        at = steps
            .map(|step| at + step)
            .filter(|next| !walked.contains(next) && plan.road_at(*next, 0).is_some())
            .min_by_key(|next| distance_squared(*next, to))
            .expect("the road goes on");
        walked.push(at);
    }
}

#[test]
fn nothing_is_outside_the_world() {
    for (plan, _) in plans() {
        let size = plan.size();
        for outside in [
            IVec2::new(-1, 5),
            IVec2::new(5, -1),
            IVec2::new(size, 5),
            IVec2::new(5, size),
            IVec2::MIN,
            IVec2::MAX,
        ] {
            assert_eq!(plan.region_at(outside), None);
            assert_eq!(plan.biome_at(outside), None);
            assert_eq!(plan.town_at(outside), None);
            assert_eq!(plan.road_at(outside, u32::MAX), None);
        }
        assert!(plan.biome_at(IVec2::ZERO).is_some());
        assert!(plan.biome_at(IVec2::splat(size - 1)).is_some());
        assert!(plan.road_at(IVec2::ZERO, u32::MAX).is_some());
    }
}

#[test]
fn what_doesnt_fit_is_left_out() {
    let plan = |rules| WorldPlan::new(9, &rules).unwrap();

    let crowded = plan(WorldRules {
        regions: 1 << 24,
        ..rules()
    });
    assert!((8..60).contains(&crowded.regions().len()));

    let mut busy = rules();
    busy.biomes = vec![BiomeRules {
        towns: i32::MAX..=i32::MAX,
        ..BiomeRules::new('f')
    }];
    let towns = plan(busy).towns().len();
    assert!((40..400).contains(&towns));

    let too_large = plan(WorldRules {
        town_radii: vec![(500, 1.0)],
        ..rules()
    });
    assert_eq!(
        (too_large.towns(), too_large.roads()),
        ([].as_slice(), [].as_slice())
    );

    let speck = plan(WorldRules {
        size: 1,
        town_radii: vec![(0, 1.0)],
        ..rules()
    });
    assert_eq!(speck.regions().len(), 1);
    assert_eq!(
        speck.towns(),
        [Town {
            at: IVec2::ZERO,
            radius: 0,
            region: 0
        }]
    );
}

#[test]
fn rules_that_make_no_sense_are_an_error_that_names_them() {
    let message = |rules: WorldRules<char>| WorldPlan::new(1, &rules).unwrap_err().to_string();
    let towns = |least, most| BiomeRules {
        towns: least..=most,
        ..BiomeRules::new('f')
    };
    let biome = |biome| WorldRules {
        biomes: vec![biome],
        ..rules()
    };

    for (rules, starts) in [
        (WorldRules { size: 0, ..rules() }, "size is 0"),
        (
            WorldRules {
                size: i32::MAX,
                ..rules()
            },
            "size is 2147483647",
        ),
        (
            WorldRules {
                regions: 0,
                ..rules()
            },
            "regions is 0",
        ),
        (
            WorldRules {
                region_distance: -1,
                ..rules()
            },
            "region_distance is -1",
        ),
        (
            WorldRules {
                town_distance: -1,
                ..rules()
            },
            "town_distance is -1",
        ),
        (
            WorldRules {
                road_bend_every: 0,
                ..rules()
            },
            "road_bend_every is 0",
        ),
        (
            WorldRules {
                road_stray: -1,
                ..rules()
            },
            "road_stray is -1",
        ),
        (
            WorldRules {
                town_radii: vec![(5, 1.0), (-2, 1.0)],
                ..rules()
            },
            "town_radii is -2",
        ),
        (
            WorldRules {
                town_radii: vec![(5, f32::NAN)],
                ..rules()
            },
            "town_radii can't be picked from by the weights [NaN]",
        ),
        (
            WorldRules {
                town_radii: vec![],
                ..rules()
            },
            "town_radii can't be picked",
        ),
        (
            WorldRules {
                biomes: vec![],
                ..rules()
            },
            "biomes can't be picked",
        ),
        (
            biome(BiomeRules {
                weight: 0.0,
                ..BiomeRules::new('f')
            }),
            "biomes can't be picked",
        ),
        (
            biome(BiomeRules {
                weight: -1.0,
                ..BiomeRules::new('f')
            }),
            "biomes can't be picked from by the weights [-1.0]",
        ),
        (biome(towns(3, 2)), "biomes has one with 3..=2 towns"),
        (biome(towns(-1, 2)), "biomes has one with -1..=2 towns"),
    ] {
        let message = message(rules);
        assert!(message.starts_with(starts), "{message}");
    }
}
