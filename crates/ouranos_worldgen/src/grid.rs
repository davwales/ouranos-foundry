use core::fmt;
use std::error::Error;

use glam::{IVec2, Vec3};

/// Which chunk. Chunk (0, 0) starts at tile (0, 0), and chunk (-1, 0) is the one to its left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "bevy",
    derive(bevy_ecs::component::Component, bevy_reflect::Reflect)
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChunkPos {
    /// Counts along X.
    pub x: i32,
    /// Counts along Y in 2D, and along Z on the ground of a 3D world.
    pub y: i32,
}

impl ChunkPos {
    /// The chunk at these coordinates.
    #[must_use]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// How the world is divided into chunks and tiles, and where they are. A resource.
///
/// A chunk, tile or position to the left of 0 or below it is as good as any other.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct ChunkGrid {
    chunk_size: i32,
    tile_size: f32,
    ground: bool,
}

impl ChunkGrid {
    /// Chunks of `chunk_size` by `chunk_size` tiles, each `tile_size` wide, across X and Y.
    ///
    /// # Errors
    ///
    /// When a chunk has no tiles, or a tile no positive, finite size.
    pub fn new_2d(chunk_size: i32, tile_size: f32) -> Result<Self, BadGrid> {
        let is_size = tile_size > 0.0 && tile_size.is_finite();
        let grid = Self {
            chunk_size,
            tile_size,
            ground: false,
        };
        (chunk_size > 0 && is_size)
            .then_some(grid)
            .ok_or(BadGrid(chunk_size, tile_size))
    }

    /// The same on the ground of a 3D world: a tile's `y` goes along Z, and Y is up.
    ///
    /// # Errors
    ///
    /// Like [`new_2d`](Self::new_2d).
    pub fn new_3d(chunk_size: i32, tile_size: f32) -> Result<Self, BadGrid> {
        let grid = Self::new_2d(chunk_size, tile_size)?;
        Ok(Self {
            ground: true,
            ..grid
        })
    }

    /// The tile at a position in the world. The third axis makes no difference.
    #[must_use]
    pub fn tile_at(&self, position: Vec3) -> IVec2 {
        let across = if self.ground { position.z } else { position.y };
        IVec2::new(
            (position.x / self.tile_size).floor() as i32,
            (across / self.tile_size).floor() as i32,
        )
    }

    /// The chunk at a position in the world.
    #[must_use]
    pub fn chunk_at(&self, position: Vec3) -> ChunkPos {
        self.chunk_of(self.tile_at(position))
    }

    /// The chunk a tile is in.
    #[must_use]
    pub fn chunk_of(&self, tile: IVec2) -> ChunkPos {
        ChunkPos {
            x: tile.x.div_euclid(self.chunk_size),
            y: tile.y.div_euclid(self.chunk_size),
        }
    }

    /// Every tile of a chunk: row by row, and along X in each row.
    pub fn tiles(&self, chunk: ChunkPos) -> impl Iterator<Item = IVec2> + use<> {
        let (first, size) = (self.first_tile(chunk), self.chunk_size);
        (0..size).flat_map(move |y| (0..size).map(move |x| first.saturating_add(IVec2::new(x, y))))
    }

    /// Which of the [`tiles`](Self::tiles) of its chunk a tile is.
    #[must_use]
    pub fn index_of(&self, tile: IVec2) -> usize {
        let within = |at: i32| at.rem_euclid(self.chunk_size) as usize;
        within(tile.y) * self.chunk_size as usize + within(tile.x)
    }

    /// The tile a chunk starts with.
    #[must_use]
    pub fn first_tile(&self, chunk: ChunkPos) -> IVec2 {
        IVec2::new(chunk.x, chunk.y).saturating_mul(IVec2::splat(self.chunk_size))
    }

    /// Where a tile starts in the world.
    #[must_use]
    pub fn corner(&self, tile: IVec2) -> Vec3 {
        self.place(tile, 0.0)
    }

    /// Where the middle of a tile is in the world.
    #[must_use]
    pub fn center(&self, tile: IVec2) -> Vec3 {
        self.place(tile, 0.5)
    }

    fn place(&self, tile: IVec2, further: f32) -> Vec3 {
        let x = (tile.x as f32 + further) * self.tile_size;
        let y = (tile.y as f32 + further) * self.tile_size;
        if self.ground {
            Vec3::new(x, 0.0, y)
        } else {
            Vec3::new(x, y, 0.0)
        }
    }
}

/// There can be no [`ChunkGrid`] with chunks this many tiles wide, or with tiles of this size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadGrid(pub i32, pub f32);

impl fmt::Display for BadGrid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a chunk can't have {0} by {0} tiles, each {1} wide",
            self.0, self.1
        )
    }
}

impl Error for BadGrid {}
