use core::convert::Infallible;

use rand_core::TryRng;

const INCREMENT: u64 = 0x9e37_79b9_7f4a_7c15;

/// A stream of random numbers (SplitMix64), decided entirely by its seed and salt.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    /// Starts the stream for one use, named by `salt`, of a seed.
    #[must_use]
    pub fn new(seed: u64, salt: u64) -> Self {
        Self {
            state: combine(seed, salt),
        }
    }

    /// Starts the stream of one chunk or tile. For one seed and salt, no two coordinates share a
    /// stream.
    #[must_use]
    pub fn for_coords(seed: u64, x: i32, y: i32, salt: u64) -> Self {
        let mut key = (u64::from(x.cast_unsigned()) << 32) | u64::from(y.cast_unsigned());
        Self::new(combine(seed, salt), next(&mut key))
    }

    /// Splits off an independent stream. Uses up one number of this one.
    #[must_use]
    pub fn derive(&mut self) -> Self {
        Self::new(next(&mut self.state), 0)
    }
}

impl TryRng for SeededRng {
    type Error = Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Infallible> {
        // The high half: it is the better mixed of the two.
        Ok((next(&mut self.state) >> 32) as u32)
    }

    fn try_next_u64(&mut self) -> Result<u64, Infallible> {
        Ok(next(&mut self.state))
    }

    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Infallible> {
        for chunk in dst.chunks_mut(8) {
            for (to, from) in chunk.iter_mut().zip(next(&mut self.state).to_le_bytes()) {
                *to = from;
            }
        }
        Ok(())
    }
}

fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(INCREMENT);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn combine(a: u64, b: u64) -> u64 {
    a ^ b
        .wrapping_add(0x9e37_79b9)
        .wrapping_add(a << 6)
        .wrapping_add(a >> 2)
}
