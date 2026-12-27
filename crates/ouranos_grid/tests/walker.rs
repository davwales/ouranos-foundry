//! The rules of walking: one in a cell, what blocks a walk and what comes after, and the order of
//! reports.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use glam::{IVec2, Vec2, ivec2, vec2};
use ouranos_grid::WalkReport::{self, Blocked, Finished, Reached, SetOff};
use ouranos_grid::{Walker, advance};
use ouranos_rng::{Draw, SeededRng};

/// A row of cells without walls, and walkers in it that take a second for each cell.
fn at(x: i32) -> Walker {
    Walker::new(ivec2(x, 0), 1.0)
}

fn to(cells: &[i32]) -> Vec<IVec2> {
    cells.iter().map(|x| ivec2(*x, 0)).collect()
}

fn set_off(from: i32, to: i32) -> WalkReport {
    SetOff {
        from: ivec2(from, 0),
        to: ivec2(to, 0),
    }
}

fn anywhere(_: IVec2) -> bool {
    true
}

/// Lets time pass for one walker who is alone.
fn alone(walker: &mut Walker, dt: f64) -> Vec<WalkReport> {
    let reports = advance([walker], dt, anywhere).into_iter();
    reports.map(|(_, report)| report).collect()
}

#[test]
fn a_walk_goes_cell_by_cell_and_ends_once() {
    let mut walker = at(0);
    walker.walk(to(&[1, 2]));
    assert!(walker.is_walking());

    assert_eq!(alone(&mut walker, 0.5), [set_off(0, 1)]);
    assert_eq!(alone(&mut walker, 0.25), []);
    assert_eq!(
        alone(&mut walker, 0.5),
        [Reached(ivec2(1, 0)), set_off(1, 2)]
    );
    assert_eq!(walker.position(), vec2(1.25, 0.0));
    let end = ivec2(2, 0);
    assert_eq!(alone(&mut walker, 5.0), [Reached(end), Finished(end)]);
    assert!(!walker.is_walking());
    assert_eq!(alone(&mut walker, 5.0), []);
}

#[test]
fn two_who_want_the_same_free_cell_never_both_get_it() {
    let (mut one, mut two) = (at(0), at(2));
    one.walk(to(&[1]));
    two.walk(to(&[1]));

    let reports = advance([&mut one, &mut two], 0.5, anywhere);
    assert_eq!(reports, [(0, set_off(0, 1)), (1, Blocked(ivec2(1, 0)))]);
    assert_eq!((one.cell().x, two.cell().x), (1, 2));

    // The other isn't stuck, and neither is the first.
    two.walk(to(&[3]));
    let _ = advance([&mut one, &mut two], 1.0, anywhere);
    assert_eq!((one.position().x, two.position().x), (1.0, 3.0));
    one.walk(to(&[0]));
    let _ = advance([&mut one, &mut two], 1.0, anywhere);
    assert_eq!(one.position().x, 0.0);
}

#[test]
fn a_blocked_walk_is_over_and_can_be_asked_for_again() {
    let (mut walker, mut other) = (at(0), at(2));
    walker.walk(to(&[1, 2, 3]));
    let reports = advance([&mut walker, &mut other], 2.0, anywhere);
    let expected = [set_off(0, 1), Reached(ivec2(1, 0)), Blocked(ivec2(2, 0))];
    assert_eq!(reports, expected.map(|report| (0, report)));
    assert!(!walker.is_walking());
    assert_eq!(advance([&mut walker, &mut other], 1.0, anywhere), []);

    // Asked again too early, it says so again.
    walker.walk(to(&[2, 3]));
    let reports = advance([&mut walker, &mut other], 1.0, anywhere);
    assert_eq!(reports, [(0, Blocked(ivec2(2, 0)))]);

    other.place(ivec2(9, 0));
    walker.walk(to(&[2, 3]));
    let reports = advance([&mut walker, &mut other], 2.0, anywhere);
    assert_eq!(reports.last(), Some(&(0, Finished(ivec2(3, 0)))));
}

#[test]
fn a_wall_blocks_like_somebody_does() {
    let mut walker = at(0);
    walker.walk(to(&[1, 2]));
    let reports = advance([&mut walker], 5.0, |cell| cell.x != 2);
    assert_eq!(reports.last(), Some(&(0, Blocked(ivec2(2, 0)))));
    assert_eq!(walker.position(), vec2(1.0, 0.0));

    walker.walk(to(&[2]));
    assert_eq!(
        advance([&mut walker], 1.0, |_| false),
        [(0, Blocked(ivec2(2, 0)))]
    );
    walker.walk(to(&[2]));
    assert_eq!(alone(&mut walker, 1.0).last(), Some(&Finished(ivec2(2, 0))));
}

#[test]
fn a_row_sets_off_together_whoever_is_first() {
    for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0]] {
        let mut row = order.map(at);
        for walker in &mut row {
            walker.walk([walker.cell() + IVec2::X, walker.cell() + 2 * IVec2::X]);
        }
        let reports = advance(&mut row, 0.5, anywhere);
        assert_eq!(reports.len(), 3, "{order:?}");
        assert!(row.iter().all(|walker| walker.position().x.fract() == 0.5));

        let reports = advance(&mut row, 1.5, anywhere);
        assert!(
            reports
                .iter()
                .all(|(_, report)| !matches!(report, Blocked(_)))
        );
        let there = row.each_ref().map(|walker| walker.position().x as i32);
        assert_eq!(there, order.map(|x| x + 2));
    }
}

#[test]
fn who_waits_for_a_cell_is_told_of_after_who_leaves_it() {
    let (mut behind, mut ahead) = (at(0), at(1));
    behind.walk(to(&[1]));
    ahead.walk(to(&[2]));
    let reports = advance([&mut behind, &mut ahead], 0.5, anywhere);
    assert_eq!(reports, [(1, set_off(1, 2)), (0, set_off(0, 1))]);
}

#[test]
fn two_cannot_change_places_and_a_ring_cannot_move_round() {
    let (mut one, mut two) = (at(0), at(1));
    one.walk(to(&[1]));
    two.walk(to(&[0]));
    let reports = advance([&mut one, &mut two], 1.0, anywhere);
    assert_eq!(
        reports,
        [(0, Blocked(ivec2(1, 0))), (1, Blocked(ivec2(0, 0)))]
    );

    let corners = [ivec2(0, 0), ivec2(1, 0), ivec2(1, 1), ivec2(0, 1)];
    let mut ring = corners.map(|corner| Walker::new(corner, 1.0));
    for (walker, next) in ring.iter_mut().zip(corners.iter().cycle().skip(1)) {
        walker.walk([*next]);
    }
    let reports = advance(&mut ring, 1.0, anywhere);
    assert_eq!(reports.len(), 4);
    assert!(
        reports
            .iter()
            .all(|(_, report)| matches!(report, Blocked(_)))
    );
}

#[test]
fn the_cell_that_is_left_is_free_at_once_and_the_next_is_not() {
    let (mut walker, mut left, mut right) = (at(0), at(-1), at(2));
    walker.walk(to(&[1]));
    let _ = advance([&mut walker], 0.25, anywhere);
    assert_eq!(walker.cell(), ivec2(1, 0));

    left.walk(to(&[0]));
    right.walk(to(&[1]));
    let reports = advance([&mut walker, &mut left, &mut right], 0.25, anywhere);
    assert_eq!(reports, [(1, set_off(-1, 0)), (2, Blocked(ivec2(1, 0)))]);
}

#[test]
fn several_placed_in_one_cell_can_all_leave_and_nobody_joins_them() {
    let (mut one, mut two, mut other) = (at(0), at(5), at(1));
    two.place(ivec2(0, 0));
    one.walk(to(&[-1]));
    other.walk(to(&[0]));
    let reports = advance([&mut one, &mut two, &mut other], 1.0, anywhere);
    assert_eq!(reports.last(), Some(&(2, Blocked(ivec2(0, 0)))));

    two.walk([ivec2(0, 1)]);
    other.walk(to(&[0]));
    let _ = advance([&mut one, &mut two, &mut other], 1.0, anywhere);
    assert_eq!(two.position(), vec2(0.0, 1.0));
    assert_eq!(other.position(), Vec2::ZERO);
}

#[test]
fn placing_ends_the_walk_without_a_slide() {
    let mut walker = at(0);
    walker.walk(to(&[1, 2]));
    let _ = alone(&mut walker, 0.5);
    walker.place(ivec2(7, 7));
    assert!(!walker.is_walking());
    assert_eq!(walker.speed(), 1.0);
    assert_eq!(walker.position_between(0.0), vec2(7.0, 7.0));
    assert_eq!(alone(&mut walker, 1.0), []);
}

#[test]
fn a_new_path_begins_after_the_step_that_is_under_way() {
    let mut walker = at(0);
    walker.walk(to(&[1, 2, 3]));
    let _ = alone(&mut walker, 0.5);
    walker.walk([ivec2(1, 1)]);
    assert_eq!(walker.position(), vec2(0.5, 0.0));
    let _ = alone(&mut walker, 1.0);
    assert_eq!(walker.position(), vec2(1.0, 0.5));
}

#[test]
fn stopping_ends_the_step_that_is_under_way() {
    let mut walker = at(0);
    walker.walk(to(&[1, 2]));
    let _ = alone(&mut walker, 0.5);
    walker.stop();
    assert!(walker.is_walking());
    let end = ivec2(1, 0);
    assert_eq!(alone(&mut walker, 5.0), [Reached(end), Finished(end)]);

    // A walk that hasn't begun has no end either.
    walker.walk(to(&[2]));
    walker.stop();
    assert_eq!(alone(&mut walker, 5.0), []);
}

#[test]
fn a_cell_it_is_in_already_is_no_step() {
    let mut walker = at(0);
    walker.walk(to(&[0]));
    assert!(!walker.is_walking());
    walker.walk(to(&[0, 0, 1, 1, 0]));
    let path: Vec<_> = walker.path().collect();
    assert_eq!(path, to(&[1, 0]));
}

#[test]
fn a_long_step_of_time_covers_several_cells_and_carries_the_rest_over() {
    let mut walker = Walker::new(IVec2::ZERO, 10.0);
    walker.walk(to(&[1, 2, 3, 4]));
    let reports = alone(&mut walker, 0.25);
    assert_eq!(reports.len(), 5);
    assert_eq!(walker.position(), vec2(2.5, 0.0));
}

#[test]
fn frames_that_add_up_to_a_step_end_it() {
    let mut walker = Walker::new(IVec2::ZERO, 6.0);
    walker.walk(to(&[1]));
    let mut told = Vec::new();
    for _ in 0..10 {
        told.extend(alone(&mut walker, 1.0 / 60.0));
    }
    assert_eq!(told.last(), Some(&Finished(ivec2(1, 0))));
}

#[test]
fn every_step_takes_the_same_time_however_far() {
    let mut knight = at(0);
    knight.walk([ivec2(1, 2), ivec2(2, 3)]);
    let _ = alone(&mut knight, 0.5);
    assert_eq!(knight.position(), vec2(0.5, 1.0));
    let _ = alone(&mut knight, 1.0);
    assert_eq!(knight.position(), vec2(1.5, 2.5));
}

#[test]
fn a_speed_of_0_keeps_the_place_and_the_path() {
    let mut walker = at(0);
    walker.walk(to(&[1, 2]));
    let _ = alone(&mut walker, 0.5);
    for speed in [0.0, -1.0, f32::NAN] {
        walker.set_speed(speed);
        assert_eq!(walker.speed(), 0.0);
        assert_eq!(alone(&mut walker, 1.0), []);
    }
    assert_eq!(walker.position(), vec2(0.5, 0.0));
    walker.set_speed(f32::INFINITY);
    assert_eq!(walker.speed(), f32::MAX);
    assert_eq!(alone(&mut walker, 1.0).last(), Some(&Finished(ivec2(2, 0))));
}

#[test]
fn time_that_makes_no_sense_changes_nothing() {
    let mut walker = at(0);
    walker.walk(to(&[1, 2]));
    let _ = alone(&mut walker, 0.5);
    for dt in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(alone(&mut walker, dt), []);
        assert_eq!(walker.position(), vec2(0.5, 0.0));
        // Nor does it flicker while no time passes.
        assert_eq!(walker.position_between(0.0), vec2(0.5, 0.0));
    }
}

#[test]
fn it_is_drawn_between_where_it_was_and_where_it_is() {
    let mut walker = at(0);
    walker.walk(to(&[1, 2]));
    let _ = alone(&mut walker, 0.75);
    let _ = alone(&mut walker, 0.5);
    let drawn = [0.0, 0.5, 1.0].map(|fraction| walker.position_between(fraction).x);
    assert_eq!(drawn, [0.75, 1.0, 1.25]);
}

#[test]
fn a_crowd_never_shares_a_cell_and_never_gets_stuck() {
    const SIDE: i32 = 5;
    let mut rng = SeededRng::new(221, 0);
    let is_open = |cell: IVec2| (0..SIDE).contains(&cell.x) && (0..SIDE).contains(&cell.y);

    for round in 0..100 {
        let mut cells: Vec<_> = (0..SIDE * SIDE)
            .map(|i| ivec2(i % SIDE, i / SIDE))
            .collect();
        rng.shuffle(&mut cells);
        let mut crowd: Vec<_> = cells
            .iter()
            .take(12)
            .map(|cell| Walker::new(*cell, rng.between(0.5, 8.0)))
            .collect();
        let mut has_begun = [false; 12];

        for step in 0..100 {
            let who = rng.int(0..=11) as usize;
            let mut path = vec![crowd[who].cell()];
            for _ in 0..rng.int(0..=4) {
                let way = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];
                path.push(path[path.len() - 1] + *rng.pick(&way).unwrap());
            }
            crowd[who].walk(path);

            let before: Vec<_> = crowd.iter().map(Walker::cell).collect();
            let mut is_in = before.clone();
            for (who, report) in advance(&mut crowd, rng.between(0.0, 0.6).into(), is_open) {
                let at = format!("{who} {report:?} in round {round}, step {step}");
                match report {
                    SetOff { from, to } => {
                        assert_eq!(is_in[who], from, "{at}");
                        assert!(is_open(to) && !is_in.contains(&to), "{at}");
                        is_in[who] = to;
                        has_begun[who] = true;
                    }
                    Reached(cell) => assert_eq!(is_in[who], cell, "{at}"),
                    Finished(cell) => {
                        assert_eq!(is_in[who], cell, "{at}");
                        assert!(has_begun[who], "{at}");
                        has_begun[who] = false;
                    }
                    Blocked(cell) => {
                        assert!(!is_open(cell) || is_in.contains(&cell), "{at}");
                        assert!(!crowd[who].is_walking(), "{at}");
                        has_begun[who] = false;
                    }
                }
            }
            let now: Vec<_> = crowd.iter().map(Walker::cell).collect();
            assert_eq!(now, is_in);
            let distinct: BTreeSet<_> = now.iter().map(|cell| (cell.x, cell.y)).collect();
            assert_eq!(distinct.len(), 12, "round {round}, step {step}");
        }

        // Whoever has a free cell beside them can still walk there.
        let _ = advance(&mut crowd, 100.0, is_open);
        assert!(crowd.iter().all(|walker| !walker.is_walking()));
        for who in 0..crowd.len() {
            let is_free =
                |cell: &IVec2| is_open(*cell) && crowd.iter().all(|it| it.cell() != *cell);
            let ways = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];
            let beside = ways
                .map(|way| crowd[who].cell() + way)
                .into_iter()
                .find(is_free);
            if let Some(beside) = beside {
                crowd[who].walk([beside]);
                let reports = advance(&mut crowd, 100.0, is_open);
                assert_eq!(reports.last(), Some(&(who, Finished(beside))));
            }
        }
    }
}
