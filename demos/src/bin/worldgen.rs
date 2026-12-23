//! A planned world, painted chunk by chunk on other threads as the player comes near.

use std::collections::{BTreeMap, BTreeSet};

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::{Anchor, Text2dShadow};
use bevy::tasks::futures::check_ready;
use bevy::tasks::{AsyncComputeTaskPool, Task};
use demos::{Readout, demo, palette};
use ouranos_rng::{Draw, SeededRng};
use ouranos_worldgen::{
    BiomeRules, ChunkGrid, ChunkLoader, ChunkPos, ChunkWorld, Chunks, CurrentWorld, WorldPlan,
    WorldRules, WorldgenPlugin,
};

/// Tiles on each side of the world.
const SIZE: i32 = 1200;
/// Tiles on each side of a chunk.
const CHUNK: i32 = 16;
/// How wide a tile is on the screen.
const TILE: f32 = 16.0;
/// Painted pixels on each side of a tile.
const DOTS: usize = 8;
/// The map has one pixel for this many tiles.
const MAP_STEP: i32 = 3;
/// How far the camera zooms out to show all of the map.
const MAP_ZOOM: f32 = SIZE as f32 * TILE / 690.0;

// Every use of the seed draws from numbers of its own.
const RUINS: u64 = 1;
const NAMES: u64 = 2;
const PLOTS: u64 = 3;
const PLANTS: u64 = 4;
const GRAIN: u64 = 5;
const SHORE: u64 = 6;
const BORDER: u64 = 7;
const SHADE: u64 = 9;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Biome {
    Meadow,
    Forest,
    Heath,
    Desert,
    Snow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tile {
    Sea { depth: f32 },
    Beach,
    Ground(Biome),
    Plant(Biome),
    Road,
    Street,
    Roof { color: usize, row: i32 },
    Hole,
}

/// The game's world: the plan, and what this game adds to it.
struct Land {
    plan: WorldPlan<Biome>,
    ruins: Vec<IVec2>,
}

/// What a chunk is made of. The other parts of its entity are for looks.
#[derive(Component)]
struct Tiles(Vec<Tile>);

/// Painted on another thread, too, and then handed to the renderer.
#[derive(Component)]
struct Picture(Image);

#[derive(Component)]
struct Ruins(Vec<IVec2>);

/// The tiles that the player dug, kept while their chunk is away.
#[derive(Resource, Default)]
struct Dug(BTreeMap<ChunkPos, BTreeSet<usize>>);

/// The whole plan, seen from high above, while it is being painted.
#[derive(Component)]
struct MapTask(Task<Image>);

#[derive(Component)]
struct Map;

#[derive(Component)]
struct TownLabel;

#[derive(Component)]
struct Player;

/// 0 is close by, 1 shows the whole map.
#[derive(Resource, Default)]
struct Zoom {
    now: f32,
    to: f32,
}

fn main() {
    let grid = ChunkGrid::new_2d(CHUNK, TILE).expect("the sizes above make sense");
    demo(
        "World generation",
        "W A S D  walk, with Shift to run\n\
         M  look at the whole map, and walk on from there\n\
         Space  dig: it stays dug when you come back\n\
         Q E  load fewer or more chunks around you\n\
         N  another world",
    )
    .add_plugins(WorldgenPlugin::<Land>::new(grid))
    .init_resource::<Dug>()
    .init_resource::<Zoom>()
    .add_systems(
        Startup,
        (
            setup,
            |commands: Commands, player: Single<&mut Transform, With<Player>>| {
                enter_world(7, commands, &mut player.into_inner());
            },
        )
            .chain(),
    )
    .add_systems(
        Update,
        (
            keys,
            walk,
            dig,
            dig_again,
            show_chunks,
            fade_in,
            show_map,
            look,
            read_out,
        )
            .chain(),
    )
    .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn(Camera2d);
    commands.spawn((
        Player,
        ChunkLoader { radius: 3 },
        Mesh2d(meshes.add(Circle::new(11.0))),
        MeshMaterial2d(materials.add(palette::TEXT)),
        Transform::default(),
        children![(
            Mesh2d(meshes.add(Circle::new(8.0))),
            MeshMaterial2d(materials.add(palette::PLAYER)),
            Transform::from_xyz(0.0, 0.0, 0.1),
        )],
    ));

    // The ground is as bright as the text on it.
    for (top, bottom, height) in [(px(0), auto(), 200), (auto(), px(0), 92)] {
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top,
                bottom,
                width: px(500),
                height: px(height),
                ..default()
            },
            BackgroundColor(palette::BACKGROUND.with_alpha(0.85)),
            GlobalZIndex(-1),
        ));
    }
}

/// All it takes to start a world, or to replace one.
fn enter_world(seed: u64, mut commands: Commands, player: &mut Transform) {
    let land = Land::new(seed);

    let towns = land.plan.towns();
    let middle = IVec2::splat(SIZE / 2);
    let start = towns
        .iter()
        .filter(|town| town.radius >= 10)
        .map(|town| town.at);
    let start = start
        .min_by_key(|at| at.distance_squared(middle))
        .unwrap_or(middle);
    player.translation = ((start.as_vec2() + 0.5) * TILE).extend(3.0);
    for town in towns.iter().filter(|town| town.radius >= 10) {
        commands.spawn((
            TownLabel,
            Text2d::new(land.town_name(town.at).unwrap_or_default()),
            TextFont::from_font_size(15.0),
            TextColor(palette::TEXT),
            Text2dShadow {
                offset: Vec2::new(1.0, -1.0),
                color: palette::BACKGROUND,
            },
            // Just above the town.
            Anchor(Vec2::new(0.0, -1.0)),
            Transform::from_translation((town.at.as_vec2() * TILE).extend(5.0)),
            Visibility::Hidden,
        ));
    }

    commands.insert_resource(CurrentWorld::new(land));
    let map = AsyncComputeTaskPool::get().spawn(async move { Land::new(seed).paint_map() });
    commands.spawn(MapTask(map));
}

impl Land {
    fn new(seed: u64) -> Self {
        let biome = |biome, weight, towns| BiomeRules {
            biome,
            weight,
            towns,
        };
        let rules = WorldRules {
            size: SIZE,
            regions: 16,
            region_distance: 190,
            biomes: vec![
                biome(Biome::Meadow, 3.0, 3..=5),
                biome(Biome::Forest, 3.0, 2..=4),
                biome(Biome::Heath, 2.0, 1..=3),
                biome(Biome::Desert, 2.0, 1..=2),
                biome(Biome::Snow, 2.0, 1..=2),
            ],
            road_bend_every: 24,
            road_stray: 5,
            ..default()
        };
        let plan = WorldPlan::new(seed, &rules).expect("the rules above make sense");

        let mut rng = SeededRng::new(seed, RUINS);
        let mut ruins = Vec::new();
        for town in plan.towns() {
            let away = [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y];
            let away = away[rng.index(4).unwrap_or(0)] * (town.radius + 12);
            if rng.chance(0.6) && plan.road_at(town.at + away, 4).is_none() {
                ruins.push(town.at + away);
            }
        }
        Self { plan, ruins }
    }

    fn town_name(&self, at: IVec2) -> Option<String> {
        let (_, town) = self.plan.town_at(at)?;
        let mut rng = SeededRng::for_coords(self.plan.seed(), town.at.x, town.at.y, NAMES);
        let start = [
            "Oak", "Mill", "Stone", "Winter", "Raven", "Amber", "Fox", "Thorn",
        ];
        let end = ["ford", "ham", "bridge", "stead", "wick", "field"];
        Some(format!("{}{}", rng.pick(&start)?, rng.pick(&end)?))
    }

    fn tile(&self, at: IVec2) -> Tile {
        self.town_tile(at)
            .or_else(|| self.road_tile(at))
            .unwrap_or_else(|| self.wild_tile(at))
    }

    /// Streets every five tiles, and houses on the plots between them.
    fn town_tile(&self, at: IVec2) -> Option<Tile> {
        let (_, town) = self.plan.town_at(at)?;
        let from_middle = at - town.at;
        let (plot, within) = (
            from_middle.div_euclid(IVec2::splat(5)),
            from_middle.rem_euclid(IVec2::splat(5)),
        );
        let fits = |plot: IVec2| {
            let corners =
                [(1, 1), (4, 1), (1, 4), (4, 4)].map(|corner| plot * 5 + IVec2::from(corner));
            corners
                .iter()
                .all(|corner| corner.length_squared() <= town.radius.pow(2))
        };
        let square = if town.radius >= 10 { 5 } else { 0 };
        if within.min_element() == 0 || from_middle.abs().max_element() <= square {
            // It leads along a plot on one side, or on the other.
            let other = (from_middle - 1).div_euclid(IVec2::splat(5));
            let plots = [
                plot,
                other,
                IVec2::new(plot.x, other.y),
                IVec2::new(other.x, plot.y),
            ];
            return plots.into_iter().any(fits).then_some(Tile::Street);
        }

        let door = town.at + plot * 5;
        let mut rng = SeededRng::for_coords(self.plan.seed(), door.x, door.y, PLOTS);
        let color = rng.index(ROOFS.len())?;
        let is_house = fits(plot) && within.y > 1 && rng.chance(0.85);
        is_house.then_some(Tile::Roof {
            color,
            row: within.y,
        })
    }

    fn road_tile(&self, at: IVec2) -> Option<Tile> {
        // Main roads are three tiles wide, the others one.
        let (_, road) = self.plan.road_at(at, 1)?;
        (road.main || self.plan.road_at(at, 0).is_some()).then_some(Tile::Road)
    }

    fn wild_tile(&self, at: IVec2) -> Tile {
        let seed = self.plan.seed();
        // The world is a square and its regions have straight borders. This makes both look grown.
        let shore = 10.0 + 46.0 * noise(seed, at, 52, SHORE) + 9.0 * noise(seed, at, 9, SHORE);
        let to_edge = at.min_element().min((SIZE - 1 - at).min_element()) as f32;
        if to_edge < shore {
            return Tile::Sea {
                depth: shore - to_edge,
            };
        }
        if to_edge < shore + 3.0 {
            return Tile::Beach;
        }

        let stray = |salt| {
            44.0 * (noise(seed, at, 30, salt) - 0.5) + 10.0 * (noise(seed, at, 7, salt) - 0.5)
        };
        let strayed = at + Vec2::new(stray(BORDER), stray(BORDER + 1)).as_ivec2();
        let strayed = strayed.clamp(IVec2::ZERO, IVec2::splat(SIZE - 1));
        let biome = *self.plan.biome_at(strayed).expect("it is inside the world");

        let mut rng = SeededRng::for_coords(seed, at.x, at.y, PLANTS);
        // Plants stand in groups, with clearings between them.
        let crowd = 2.0 * noise(seed, at, 11, PLANTS);
        if rng.chance(biome.plants() * crowd * crowd) {
            Tile::Plant(biome)
        } else {
            Tile::Ground(biome)
        }
    }

    /// The whole world at once, with its roads wide enough to be seen from up there.
    fn paint_map(&self) -> Image {
        let side = SIZE / MAP_STEP;
        let rows = (0..side).rev();
        let tiles = rows.flat_map(|y| (0..side).map(move |x| IVec2::new(x, y) * MAP_STEP));
        let mut dots = Vec::new();
        for at in tiles {
            let near_road = |within| self.plan.road_at(at, within);
            let color = if self.plan.town_at(at).is_some() {
                rgb(0xf4dfb4)
            } else if self
                .ruins
                .iter()
                .any(|ruin| (*ruin - at).abs().max_element() < 5)
            {
                rgb(0x9a6ee0)
            } else if near_road(4).is_some_and(|(_, road)| road.main) {
                rgb(0xe0c48f)
            } else if near_road(2).is_some() {
                rgb(0xb99f74)
            } else {
                match self.wild_tile(at) {
                    Tile::Plant(biome) => biome.plant_color().lerp(biome.color(), 0.4),
                    tile => tile.color(),
                }
            };
            dots.extend(color_bytes(color));
        }
        image(side as u32, dots)
    }

    /// The pixels of one tile, in the picture of its chunk.
    fn paint(&self, dots: &mut [u8], index: usize, at: IVec2, tile: Tile) {
        let seed = self.plan.seed();
        let mut rng = SeededRng::for_coords(seed, at.x, at.y, GRAIN);
        let under = match tile {
            Tile::Plant(biome) => biome.color(),
            tile => tile.color(),
        };
        let soft = match tile {
            Tile::Ground(_) | Tile::Plant(_) => 0.9 + 0.2 * noise(seed, at, 13, SHADE),
            Tile::Street => 0.95 + 0.08 * rng.unit_f32(),
            _ => 1.0,
        };
        let grain = match tile {
            Tile::Sea { .. } => 0.03,
            Tile::Roof { .. } => 0.05,
            _ => 0.09,
        };
        // Off the middle of its tile, or a forest would stand in rows.
        let root = Vec2::new(rng.between(-1.3, 1.3), rng.between(-1.3, 1.3));
        let size = rng.between(2.0, 3.6);

        let chunk = CHUNK as usize;
        let (left, row) = (index % chunk * DOTS, (chunk - index / chunk) * DOTS - 1);
        for y in 0..DOTS {
            for x in 0..DOTS {
                let mut color = under * soft * (1.0 + grain * (rng.unit_f32() - 0.5));
                let from_middle = Vec2::new(x as f32, y as f32) - (DOTS as f32 - 1.0) / 2.0;
                match tile {
                    Tile::Plant(biome) if from_middle.distance(root) < size => {
                        // Lit from the top left.
                        let light = (from_middle - root).dot(Vec2::new(-0.05, 0.05));
                        color = biome.plant_color() * (1.0 + light + 0.12 * (rng.unit_f32() - 0.5));
                    }
                    Tile::Ground(Biome::Meadow) if rng.chance(0.006) => color = rgb(0xf0e6a8),
                    Tile::Ground(Biome::Heath) if rng.chance(0.05) => color = rgb(0xa98db5),
                    Tile::Sea { .. } if rng.chance(0.004) => color *= 1.25,
                    Tile::Roof { row, .. } if (y == 0 && row == 2) || y == 3 => color *= 0.85,
                    Tile::Hole if from_middle.length() > 3.6 => color = rgb(0x7a6248),
                    _ => {}
                }
                let start = ((row - y) * chunk * DOTS + left + x) * 4;
                dots[start..start + 4].copy_from_slice(&color_bytes(color));
            }
        }
    }
}

impl ChunkWorld for Land {
    type Chunk = (Tiles, Picture, Ruins);

    fn generate(&self, at: ChunkPos, grid: &ChunkGrid) -> Self::Chunk {
        let tiles: Vec<_> = grid.tiles(at).map(|tile| self.tile(tile)).collect();
        let side = CHUNK as usize * DOTS;
        let mut dots = vec![0; side * side * 4];
        for (index, (at, tile)) in grid.tiles(at).zip(&tiles).enumerate() {
            self.paint(&mut dots, index, at, *tile);
        }
        let ruins = self
            .ruins
            .iter()
            .copied()
            .filter(|ruin| grid.chunk_of(*ruin) == at);
        (
            Tiles(tiles),
            Picture(image(side as u32, dots)),
            Ruins(ruins.collect()),
        )
    }
}

const ROOFS: [u32; 4] = [0xb0604a, 0x8f4d48, 0x5f6f8c, 0xb58a4e];

impl Tile {
    fn color(self) -> Vec3 {
        match self {
            Self::Sea { depth } => rgb(0x4f8fa8).lerp(rgb(0x24425f), (depth / 26.0).min(1.0)),
            Self::Beach => rgb(0xd9c694),
            Self::Ground(biome) => biome.color(),
            Self::Plant(biome) => biome.plant_color(),
            Self::Road => rgb(0xb39b72),
            Self::Street => rgb(0xa59c8c),
            Self::Roof { color, row } => rgb(ROOFS[color]) * (0.7 + 0.12 * row as f32),
            Self::Hole => rgb(0x3b2f28),
        }
    }
}

impl Biome {
    fn color(self) -> Vec3 {
        match self {
            Self::Meadow => rgb(0x7ba05f),
            Self::Forest => rgb(0x567f54),
            Self::Heath => rgb(0x84856f),
            Self::Desert => rgb(0xcfae74),
            Self::Snow => rgb(0xcfd9e0),
        }
    }

    fn plant_color(self) -> Vec3 {
        match self {
            Self::Meadow => rgb(0x5b8549),
            Self::Forest => rgb(0x35593f),
            Self::Heath => rgb(0x85668f),
            Self::Desert => rgb(0x7c8a4e),
            Self::Snow => rgb(0x4e6f68),
        }
    }

    /// How much of the ground plants cover.
    fn plants(self) -> f32 {
        match self {
            Self::Meadow => 0.04,
            Self::Forest => 0.3,
            Self::Heath => 0.14,
            Self::Desert => 0.02,
            Self::Snow => 0.08,
        }
    }
}

fn rgb(hex: u32) -> Vec3 {
    let [_, r, g, b] = hex.to_be_bytes();
    Vec3::new(r.into(), g.into(), b.into()) / 255.0
}

fn color_bytes(color: Vec3) -> [u8; 4] {
    let [r, g, b] = (color * 255.0).to_array().map(|part| part as u8);
    [r, g, b, 255]
}

fn image(side: u32, dots: Vec<u8>) -> Image {
    let size = Extent3d {
        width: side,
        height: side,
        ..default()
    };
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut image = Image::new(
        size,
        TextureDimension::D2,
        dots,
        format,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    image
}

/// From 0 to 1, changing softly over this many tiles.
fn noise(seed: u64, at: IVec2, width: i32, salt: u64) -> f32 {
    let cell = at.div_euclid(IVec2::splat(width));
    let within = at.rem_euclid(IVec2::splat(width)).as_vec2() / width as f32;
    let within = within * within * (3.0 - 2.0 * within);
    let corner =
        |x, y| SeededRng::for_coords(seed ^ width as u64, cell.x + x, cell.y + y, salt).unit_f32();
    let below = corner(0, 0).lerp(corner(1, 0), within.x);
    let above = corner(0, 1).lerp(corner(1, 1), within.x);
    below.lerp(above, within.y)
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    world: Res<CurrentWorld<Land>>,
    mut player: Single<(&mut Transform, &mut ChunkLoader), With<Player>>,
    of_world: Query<Entity, Or<(With<Map>, With<MapTask>, With<TownLabel>)>>,
    mut dug: ResMut<Dug>,
    mut zoom: ResMut<Zoom>,
) {
    let (transform, loader) = &mut *player;
    if keys.just_pressed(KeyCode::KeyM) {
        zoom.to = 1.0 - zoom.to;
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        loader.radius = loader.radius.saturating_sub(1);
    }
    if keys.just_pressed(KeyCode::KeyE) {
        loader.radius = (loader.radius + 1).min(12);
    }
    if keys.just_pressed(KeyCode::KeyN) {
        for entity in &of_world {
            commands.entity(entity).despawn();
        }
        dug.0.clear();
        enter_world(world.plan.seed() + 1, commands, transform);
    }
}

fn walk(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    zoom: Res<Zoom>,
    mut player: Single<&mut Transform, With<Player>>,
) {
    let axis = |more, less| f32::from(i8::from(keys.pressed(more)) - i8::from(keys.pressed(less)));
    let direction = Vec2::new(
        axis(KeyCode::KeyD, KeyCode::KeyA),
        axis(KeyCode::KeyW, KeyCode::KeyS),
    );
    let run = if keys.pressed(KeyCode::ShiftLeft) {
        4.0
    } else {
        1.0
    };
    let speed = 14.0 * TILE * run * (1.0 + 9.0 * zoom.now);
    player.translation += (direction.normalize_or_zero() * speed * time.delta_secs()).extend(0.0);
}

fn dig(
    keys: Res<ButtonInput<KeyCode>>,
    world: Res<CurrentWorld<Land>>,
    grid: Res<ChunkGrid>,
    chunks: Res<Chunks>,
    player: Single<&Transform, With<Player>>,
    mut loaded: Query<(&mut Tiles, &Sprite)>,
    mut images: ResMut<Assets<Image>>,
    mut dug: ResMut<Dug>,
) {
    if !keys.pressed(KeyCode::Space) {
        return;
    }
    let at = grid.tile_at(player.translation);
    let (chunk, index) = (grid.chunk_of(at), grid.index_of(at));
    // Its chunk may still be on its way.
    let Some((mut tiles, sprite)) = chunks
        .get(chunk)
        .and_then(|chunk| loaded.get_mut(chunk).ok())
    else {
        return;
    };
    if matches!(
        tiles.0[index],
        Tile::Sea { .. } | Tile::Roof { .. } | Tile::Hole
    ) {
        return;
    }
    tiles.0[index] = Tile::Hole;
    dug.0.entry(chunk).or_default().insert(index);
    if let Some(mut image) = images.get_mut(&sprite.image)
        && let Some(dots) = &mut image.data
    {
        world.paint(dots, index, at, Tile::Hole);
    }
}

/// A chunk comes back as it was made at first. This changes what the player had changed.
fn dig_again(
    world: Res<CurrentWorld<Land>>,
    grid: Res<ChunkGrid>,
    dug: Res<Dug>,
    mut arrived: Query<(&ChunkPos, &mut Tiles, &mut Picture), Added<Picture>>,
) {
    for (chunk, mut tiles, mut picture) in &mut arrived {
        for &index in dug.0.get(chunk).into_iter().flatten() {
            tiles.0[index] = Tile::Hole;
            let at = grid.tiles(*chunk).nth(index);
            if let (Some(at), Some(dots)) = (at, &mut picture.0.data) {
                world.paint(dots, index, at, Tile::Hole);
            }
        }
    }
}

fn show_chunks(
    mut commands: Commands,
    grid: Res<ChunkGrid>,
    mut images: ResMut<Assets<Image>>,
    mut arrived: Query<(Entity, &ChunkPos, &mut Picture, &Ruins), Added<Picture>>,
) {
    for (entity, at, mut picture, ruins) in &mut arrived {
        let image = images.add(core::mem::take(&mut picture.0));
        commands.entity(entity).remove::<Picture>().insert((
            Sprite {
                image,
                custom_size: Some(Vec2::splat(CHUNK as f32 * TILE)),
                color: Color::WHITE.with_alpha(0.0),
                ..default()
            },
            Anchor::BOTTOM_LEFT,
        ));
        // They are the chunk's children, so they come and go with it.
        for ruin in &ruins.0 {
            let middle = grid.center(*ruin) - grid.corner(grid.first_tile(*at));
            commands.entity(entity).with_child((
                Sprite::from_color(palette::MAGIC, Vec2::splat(12.0)),
                Transform::from_translation(middle + Vec3::Z * 1.1)
                    .with_rotation(Quat::from_rotation_z(0.785)),
            ));
            let mut rng = SeededRng::for_coords(0, ruin.x, ruin.y, RUINS);
            for step in (0..12).filter(|_| rng.chance(0.75)) {
                let away = Vec2::from_angle(step as f32 * core::f32::consts::TAU / 12.0) * 42.0;
                let stone = Color::hsl(225.0, 0.08, 0.55 - 0.06 * (step % 3) as f32);
                commands.entity(entity).with_child((
                    Sprite::from_color(stone, Vec2::splat(15.0)),
                    Transform::from_translation(middle + away.extend(1.0)),
                ));
            }
        }
    }
}

fn fade_in(time: Res<Time>, mut chunks: Query<&mut Sprite, With<Tiles>>) {
    for mut sprite in &mut chunks {
        let alpha = sprite.color.alpha();
        if alpha < 1.0 {
            sprite
                .color
                .set_alpha((alpha + 4.0 * time.delta_secs()).min(1.0));
        }
    }
}

fn show_map(
    mut commands: Commands,
    mut tasks: Query<(Entity, &mut MapTask)>,
    mut images: ResMut<Assets<Image>>,
) {
    for (entity, mut task) in &mut tasks {
        if let Some(map) = check_ready(&mut task.0) {
            commands.entity(entity).remove::<MapTask>().insert((
                Map,
                Sprite {
                    image: images.add(map),
                    custom_size: Some(Vec2::splat(SIZE as f32 * TILE)),
                    ..default()
                },
                Anchor::BOTTOM_LEFT,
                Transform::from_xyz(0.0, 0.0, -1.0),
            ));
        }
    }
}

/// Moves the camera, and draws a line around the chunks that are wanted.
fn look(
    time: Res<Time>,
    grid: Res<ChunkGrid>,
    mut zoom: ResMut<Zoom>,
    mut gizmos: Gizmos,
    player: Single<(&mut Transform, &ChunkLoader), With<Player>>,
    mut camera: Single<(&mut Transform, &mut Projection), (With<Camera2d>, Without<Player>)>,
    mut map: Query<&mut Sprite, With<Map>>,
    mut labels: Query<
        (&mut Transform, &mut Visibility),
        (With<TownLabel>, Without<Player>, Without<Camera2d>),
    >,
) {
    let step = 1.6 * time.delta_secs();
    zoom.now += (zoom.to - zoom.now).clamp(-step, step);
    let eased = zoom.now * zoom.now * (3.0 - 2.0 * zoom.now);
    let scale = MAP_ZOOM.powf(eased);

    let (mut player, loader) = player.into_inner();
    let (camera, projection) = &mut *camera;
    // Beside the help, not under it.
    let middle = Vec2::splat(SIZE as f32 * TILE / 2.0) - Vec2::X * 270.0 * MAP_ZOOM;
    let looks_at = player
        .translation
        .xy()
        .lerp(middle, (scale - 1.0) / (MAP_ZOOM - 1.0));
    camera.translation = looks_at.extend(camera.translation.z);
    if let Projection::Orthographic(projection) = &mut **projection {
        projection.scale = scale;
    }

    player.scale = Vec3::splat((0.6 * scale).max(1.0));
    for mut map in &mut map {
        map.color.set_alpha(eased);
    }
    for (mut transform, mut visibility) in &mut labels {
        transform.scale = Vec3::splat(scale);
        *visibility = if zoom.now > 0.8 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    let side = CHUNK as f32 * TILE;
    let chunk = grid.chunk_at(player.translation);
    let middle = (Vec2::new(chunk.x as f32, chunk.y as f32) + 0.5) * side;
    let loaded = Vec2::splat((2.0 * f32::from(loader.radius) + 1.0) * side);
    gizmos.rect_2d(middle, loaded, palette::ACCENT);
}

fn read_out(
    world: Res<CurrentWorld<Land>>,
    grid: Res<ChunkGrid>,
    chunks: Res<Chunks>,
    loaded: Query<(), With<Tiles>>,
    player: Single<(&Transform, &ChunkLoader), With<Player>>,
    mut readout: ResMut<Readout>,
) {
    let at = grid.tile_at(player.0.translation);
    let place = match (world.town_name(at), world.wild_tile(at)) {
        (Some(name), _) => name,
        (_, Tile::Ground(biome) | Tile::Plant(biome)) => format!("{biome:?}"),
        (_, Tile::Beach) => "The beach".into(),
        _ => "The sea".into(),
    };
    readout.0 = format!(
        "World {}: {place}, tile {}, {}\n{} chunks around you, radius {}{}",
        world.plan.seed(),
        at.x,
        at.y,
        loaded.iter().count(),
        player.1.radius,
        if chunks.all_loaded() { "" } else { ", loading" },
    );
}
