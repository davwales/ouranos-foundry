use core::cmp::Reverse;
use core::iter::once;

use glam::IVec2;
use ouranos_rng::{Draw, SeededRng};

use crate::index::Index;
#[cfg(feature = "serde")]
use crate::rules::is_length;
use crate::{BadRules, BiomeRules, WorldRules};

// Changing one of these changes every world.
/// How often to look for a place before there is taken to be none.
const ATTEMPTS: u32 = 100;
const REGIONS: u64 = 1;
const TOWNS: u64 = 2;
const ROADS: u64 = 3;

/// Where everything is in a world: regions, towns, and the roads that connect them.
///
/// The same seed and rules give the same plan on every machine. Regions, towns and roads name each
/// other by their position in [`regions`](Self::regions), [`towns`](Self::towns) and
/// [`roads`](Self::roads).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        try_from = "Saved<B>",
        bound(deserialize = "B: serde::Deserialize<'de>")
    )
)]
pub struct WorldPlan<B> {
    seed: u64,
    size: i32,
    regions: Vec<Region<B>>,
    towns: Vec<Town>,
    roads: Vec<Road>,
    #[cfg_attr(feature = "serde", serde(skip))]
    index: Index,
}

/// Everything that is nearer to this centre than to any other.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Region<B> {
    /// The tile it lies around.
    pub center: IVec2,
    /// What it is like there.
    pub biome: B,
}

/// A round place of its own in a region. No two towns touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Town {
    /// The tile in its middle.
    pub at: IVec2,
    /// How far it reaches from there. 0 is a single tile.
    pub radius: i32,
    /// The region its middle is in.
    pub region: usize,
}

/// A road from the middle of one town to the middle of another.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Road {
    /// The town it starts in.
    pub from: usize,
    /// The town it ends in.
    pub to: usize,
    /// Whether it joins two regions, by their largest towns.
    pub main: bool,
    /// Its bends, the middle of both towns included. It is straight in between.
    pub path: Vec<IVec2>,
}

impl<B: Clone> WorldPlan<B> {
    /// Plans a world. Where there is no room for another region or town, there will be fewer.
    ///
    /// # Errors
    ///
    /// When the rules make no sense.
    pub fn new(seed: u64, rules: &WorldRules<B>) -> Result<Self, BadRules> {
        rules.check()?;
        let regions = place_regions(rules, &mut SeededRng::new(seed, REGIONS));
        let towns = place_towns(rules, &regions, &mut SeededRng::new(seed, TOWNS));
        let roads = lay_roads(rules, &towns, &mut SeededRng::new(seed, ROADS));
        let named = |region: &Region<&BiomeRules<B>>| Region {
            center: region.center,
            biome: region.biome.biome.clone(),
        };
        let regions: Vec<_> = regions.iter().map(named).collect();
        Ok(Self {
            index: Index::new(rules.size, &regions, &towns, &roads),
            seed,
            size: rules.size,
            regions,
            towns,
            roads,
        })
    }
}

impl<B> WorldPlan<B> {
    /// What it was planned from. Use it for the random numbers of everything else in the world.
    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// How many tiles each side of the world has. They count from 0.
    #[must_use]
    pub fn size(&self) -> i32 {
        self.size
    }

    /// Every region, at least one.
    #[must_use]
    pub fn regions(&self) -> &[Region<B>] {
        &self.regions
    }

    /// Every town, region by region.
    #[must_use]
    pub fn towns(&self) -> &[Town] {
        &self.towns
    }

    /// Every road, main roads first. Together they lead from every town to every other.
    #[must_use]
    pub fn roads(&self) -> &[Road] {
        &self.roads
    }

    /// The region a tile is in, and its position in [`regions`](Self::regions). `None` outside the
    /// world.
    #[must_use]
    pub fn region_at(&self, tile: IVec2) -> Option<(usize, &Region<B>)> {
        let regions = self.index.cell(tile)?.regions.iter();
        let regions = regions.filter_map(|&i| Some((i, self.regions.get(i)?)));
        regions.min_by_key(|(_, region)| distance_squared(region.center, tile))
    }

    /// What it is like at a tile. `None` outside the world.
    #[must_use]
    pub fn biome_at(&self, tile: IVec2) -> Option<&B> {
        self.region_at(tile).map(|(_, region)| &region.biome)
    }

    /// The town a tile is in, and its position in [`towns`](Self::towns).
    #[must_use]
    pub fn town_at(&self, tile: IVec2) -> Option<(usize, &Town)> {
        let towns = self.index.cell(tile)?.towns.iter();
        let mut towns = towns.filter_map(|&i| Some((i, self.towns.get(i)?)));
        towns.find(|(_, town)| distance_squared(town.at, tile) <= squared(town.radius))
    }

    /// The road at most this many tiles away, and its position in [`roads`](Self::roads). With 0
    /// a road is one tile wide, with 1 three. Of several it is a main road, then the first.
    /// `None` outside the world.
    #[must_use]
    pub fn road_at(&self, tile: IVec2, within: u32) -> Option<(usize, &Road)> {
        self.index.cell(tile)?;
        let around = IVec2::splat(i32::try_from(within).unwrap_or(i32::MAX).saturating_add(1));
        let (low, high) = (tile.saturating_sub(around), tile.saturating_add(around));
        let cells = self.index.cells(low, high);
        let stretches = cells.flat_map(|cell| &cell.stretches);
        let near = stretches.filter(|stretch| stretch.is_near(tile, within));
        let road = near.map(|stretch| stretch.road).min()?;
        Some((road, self.roads.get(road)?))
    }
}

/// Regions, each with the rules of its biome.
fn place_regions<'a, B>(
    rules: &'a WorldRules<B>,
    rng: &mut SeededRng,
) -> Vec<Region<&'a BiomeRules<B>>> {
    let edge = rules.size / 10;
    let (low, high) = (IVec2::splat(edge), IVec2::splat(rules.size - 1 - edge));
    let apart = squared(rules.region_distance);

    let mut regions: Vec<Region<_>> = Vec::new();
    for _ in 0..rules.regions {
        let is_far = |at: IVec2, other: &Region<_>| distance_squared(other.center, at) >= apart;
        let is_free = |at: &IVec2| regions.iter().all(|other| is_far(*at, other));
        let center = find_place(rng, low, high, is_free);
        let biome = rng.pick_weighted(rules.biomes.iter().map(|biome| biome.weight));
        let biome = biome.and_then(|i| rules.biomes.get(i));
        let (Some(center), Some(biome)) = (center, biome) else {
            break;
        };
        regions.push(Region { center, biome });
    }
    regions
}

fn place_towns<B>(
    rules: &WorldRules<B>,
    regions: &[Region<&BiomeRules<B>>],
    rng: &mut SeededRng,
) -> Vec<Town> {
    let mut towns: Vec<Town> = Vec::new();
    for (region, Region { center, biome }) in regions.iter().enumerate() {
        // Few of its tiles are farther away than the next centre.
        let others = regions.iter().filter(|other| other.center != *center);
        let away = others.map(|other| (other.center - center).abs().max_element());
        let reach = away.min().unwrap_or(rules.size);

        for _ in 0..rng.int(biome.towns.clone()) {
            let radius = rng.pick_weighted(rules.town_radii.iter().map(|(_, weight)| *weight));
            let radius = radius.and_then(|i| rules.town_radii.get(i));
            let radius = radius.map_or(0, |(radius, _)| *radius);
            let low = (center - reach).max(IVec2::splat(radius));
            let high = (center + reach).min(IVec2::splat(rules.size - 1 - radius));
            let is_far = |at: IVec2, other: &Town| {
                let apart = other.radius + radius + rules.town_distance;
                distance_squared(other.at, at) > squared(apart)
            };
            let is_free = |at: &IVec2| {
                let regions = regions.iter().enumerate();
                let nearest = regions.min_by_key(|(_, r)| distance_squared(r.center, *at));
                nearest.is_some_and(|(nearest, _)| nearest == region)
                    && towns.iter().all(|other| is_far(*at, other))
            };
            let Some(at) = find_place(rng, low, high, is_free) else {
                break;
            };
            towns.push(Town { at, radius, region });
        }
    }
    towns
}

fn lay_roads<B>(rules: &WorldRules<B>, towns: &[Town], rng: &mut SeededRng) -> Vec<Road> {
    let numbered: Vec<_> = towns.iter().copied().enumerate().collect();
    let regions = || numbered.chunk_by(|(_, a), (_, b)| a.region == b.region);
    let size = |(i, town): &&Numbered| (town.radius, Reverse(*i));
    let largest = regions().filter_map(|towns| towns.iter().max_by_key(size));
    let largest: Vec<_> = largest.copied().collect();

    let mut roads = Vec::new();
    for (towns, main) in once((largest.as_slice(), true)).chain(regions().map(|t| (t, false))) {
        for ((from, start), (to, end)) in spanning_tree(towns) {
            let path = bend(rules, start.at, end.at, rng);
            roads.push(Road {
                from,
                to,
                main,
                path,
            });
        }
    }
    roads
}

type Numbered = (usize, Town);

/// The shortest connections that join all of the towns, found with Prim's algorithm.
fn spanning_tree(towns: &[Numbered]) -> Vec<(Numbered, Numbered)> {
    let Some((first, rest)) = towns.split_first() else {
        return Vec::new();
    };
    let connect = |from: Numbered, to: Numbered| (distance_squared(from.1.at, to.1.at), from, to);
    // The numbers decide a tie, or the order of the search would.
    let rank = |(length, from, to): &(i64, Numbered, Numbered)| (*length, from.0, to.0);

    let mut shortest: Vec<_> = rest.iter().map(|town| connect(*first, *town)).collect();
    let mut tree = Vec::new();
    while let Some((next, _)) = shortest.iter().enumerate().min_by_key(|(_, c)| rank(c)) {
        let (_, from, to) = shortest.swap_remove(next);
        tree.push((from, to));
        for connection in &mut shortest {
            let other = connect(to, connection.2);
            if rank(&other) < rank(connection) {
                *connection = other;
            }
        }
    }
    tree
}

fn bend<B>(rules: &WorldRules<B>, from: IVec2, to: IVec2, rng: &mut SeededRng) -> Vec<IVec2> {
    let along = (to - from).as_i64vec2();
    let length = along.length_squared().unsigned_abs().isqrt() as i64;
    let stretches = length / i64::from(rules.road_bend_every);
    let stray = -rules.road_stray..=rules.road_stray;

    let mut path = vec![from];
    for bend in 1..stretches {
        let straight = from + (along * bend / stretches).as_ivec2();
        let strayed = straight + IVec2::new(rng.int(stray.clone()), rng.int(stray.clone()));
        path.push(strayed.clamp(IVec2::ZERO, IVec2::splat(rules.size - 1)));
    }
    path.push(to);
    path
}

/// A random tile between the two corners, both included, if one turns out to be free.
fn find_place(
    rng: &mut SeededRng,
    low: IVec2,
    high: IVec2,
    is_free: impl Fn(&IVec2) -> bool,
) -> Option<IVec2> {
    if low.cmpgt(high).any() {
        return None;
    }
    (0..ATTEMPTS)
        .map(|_| IVec2::new(rng.int(low.x..=high.x), rng.int(low.y..=high.y)))
        .find(is_free)
}

fn distance_squared(a: IVec2, b: IVec2) -> i64 {
    a.as_i64vec2().distance_squared(b.as_i64vec2())
}

fn squared(length: i32) -> i64 {
    i64::from(length).pow(2)
}

/// What is read from a file, before anything trusts it.
#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
struct Saved<B> {
    seed: u64,
    size: i32,
    regions: Vec<Region<B>>,
    towns: Vec<Town>,
    roads: Vec<Road>,
}

#[cfg(feature = "serde")]
impl<B> TryFrom<Saved<B>> for WorldPlan<B> {
    type Error = &'static str;

    fn try_from(saved: Saved<B>) -> Result<Self, Self::Error> {
        let Saved {
            seed,
            size,
            regions,
            towns,
            roads,
        } = saved;
        let is_inside = |at: &IVec2| (0..size).contains(&at.x) && (0..size).contains(&at.y);
        let is_town = |town: &Town| {
            is_inside(&town.at) && is_length(town.radius, 0) && town.region < regions.len()
        };
        let is_road = |road: &Road| {
            let ends = [towns.get(road.from), towns.get(road.to)].map(|town| town.map(|t| &t.at));
            ends == [road.path.first(), road.path.last()] && road.path.iter().all(is_inside)
        };

        if !is_length(size, 1) || regions.is_empty() {
            return Err("the plan has no size or no regions");
        }
        if !regions.iter().all(|region| is_inside(&region.center)) {
            return Err("the plan has a region outside the world");
        }
        if !towns.iter().all(is_town) || !roads.iter().all(is_road) {
            return Err("the plan has a town or a road that leads nowhere");
        }
        Ok(Self {
            index: Index::new(size, &regions, &towns, &roads),
            seed,
            size,
            regions,
            towns,
            roads,
        })
    }
}
