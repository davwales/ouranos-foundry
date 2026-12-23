use core::ops::RangeInclusive;

use rand_core::Rng;

const UNIT: f64 = 1.0 / (1_u64 << 53) as f64;
const BELOW_ONE: f32 = 1.0_f32.next_down();

/// What a game asks of a random generator. The same generator state always gives the same answer,
/// in every version of this crate.
pub trait Draw: Rng {
    /// From 0 up to, but never, 1.
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * UNIT
    }

    /// From 0 up to, but never, 1.
    fn unit_f32(&mut self) -> f32 {
        // Rounding to f32 can reach 1.
        (self.unit() as f32).min(BELOW_ONE)
    }

    /// From `min` up to, but never, `max`. Gives `min` when there is nothing between them, or
    /// when either is infinite or not a number.
    fn between(&mut self, min: f32, max: f32) -> f32 {
        if !(min < max && min.is_finite() && max.is_finite()) {
            return min;
        }

        let value = (f64::from(min) + self.unit() * (f64::from(max) - f64::from(min))) as f32;
        if value < max { value } else { max.next_down() }
    }

    /// A whole number from the range, both ends included. Gives the start of an empty range.
    fn int(&mut self, range: RangeInclusive<i32>) -> i32 {
        let (min, max) = (i64::from(*range.start()), i64::from(*range.end()));
        if min >= max {
            return *range.start();
        }

        let offset = below(self, (max - min).unsigned_abs() + 1);
        // Within the range, so it fits both types.
        (min + offset as i64) as i32
    }

    /// True this often: 0 is never, 1 is always. Uses one number either way.
    fn chance(&mut self, probability: f32) -> bool {
        self.unit() < f64::from(probability)
    }

    /// True or false, equally often.
    fn coin(&mut self) -> bool {
        self.next_u64() >> 63 != 0
    }

    /// A position in something `len` long.
    fn index(&mut self, len: usize) -> Option<usize> {
        (len > 0).then(|| below(self, len as u64) as usize)
    }

    /// One of the items, each equally likely.
    fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        self.index(items.len()).and_then(|index| items.get(index))
    }

    /// The position of one of the weights, each as likely as its share of the total. Weights that
    /// aren't positive, finite numbers are never picked.
    fn pick_weighted<W>(&mut self, weights: W) -> Option<usize>
    where
        W: IntoIterator<Item = f32>,
        W::IntoIter: Clone,
    {
        let pickable = weights
            .into_iter()
            .enumerate()
            .filter(|(_, weight)| *weight > 0.0 && weight.is_finite())
            .map(|(index, weight)| (index, f64::from(weight)));

        let total: f64 = pickable.clone().map(|(_, weight)| weight).sum();
        let (last, _) = pickable.clone().last()?;

        let roll = self.unit() * total;
        let mut reached = 0.0;
        for (index, weight) in pickable {
            reached += weight;
            if roll < reached {
                return Some(index);
            }
        }

        // The sum can fall just short of the total through rounding.
        Some(last)
    }

    /// Puts the items in a random order, each order equally likely.
    fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            items.swap(last, below(self, last as u64 + 1) as usize);
        }
    }
}

impl<R: Rng + ?Sized> Draw for R {}

/// Lemire's method: from 0 up to, but never, `range`, with no number more likely than another.
fn below<R: Rng + ?Sized>(rng: &mut R, range: u64) -> u64 {
    let mut wide = u128::from(rng.next_u64()) * u128::from(range);
    if (wide as u64) < range {
        let threshold = range.wrapping_neg() % range;
        while (wide as u64) < threshold {
            wide = u128::from(rng.next_u64()) * u128::from(range);
        }
    }

    (wide >> 64) as u64
}
