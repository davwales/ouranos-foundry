//! Finding paths: the cheapest, around what is closed, and giving up.
#![allow(clippy::unwrap_used)]

use std::cell::Cell;

use glam::{IVec2, ivec2};
use ouranos_grid::Pathfinder;
use ouranos_rng::{Draw, SeededRng};

/// `#` is a wall and a digit a cost. Everything outside is a wall too.
fn cost(map: &[&str], cell: IVec2) -> Option<u32> {
    let row = map.get(usize::try_from(cell.y).ok()?)?;
    let ground = *row.as_bytes().get(usize::try_from(cell.x).ok()?)? as char;
    match ground {
        '#' => None,
        '.' => Some(1),
        digit => digit.to_digit(10),
    }
}

fn find(finder: Pathfinder, map: &[&str], from: (i32, i32), to: (i32, i32)) -> Option<Vec<IVec2>> {
    let path = finder.find(from.into(), to.into(), |cell| cost(map, cell))?;
    let mut before = IVec2::from(from);
    for cell in &path {
        let step = (*cell - before).abs();
        assert_eq!(step.max_element(), 1, "{path:?} has a gap before {cell}");
        assert!(cost(map, *cell).is_some(), "{path:?} goes through a wall");
        before = *cell;
    }
    assert_eq!(before, to.into());
    Some(path)
}

#[test]
fn the_shortest_path_has_every_cell_but_the_first() {
    let map = [
        ".....", //
        ".###.", ".....",
    ];
    let path = find(Pathfinder::four_ways(), &map, (0, 1), (2, 2)).unwrap();
    assert_eq!(path, [ivec2(0, 2), ivec2(1, 2), ivec2(2, 2)]);
    let path = find(Pathfinder::four_ways(), &map, (0, 1), (4, 1)).unwrap();
    assert_eq!(path.len(), 6);
}

#[test]
fn a_path_to_where_one_is_has_no_cells() {
    let path = Pathfinder::four_ways().find(IVec2::ONE, IVec2::ONE, |_| None);
    assert_eq!(path, Some(vec![]));
}

#[test]
fn diagonals_are_shorter_but_never_past_the_corner_of_a_wall() {
    let open = ["...", "...", "..."];
    let path = find(Pathfinder::eight_ways(), &open, (0, 0), (2, 2)).unwrap();
    assert_eq!(path, [ivec2(1, 1), ivec2(2, 2)]);
    assert_eq!(
        find(Pathfinder::four_ways(), &open, (0, 0), (2, 2))
            .unwrap()
            .len(),
        4
    );

    let corner = ["...", ".#.", "..."];
    let path = find(Pathfinder::eight_ways(), &corner, (0, 0), (2, 2)).unwrap();
    assert_eq!(path.len(), 4);
    let gap = [".#", "#."];
    assert_eq!(find(Pathfinder::eight_ways(), &gap, (0, 0), (1, 1)), None);
}

#[test]
fn a_detour_is_taken_when_it_costs_less() {
    let mud = |cost: char| {
        let row = format!(".{cost}.");
        let map = [row.as_str(), "...", "###"];
        find(Pathfinder::four_ways(), &map, (0, 0), (2, 0))
            .unwrap()
            .len()
    };
    // Through the mud it is two steps, and around it four.
    assert_eq!(mud('2'), 2);
    assert_eq!(mud('4'), 4);
}

#[test]
fn there_is_no_path_into_a_wall_or_behind_one() {
    let map = [
        "..#.", //
        "..#.",
    ];
    assert_eq!(find(Pathfinder::four_ways(), &map, (0, 0), (2, 0)), None);
    assert_eq!(find(Pathfinder::four_ways(), &map, (0, 0), (3, 1)), None);
    assert_eq!(find(Pathfinder::four_ways(), &map, (0, 0), (9, 9)), None);
}

#[test]
fn nothing_is_looked_at_when_the_end_is_a_wall() {
    let asked = Cell::new(0);
    let path = Pathfinder::four_ways().find(IVec2::ZERO, ivec2(9, 9), |cell| {
        asked.set(asked.get() + 1);
        (cell != ivec2(9, 9)).then_some(1)
    });
    assert_eq!((path, asked.get()), (None, 1));
}

#[test]
fn it_gives_up_after_looking_at_so_many_cells() {
    // A world without an end, and somebody walled in on the other side of it.
    let is_walled_in = |cell: IVec2| (cell - ivec2(50, 0)).abs().element_sum() == 1;
    let asked = Cell::new(0);
    let cost = |cell| {
        asked.set(asked.get() + 1);
        (!is_walled_in(cell)).then_some(1)
    };
    let finder = Pathfinder::four_ways().most_cells(500);
    assert_eq!(finder.find(IVec2::ZERO, ivec2(50, 0), cost), None);
    assert!(asked.get() <= 4 * 500 + 1, "{}", asked.get());

    let straight = |finder: Pathfinder| finder.find(IVec2::ZERO, ivec2(50, 0), |_| Some(1));
    assert_eq!(straight(finder.most_cells(50)).unwrap().len(), 50);
    assert_eq!(straight(finder.most_cells(49)), None);
}

#[test]
fn a_cell_is_in_reach_when_its_price_can_just_be_paid() {
    let map = ["..3.", ".#.."];
    let reach = |finder: Pathfinder, points| {
        let reached = finder.reachable(IVec2::ZERO, points, |cell| cost(&map, cell));
        let cells = reached.into_iter();
        cells
            .map(|(cell, points)| (cell.x, cell.y, points))
            .collect::<Vec<_>>()
    };
    let four = Pathfinder::four_ways();
    assert_eq!(reach(four, 3.9), [(0, 1, 1.0), (1, 0, 1.0)]);
    assert_eq!(reach(four, 4.0), [(0, 1, 1.0), (1, 0, 1.0), (2, 0, 4.0)]);
    let all = reach(four, f32::INFINITY);
    assert_eq!(all.len(), 6);
    assert!(all.contains(&(3, 1, 6.0)));
    for nothing in [0.0, 0.9, -1.0, f32::NAN] {
        assert_eq!(reach(four, nothing), []);
    }

    let open = |points| Pathfinder::eight_ways().reachable(IVec2::ZERO, points, |_| Some(1));
    assert_eq!(open(1.3).len(), 4);
    assert_eq!(open(1.4).len(), 8);
}

#[test]
fn a_world_without_an_end_is_reached_as_far_as_the_most_cells() {
    let finder = Pathfinder::four_ways().most_cells(13);
    let reached = finder.reachable(IVec2::ZERO, f32::INFINITY, |_| Some(1));
    // Itself, 4 that are one step away, and 8 that are two.
    assert_eq!(reached.len(), 12);
    assert!(reached.iter().all(|(_, points)| *points <= 2.0));
}

#[test]
fn the_ends_of_the_world_do_no_harm() {
    let corner = IVec2::MAX;
    let finder = Pathfinder::eight_ways();
    let reached = finder.reachable(corner, f32::INFINITY, |cell| {
        (cell.min_element() > i32::MAX - 3).then_some(u32::MAX)
    });
    assert_eq!(reached.len(), 8);
    let path = finder.find(corner, corner - 3, |_| Some(u32::MAX)).unwrap();
    assert_eq!(path.len(), 3);
    assert_eq!(finder.find(IVec2::MIN, IVec2::MAX, |_| Some(1)), None);
}

#[test]
fn no_cheaper_path_exists_and_no_cell_is_looked_at_twice() {
    const SIDE: i32 = 7;
    let mut rng = SeededRng::new(7, 7);
    for finder in [Pathfinder::four_ways(), Pathfinder::eight_ways()] {
        let is_eight = finder == Pathfinder::eight_ways();
        for round in 0..200 {
            let ground: Vec<_> = (0..SIDE * SIDE)
                .map(|_| (!rng.chance(0.3)).then(|| rng.int(0..=5) as u32))
                .collect();
            let cost = |cell: IVec2| {
                let inside = cell.min_element() >= 0 && cell.max_element() < SIDE;
                inside
                    .then(|| ground[(cell.y * SIDE + cell.x) as usize])
                    .flatten()
            };
            let length = |from: IVec2, to: IVec2| {
                let step = (to - from).abs();
                let is_corner_free = [ivec2(from.x, to.y), ivec2(to.x, from.y)]
                    .into_iter()
                    .all(|beside| cost(beside).is_some());
                match step.element_sum() {
                    1 => Some(10),
                    2 if step.x == 1 && is_eight && is_corner_free => Some(14),
                    _ => None,
                }
            };

            // Slowly, by trying every step until nothing gets cheaper.
            let cells: Vec<_> = (0..SIDE * SIDE)
                .map(|i| ivec2(i % SIDE, i / SIDE))
                .collect();
            let mut least = vec![u32::MAX; cells.len()];
            least[0] = 0;
            loop {
                let before = least.clone();
                for (i, from) in cells.iter().enumerate() {
                    for (j, to) in cells.iter().enumerate() {
                        if let (Some(length), Some(cost)) = (length(*from, *to), cost(*to)) {
                            least[j] = least[j].min(least[i].saturating_add(length * cost.max(1)));
                        }
                    }
                }
                if least == before {
                    break;
                }
            }

            // What is in reach is the same cells for the same points, the nearest first.
            let points = rng.int(0..=150) as f32 / 10.0;
            let prices = least.iter().map(|least| *least as f32 / 10.0);
            let mut near: Vec<_> = cells.iter().copied().zip(prices).skip(1).collect();
            near.retain(|(_, price)| *price <= points);
            near.sort_by(|(a, price), (b, other)| {
                let nearest = price.total_cmp(other);
                nearest.then((a.x, a.y).cmp(&(b.x, b.y)))
            });
            let reached = finder.reachable(IVec2::ZERO, points, cost);
            assert_eq!(reached, near, "round {round}, with {points}");

            let within_reach = least.iter().filter(|least| **least < u32::MAX).count();
            for (i, to) in cells.iter().enumerate().skip(1) {
                let asked = Cell::new(0);
                let path = finder.find(IVec2::ZERO, *to, |cell| {
                    asked.set(asked.get() + 1);
                    cost(cell)
                });
                let found = path.map(|path| {
                    let mut before = IVec2::ZERO;
                    path.into_iter().fold(0, |sum, cell| {
                        let length = length(before, cell).unwrap();
                        before = cell;
                        sum + length * cost(cell).unwrap().max(1)
                    })
                });
                assert_eq!(
                    found.unwrap_or(u32::MAX),
                    least[i],
                    "round {round}, to {to}"
                );
                // Without a path it looks everywhere, and asks for the neighbours of each cell once.
                if !is_eight && found.is_none() && cost(*to).is_some() {
                    assert_eq!(asked.get(), 1 + 4 * within_reach, "round {round}, to {to}");
                }
            }
        }
    }
}
