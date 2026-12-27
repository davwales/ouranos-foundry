use core::mem;
use std::collections::{BTreeMap, VecDeque};

#[cfg(feature = "bevy")]
use bevy_ecs::reflect::ReflectComponent;
use glam::{IVec2, Vec2};

use crate::{Key, key};

/// How much of a step may be missing at its end. Frame times add up to just under it.
const TOLERANCE: f64 = 1e-6;

/// Someone who walks from cell to cell, or stands in one.
///
/// It is always in one cell, and nobody else can walk into that. When it sets off, the next cell is
/// its own at once, and the one it leaves is free.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "bevy",
    derive(bevy_ecs::component::Component, bevy_reflect::Reflect),
    reflect(Component)
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(from = "Saved"))]
pub struct Walker {
    cell: IVec2,
    step: Option<Step>,
    path: VecDeque<IVec2>,
    speed: f32,
    /// Where it was before time last passed.
    #[cfg_attr(feature = "serde", serde(skip))]
    before: Vec2,
}

/// The way into a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_reflect::Reflect))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
struct Step {
    from: IVec2,
    /// From 0 to 1.
    progress: f64,
}

/// One thing that happened to a [`Walker`]. Each walk that began ends once, by being finished or by
/// being blocked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkReport {
    /// It is on its way from one cell to the next, which is its own from now on.
    SetOff {
        /// The cell it left, which is free now.
        from: IVec2,
        /// The cell it goes to.
        to: IVec2,
    },
    /// It is in the middle of this cell.
    Reached(IVec2),
    /// Its path ends in this cell, which it has just reached.
    Finished(IVec2),
    /// This cell was next, but somebody is in it, or nobody can walk there. It stays where it is,
    /// and the rest of its path is forgotten.
    Blocked(IVec2),
}

impl Walker {
    /// Stands in the middle of this cell, and walks this many cells per second.
    #[must_use]
    pub fn new(cell: IVec2, speed: f32) -> Self {
        Self {
            cell,
            step: None,
            path: VecDeque::new(),
            speed: sane(speed),
            before: cell.as_vec2(),
        }
    }

    /// The cell that is its own: the one it is in, or on its way to.
    #[must_use]
    pub fn cell(&self) -> IVec2 {
        self.cell
    }

    /// Where it is, counted in cells. The middle of cell (3, 2) is at (3.0, 2.0).
    #[must_use]
    pub fn position(&self) -> Vec2 {
        let to = self.cell.as_vec2();
        self.step.map_or(to, |step| {
            step.from.as_vec2().lerp(to, step.progress as f32)
        })
    }

    /// Where to draw it between two steps of time: from 0, where it was before the last one, to 1,
    /// where it is now.
    #[must_use]
    pub fn position_between(&self, fraction: f32) -> Vec2 {
        self.before.lerp(self.position(), fraction)
    }

    /// The cells it still wants to walk to, after the one that is its own.
    pub fn path(&self) -> impl Iterator<Item = IVec2> {
        self.path.iter().copied()
    }

    /// Whether it is between two cells, or has a path to walk.
    #[must_use]
    pub fn is_walking(&self) -> bool {
        self.step.is_some() || !self.path.is_empty()
    }

    /// Makes this its path, in place of the one it had. It ends the step it is in first, so the path
    /// starts from [`cell`](Self::cell).
    ///
    /// It goes from each cell to the next, wherever that is, and all steps take the same time. A cell
    /// that it would be in already is skipped.
    pub fn walk(&mut self, path: impl IntoIterator<Item = IVec2>) {
        self.path.clear();
        let mut last = self.cell;
        for cell in path {
            if mem::replace(&mut last, cell) != cell {
                self.path.push_back(cell);
            }
        }
    }

    /// Forgets its path. It ends the step it is in, and stands still.
    pub fn stop(&mut self) {
        self.path.clear();
    }

    /// Puts it into a cell at once, as when it is spawned or goes through a door. It forgets its
    /// path.
    ///
    /// This doesn't ask whether the cell is free. Several can be placed in one cell, and each of them
    /// can walk out of it.
    pub fn place(&mut self, cell: IVec2) {
        *self = Self::new(cell, self.speed);
    }

    /// How many cells it walks per second.
    #[must_use]
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// Changes how many cells it walks per second, from where it is. At 0 it stays there, and keeps
    /// its path.
    pub fn set_speed(&mut self, speed: f32) {
        self.speed = sane(speed);
    }

    /// Walks as far as it gets. Returns whether it has to wait for the next cell to become free.
    fn go(
        &mut self,
        distance: &mut f64,
        taken: &mut Taken,
        is_open: impl Fn(IVec2) -> bool,
        mut report: impl FnMut(WalkReport),
    ) -> bool {
        while *distance > 0.0 {
            if let Some(step) = &mut self.step {
                let left = 1.0 - step.progress;
                if *distance < left - TOLERANCE {
                    step.progress += *distance;
                    return false;
                }
                *distance = (*distance - left).max(0.0);
                self.step = None;
                report(WalkReport::Reached(self.cell));
                if self.path.is_empty() {
                    report(WalkReport::Finished(self.cell));
                }
                continue;
            }

            let Some(&next) = self.path.front() else {
                return false;
            };
            if !is_open(next) {
                self.path.clear();
                report(WalkReport::Blocked(next));
                return false;
            }
            if taken.has(next) {
                return true;
            }
            self.path.pop_front();
            taken.leave(self.cell);
            taken.enter(next);
            let from = mem::replace(&mut self.cell, next);
            let progress = 0.0;
            self.step = Some(Step { from, progress });
            report(WalkReport::SetOff { from, to: next });
        }
        false
    }
}

/// Lets time pass for everyone on a grid. Tells what happened in the order it did, each with the
/// number of the walker, counted from 0.
///
/// `is_open` says where one can walk at all. Whether somebody is in a cell is not its concern: give
/// this everyone at once, and no two walk into one cell. They go one after another, but one whose next
/// cell isn't free yet waits until the others have gone. So a row of them sets off together, whoever
/// is first.
#[must_use]
pub fn advance<'a>(
    walkers: impl IntoIterator<Item = &'a mut Walker>,
    dt: f64,
    is_open: impl Fn(IVec2) -> bool,
) -> Vec<(usize, WalkReport)> {
    let mut walkers: Vec<_> = walkers.into_iter().collect();
    let mut taken = Taken::default();
    let mut going = Vec::new();
    for (index, walker) in walkers.iter_mut().enumerate() {
        walker.before = walker.position();
        taken.enter(walker.cell);
        if walker.is_walking() && dt.is_finite() {
            going.push((index, dt * f64::from(walker.speed)));
        }
    }

    let mut reports = Vec::new();
    loop {
        let told = reports.len();
        going.retain_mut(|(index, distance)| {
            walkers.get_mut(*index).is_some_and(|walker| {
                walker.go(distance, &mut taken, &is_open, |report| {
                    reports.push((*index, report));
                })
            })
        });
        // Nobody left a cell, so nobody can go into one.
        if reports.len() == told {
            break;
        }
    }

    for (index, _) in going {
        if let Some(walker) = walkers.get_mut(index)
            && let Some(next) = mem::take(&mut walker.path).pop_front()
        {
            reports.push((index, WalkReport::Blocked(next)));
        }
    }
    reports
}

/// How many are in each cell. More than one, if they were placed there.
#[derive(Default)]
struct Taken(BTreeMap<Key, u32>);

impl Taken {
    fn has(&self, cell: IVec2) -> bool {
        self.0.contains_key(&key(cell))
    }

    fn enter(&mut self, cell: IVec2) {
        *self.0.entry(key(cell)).or_default() += 1;
    }

    fn leave(&mut self, cell: IVec2) {
        if let Some(count) = self.0.get_mut(&key(cell)) {
            *count -= 1;
            if *count == 0 {
                self.0.remove(&key(cell));
            }
        }
    }
}

/// A save may have been edited, or be damaged.
#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
struct Saved {
    cell: IVec2,
    step: Option<Step>,
    path: Vec<IVec2>,
    speed: f32,
}

#[cfg(feature = "serde")]
impl From<Saved> for Walker {
    fn from(saved: Saved) -> Self {
        let mut walker = Self::new(saved.cell, saved.speed);
        walker.step = saved.step.map(|step| Step {
            progress: step.progress.clamp(0.0, 1.0),
            ..step
        });
        walker.walk(saved.path);
        walker.before = walker.position();
        walker
    }
}

/// Not negative, not infinite, and a number.
fn sane(speed: f32) -> f32 {
    if speed > 0.0 {
        speed.min(f32::MAX)
    } else {
        0.0
    }
}
