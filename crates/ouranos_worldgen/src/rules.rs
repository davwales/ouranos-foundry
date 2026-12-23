use core::fmt;
use core::ops::RangeInclusive;
use std::error::Error;

/// Farther than this an `f32` position can't tell one tile from the next.
const FARTHEST: i32 = 1 << 24;

/// What a [`WorldPlan`](crate::WorldPlan) is made by. Everything but the biomes has a default.
/// Lengths are in tiles.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct WorldRules<B> {
    /// How long each side of the world is. Its tiles count from 0.
    pub size: i32,
    /// How many regions there are, if there is room for them all.
    pub regions: i32,
    /// The least distance between the centres of two regions.
    pub region_distance: i32,
    /// What a region can be.
    pub biomes: Vec<BiomeRules<B>>,
    /// The least number of tiles between the edges of two towns.
    pub town_distance: i32,
    /// The radius a town can have, each with how likely it is next to the others.
    pub town_radii: Vec<(i32, f32)>,
    /// How far a road goes before it may bend.
    pub road_bend_every: i32,
    /// How far, along X and along Y, a bend strays from the straight line.
    pub road_stray: i32,
}

impl<B> Default for WorldRules<B> {
    fn default() -> Self {
        Self {
            size: 1000,
            regions: 8,
            region_distance: 160,
            biomes: Vec::new(),
            town_distance: 24,
            town_radii: vec![(6, 3.0), (10, 2.0), (16, 1.0)],
            road_bend_every: 40,
            road_stray: 10,
        }
    }
}

/// How often a biome comes up, and how many towns it has.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BiomeRules<B> {
    /// The biome.
    pub biome: B,
    /// How likely it is next to the other biomes. 0 is never.
    pub weight: f32,
    /// How many towns a region of it has, if there is room for them all.
    pub towns: RangeInclusive<i32>,
}

impl<B> BiomeRules<B> {
    /// A biome as likely as any other, with 1 to 4 towns in each region.
    #[must_use]
    pub fn new(biome: B) -> Self {
        Self {
            biome,
            weight: 1.0,
            towns: 1..=4,
        }
    }
}

impl<B> WorldRules<B> {
    pub(crate) fn check(&self) -> Result<(), BadRules> {
        let lengths = [
            ("size", self.size, 1),
            ("regions", self.regions, 1),
            ("region_distance", self.region_distance, 0),
            ("town_distance", self.town_distance, 0),
            ("road_bend_every", self.road_bend_every, 1),
            ("road_stray", self.road_stray, 0),
        ];
        let radii = self
            .town_radii
            .iter()
            .map(|(length, _)| ("town_radii", *length, 0));
        for (rule, length, least) in lengths.into_iter().chain(radii) {
            if !is_length(length, least) {
                let problem = format!("is {length}, not from {least} to {FARTHEST}");
                return Err(BadRules { rule, problem });
            }
        }

        let biomes = self.biomes.iter().map(|biome| biome.weight).collect();
        let radii = self.town_radii.iter().map(|(_, weight)| *weight).collect();
        for (rule, weights) in [("biomes", biomes), ("town_radii", radii)] {
            let weights: Vec<f32> = weights;
            let has_bad = weights
                .iter()
                .any(|weight| *weight < 0.0 || !weight.is_finite());
            if has_bad || weights.iter().sum::<f32>() <= 0.0 {
                let problem = format!("can't be picked from by the weights {weights:?}");
                return Err(BadRules { rule, problem });
            }
        }

        let mut towns = self.biomes.iter().map(|biome| &biome.towns);
        if let Some(towns) = towns.find(|towns| towns.is_empty() || *towns.start() < 0) {
            let problem = format!("has one with {towns:?} towns");
            return Err(BadRules {
                rule: "biomes",
                problem,
            });
        }
        Ok(())
    }
}

pub(crate) fn is_length(length: i32, least: i32) -> bool {
    (least..=FARTHEST).contains(&length)
}

/// Why no world can be planned by some [`WorldRules`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadRules {
    /// The field that is wrong.
    pub rule: &'static str,
    /// What is wrong with it, to read after its name.
    pub problem: String,
}

impl fmt::Display for BadRules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.rule, self.problem)
    }
}

impl Error for BadRules {}
