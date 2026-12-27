use core::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use glam::IVec2;

use crate::{Key, key};

/// The length of a step to the side and of a diagonal one. Whole numbers, so that a path is the same
/// on every machine.
const STRAIGHT: u64 = 10;
const DIAGONAL: u64 = 14;

/// Finds the cheapest path from one cell to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct Pathfinder {
    diagonals: bool,
    most_cells: usize,
}

impl Pathfinder {
    /// Paths that go left, right, up and down.
    #[must_use]
    pub fn four_ways() -> Self {
        Self {
            diagonals: false,
            most_cells: 10_000,
        }
    }

    /// Paths that go diagonally too, but never past the corner of a cell where nobody can walk.
    #[must_use]
    pub fn eight_ways() -> Self {
        Self {
            diagonals: true,
            ..Self::four_ways()
        }
    }

    /// Gives up after looking at this many cells, instead of 10,000. If there is no path, it looks at
    /// all that can be reached, and a world without an end would keep it busy forever.
    #[must_use]
    pub fn most_cells(mut self, cells: usize) -> Self {
        self.most_cells = cells;
        self
    }

    /// The cheapest path: every cell after `from`, up to `to`. `None` if there is none, or it gave up
    /// looking. The same cells always give the same path.
    ///
    /// `cost` says what a cell costs to walk into, compared with others: 1 for a floor and 3 for mud,
    /// or `None` where nobody can walk. 0 counts as 1.
    #[must_use]
    pub fn find(
        &self,
        from: IVec2,
        to: IVec2,
        cost: impl Fn(IVec2) -> Option<u32>,
    ) -> Option<Vec<IVec2>> {
        if from == to {
            return Some(Vec::new());
        }
        cost(to)?;

        // What it costs to get to a cell, and from where.
        let mut known = BTreeMap::from([(key(from), (0, from))]);
        // By the least that a path through a cell can cost, and then by how close the cell is.
        let left = self.at_least(from, to);
        let mut open = BinaryHeap::from([Reverse((left, left, key(from)))]);
        let mut looked_at = 0;
        while let Some(Reverse((total, left, at))) = open.pop() {
            if at == key(to) {
                return Some(trace(&known, from, to));
            }
            let Some(&(so_far, _)) = known.get(&at) else {
                continue;
            };
            // A cheaper way to it was found since.
            if so_far + left < total {
                continue;
            }
            looked_at += 1;
            if looked_at > self.most_cells {
                return None;
            }

            let at = IVec2::from(at);
            for (next, length) in self.around(at, &cost) {
                let Some(cost) = cost(next) else {
                    continue;
                };
                let so_far = so_far + length * u64::from(cost.max(1));
                if known
                    .get(&key(next))
                    .is_none_or(|(before, _)| so_far < *before)
                {
                    known.insert(key(next), (so_far, at));
                    let left = self.at_least(next, to);
                    open.push(Reverse((so_far + left, left, key(next))));
                }
            }
        }
        None
    }

    /// The cells next to one, and how long the step there is.
    fn around(
        &self,
        at: IVec2,
        cost: impl Fn(IVec2) -> Option<u32>,
    ) -> impl Iterator<Item = (IVec2, u64)> {
        let go = move |x, y| at.checked_add(IVec2::new(x, y));
        let straight = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .filter_map(move |(x, y)| Some((go(x, y)?, STRAIGHT)));
        let is_open = move |cell: Option<IVec2>| cell.and_then(&cost).is_some();
        let diagonal = [(1, 1), (-1, 1), (1, -1), (-1, -1)]
            .into_iter()
            .filter(|_| self.diagonals)
            .filter(move |(x, y)| is_open(go(*x, 0)) && is_open(go(0, *y)))
            .filter_map(move |(x, y)| Some((go(x, y)?, DIAGONAL)));
        straight.chain(diagonal)
    }

    /// What a path costs if every cell on the way costs 1.
    fn at_least(&self, from: IVec2, to: IVec2) -> u64 {
        let (x, y) = (from.x.abs_diff(to.x).into(), from.y.abs_diff(to.y).into());
        let (short, long) = (u64::min(x, y), u64::max(x, y));
        if self.diagonals {
            DIAGONAL * short + STRAIGHT * (long - short)
        } else {
            STRAIGHT * (short + long)
        }
    }
}

/// Goes back from the end to the start.
fn trace(known: &BTreeMap<Key, (u64, IVec2)>, from: IVec2, to: IVec2) -> Vec<IVec2> {
    let mut path = Vec::new();
    let mut at = to;
    while at != from {
        path.push(at);
        at = known.get(&key(at)).map_or(from, |(_, before)| *before);
    }
    path.reverse();
    path
}
