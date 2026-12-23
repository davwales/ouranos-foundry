use core::fmt;

use glam::{I64Vec2, IVec2};

use crate::{Region, Road, Town};

/// The most cells along each side of the world. More would cost memory, and time to fill.
const MOST_CELLS: i32 = 128;

/// The world as a coarse grid of cells. Each lists the few things that may be at one of its tiles,
/// so that no query has to look at all of them.
#[derive(Clone, PartialEq)]
pub(crate) struct Index {
    size: i32,
    cell_size: i32,
    side: i32,
    cells: Vec<Cell>,
}

#[derive(Clone, Default, PartialEq)]
pub(crate) struct Cell {
    /// Every one whose centre is the nearest to some tile, and maybe a few more.
    pub regions: Vec<usize>,
    pub towns: Vec<usize>,
    pub stretches: Vec<Stretch>,
}

/// A road between two of its bends.
#[derive(Clone, PartialEq)]
pub(crate) struct Stretch {
    pub road: usize,
    from: I64Vec2,
    to: I64Vec2,
}

impl Index {
    pub fn new<B>(size: i32, regions: &[Region<B>], towns: &[Town], roads: &[Road]) -> Self {
        let cell_size = size / MOST_CELLS + 1;
        let side = (size - 1) / cell_size + 1;
        let first_tiles =
            (0..side).flat_map(|y| (0..side).map(move |x| IVec2::new(x, y) * cell_size));
        let with_regions = |low| Cell {
            regions: nearest(regions, low, low + (cell_size - 1)),
            ..Cell::default()
        };
        let cells = first_tiles.map(with_regions).collect();
        let mut index = Self {
            size,
            cell_size,
            side,
            cells,
        };

        for (i, town) in towns.iter().enumerate() {
            index.fill(town.at - town.radius, town.at + town.radius, |cell| {
                cell.towns.push(i)
            });
        }
        for (road, Road { path, .. }) in roads.iter().enumerate() {
            for (a, b) in path.iter().zip(path.iter().skip(1)) {
                let (from, to) = (a.as_i64vec2(), b.as_i64vec2());
                let stretch = Stretch { road, from, to };
                index.fill(a.min(*b), a.max(*b), |cell| {
                    cell.stretches.push(stretch.clone())
                });
            }
        }
        index
    }

    /// The cell a tile is in. `None` outside the world.
    pub fn cell(&self, tile: IVec2) -> Option<&Cell> {
        let is_inside = tile.cmpge(IVec2::ZERO).all() && tile.cmplt(IVec2::splat(self.size)).all();
        is_inside.then(|| self.cells(tile, tile).next()).flatten()
    }

    /// The cells with a tile between two corners.
    pub fn cells(&self, low: IVec2, high: IVec2) -> impl Iterator<Item = &Cell> {
        self.numbers(low, high)
            .filter_map(|cell| self.cells.get(cell))
    }

    fn fill(&mut self, low: IVec2, high: IVec2, mut add: impl FnMut(&mut Cell)) {
        for cell in self.numbers(low, high) {
            self.cells.get_mut(cell).into_iter().for_each(&mut add);
        }
    }

    fn numbers(&self, low: IVec2, high: IVec2) -> impl Iterator<Item = usize> + use<> {
        let last = IVec2::splat(self.size - 1);
        let [low, high] = [low, high].map(|tile| tile.clamp(IVec2::ZERO, last) / self.cell_size);
        let side = self.side;
        (low.y..=high.y).flat_map(move |y| (low.x..=high.x).map(move |x| (y * side + x) as usize))
    }
}

// The cells say nothing that the plan doesn't, in thousands of lines.
impl fmt::Debug for Index {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Index")
    }
}

impl Stretch {
    /// Whether the line runs through a tile, or passes it with fewer than `within` tiles between.
    pub fn is_near(&self, tile: IVec2, within: u32) -> bool {
        let (along, away) = (self.to - self.from, tile.as_i64vec2() - self.from);
        let (length_squared, progress) = (along.length_squared(), along.dot(away));
        // Half a tile more than `within`, and all of it doubled to have no halves.
        let reach_squared = (i128::from(within) * 2 + 1).pow(2);
        if progress <= 0 {
            return i128::from(away.length_squared()) * 4 <= reach_squared;
        }
        if progress >= length_squared {
            return i128::from(away.distance_squared(along)) * 4 <= reach_squared;
        }
        let across = i128::from(along.perp_dot(away));
        across * across * 4 <= reach_squared * i128::from(length_squared)
    }
}

/// The regions whose centre may be the nearest one to a tile in this part of the world.
fn nearest<B>(regions: &[Region<B>], low: IVec2, high: IVec2) -> Vec<usize> {
    let (low, high) = (low.as_i64vec2(), high.as_i64vec2());
    let at_most = |center: I64Vec2| {
        (center - low)
            .abs()
            .max((center - high).abs())
            .length_squared()
    };
    let at_least = |center: I64Vec2| center.distance_squared(center.clamp(low, high));

    let centers = regions.iter().map(|region| region.center.as_i64vec2());
    let reach = centers.clone().map(at_most).min().unwrap_or(0);
    let near = centers
        .enumerate()
        .filter(|(_, center)| at_least(*center) <= reach);
    near.map(|(region, _)| region).collect()
}
