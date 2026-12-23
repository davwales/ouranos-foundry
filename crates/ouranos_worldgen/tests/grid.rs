//! From tiles to chunks to positions in the world, and back.
#![allow(clippy::unwrap_used)]

use glam::{IVec2, Vec3};
use ouranos_worldgen::{BadGrid, ChunkGrid, ChunkPos};

#[test]
fn tiles_left_of_and_below_0_are_in_negative_chunks() {
    let grid = ChunkGrid::new_2d(16, 2.0).unwrap();
    for (tile, chunk) in [(-17, -2), (-16, -1), (-1, -1), (0, 0), (15, 0), (16, 1)] {
        assert_eq!(grid.chunk_of(IVec2::new(tile, 0)), ChunkPos::new(chunk, 0));
        assert_eq!(grid.chunk_of(IVec2::new(0, tile)), ChunkPos::new(0, chunk));
    }
    for (position, tile) in [
        (-2.1, -2),
        (-2.0, -1),
        (-0.1, -1),
        (0.0, 0),
        (1.9, 0),
        (2.0, 1),
    ] {
        assert_eq!(
            grid.tile_at(Vec3::new(position, 0.0, 9.0)),
            IVec2::new(tile, 0)
        );
        assert_eq!(
            grid.tile_at(Vec3::new(0.0, position, 9.0)),
            IVec2::new(0, tile)
        );
    }
    assert_eq!(
        grid.chunk_at(Vec3::new(-0.1, 32.0, 0.0)),
        ChunkPos::new(-1, 1)
    );
}

#[test]
fn a_chunk_lists_its_tiles_row_by_row() {
    let grid = ChunkGrid::new_2d(3, 1.0).unwrap();
    let chunk = ChunkPos::new(-1, 2);

    let tiles: Vec<_> = grid.tiles(chunk).collect();

    assert_eq!(tiles.len(), 9);
    assert_eq!(
        tiles[..4],
        [(-3, 6), (-2, 6), (-1, 6), (-3, 7)].map(IVec2::from)
    );
    assert_eq!(grid.first_tile(chunk), tiles[0]);
    for (index, tile) in tiles.into_iter().enumerate() {
        assert_eq!(grid.chunk_of(tile), chunk);
        assert_eq!(grid.index_of(tile), index);
    }
}

#[test]
fn a_position_leads_back_to_its_tile_in_2d_and_on_the_ground() {
    let flat = ChunkGrid::new_2d(8, 0.3).unwrap();
    let ground = ChunkGrid::new_3d(8, 0.3).unwrap();
    let tile = IVec2::new(-7, 40);

    assert_eq!(flat.center(tile), Vec3::new(-6.5 * 0.3, 40.5 * 0.3, 0.0));
    assert_eq!(ground.center(tile), Vec3::new(-6.5 * 0.3, 0.0, 40.5 * 0.3));
    assert_eq!(ground.corner(tile), Vec3::new(-7.0 * 0.3, 0.0, 40.0 * 0.3));
    for grid in [flat, ground] {
        assert_eq!(grid.tile_at(grid.center(tile)), tile);
    }
}

#[test]
fn a_place_too_far_to_count_to_is_harmless() {
    let grid = ChunkGrid::new_2d(32, 1.0).unwrap();
    for far in [1e30, -1e30, f32::INFINITY, f32::NAN] {
        let chunk = grid.chunk_at(Vec3::splat(far));
        assert_eq!(grid.tiles(chunk).count(), 1024);
    }
    for far in [i32::MIN, i32::MAX] {
        assert_eq!(grid.tiles(ChunkPos::new(far, far)).count(), 1024);
    }
}

#[test]
fn a_grid_without_tiles_is_an_error() {
    for (chunk_size, tile_size) in [(0, 1.0), (-1, 1.0), (8, 0.0), (8, -1.0), (8, f32::INFINITY)] {
        let error = Err(BadGrid(chunk_size, tile_size));
        assert_eq!(ChunkGrid::new_2d(chunk_size, tile_size), error);
        assert_eq!(ChunkGrid::new_3d(chunk_size, tile_size), error);
    }
    let error = ChunkGrid::new_2d(8, f32::NAN).unwrap_err();
    assert_eq!(
        error.to_string(),
        "a chunk can't have 8 by 8 tiles, each NaN wide"
    );
}
