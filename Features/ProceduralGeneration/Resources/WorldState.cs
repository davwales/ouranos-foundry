#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Utils;
using Ouranos.Foundry.Features.ProceduralGeneration.Types;
using Ouranos.Foundry.Features.ProceduralGeneration.Utils;

namespace Ouranos.Foundry.Features.ProceduralGeneration.Resources;

/// <summary>
/// The world blueprint. Blueprint passes fill it on the main thread; once
/// <c>IsBlueprintGenerated</c> is set it is never changed, so chunk passes may read it from
/// worker threads. <c>WorldGenerator</c> replaces the instance instead of clearing it.
/// </summary>
[GlobalClass]
public partial class WorldState : Resource
{
    [Export]
    public ulong Seed { get; set; }

    public bool IsBlueprintGenerated { get; set; }

    [Export]
    public int Size { get; set; } = 1000;

    /// <summary>
    /// Chunk size in tiles, used to bucket the spatial index. Set by WorldGenerator
    /// from <c>ChunkConfig.ChunkSizeTiles</c> before the blueprint passes run.
    /// </summary>
    public int ChunkSizeTiles { get; set; } = 16;

    /// <summary>
    /// Returns a message for each value generation can't start from. Empty when valid.
    /// </summary>
    public virtual IEnumerable<string> Validate()
    {
        string?[] messages = [ConfigValidation.AtLeast(nameof(WorldState), nameof(Size), Size, 1)];
        return messages.OfType<string>();
    }

    public List<Region> Regions { get; private set; } = [];

    public List<City> Cities { get; private set; } = [];

    public List<Road> Roads { get; private set; } = [];

    /// <summary>
    /// Spatial index mapping chunk coordinates to city IDs whose footprint overlaps that
    /// chunk. Built during blueprint generation and used by generation passes.
    /// </summary>
    public Dictionary<Vector2I, HashSet<Guid>> ChunkToCityIds { get; private set; } = [];

    // Each POI under the chunk holding its position, wherever its city is.
    private readonly Dictionary<Vector2I, List<PointOfInterest>> _chunkToPois = [];

    /// <summary>
    /// Spatial index mapping chunk coordinates to road IDs that overlap that chunk.
    /// Built during blueprint generation and used by generation passes.
    /// </summary>
    public Dictionary<Vector2I, HashSet<Guid>> ChunkToRoadIds { get; private set; } = [];

    /// <summary>
    /// Fast lookup from city ID to city data.
    /// </summary>
    public Dictionary<Guid, City> CityById { get; private set; } = [];

    /// <summary>
    /// Fast lookup from road ID to road data.
    /// </summary>
    public Dictionary<Guid, Road> RoadById { get; private set; } = [];

    /// <summary>
    /// Rebuilds lookup dictionaries after modifying Regions, Cities, or Roads lists.
    /// <c>BlueprintPipeline</c> calls it after each pass, so a pass only needs it to read
    /// its own additions through the lookups.
    /// </summary>
    public void RebuildLookups()
    {
        CityById.Clear();
        foreach (var city in Cities)
        {
            CityById[city.Id] = city;
        }

        RoadById.Clear();
        foreach (var road in Roads)
        {
            RoadById[road.Id] = road;
        }
    }

    /// <summary>
    /// Rebuilds the spatial index mapping chunk coordinates to overlapping entities.
    /// <c>BlueprintPipeline</c> calls it after each pass; call it yourself after changing
    /// cities, roads or POIs outside the pipeline.
    /// </summary>
    public void RebuildSpatialIndex()
    {
        ChunkToCityIds.Clear();
        ChunkToRoadIds.Clear();
        _chunkToPois.Clear();

        foreach (var city in Cities)
        {
            var radius = new Vector2I(city.Radius, city.Radius);
            var minChunk = ChunkMath.WorldToChunk(city.Position - radius, ChunkSizeTiles);
            var maxChunk = ChunkMath.WorldToChunk(city.Position + radius, ChunkSizeTiles);

            for (var x = minChunk.X; x <= maxChunk.X; x++)
            {
                for (var y = minChunk.Y; y <= maxChunk.Y; y++)
                {
                    var chunkCoord = new Vector2I(x, y);
                    if (!ChunkToCityIds.TryGetValue(chunkCoord, out var set))
                    {
                        set = [];
                        ChunkToCityIds[chunkCoord] = set;
                    }

                    set.Add(city.Id);
                }
            }

            foreach (var poi in city.PointsOfInterest)
            {
                var poiChunk = ChunkMath.WorldToChunk(poi.Position, ChunkSizeTiles);
                if (!_chunkToPois.TryGetValue(poiChunk, out var pois))
                {
                    pois = [];
                    _chunkToPois[poiChunk] = pois;
                }

                pois.Add(poi);
            }
        }

        foreach (var road in Roads)
        {
            for (var i = 0; i < road.PathPoints.Count - 1; i++)
            {
                var from = road.PathPoints[i];
                var to = road.PathPoints[i + 1];

                foreach (var point in Bresenham.GetPoints(from, to))
                {
                    var chunkCoord = ChunkMath.WorldToChunk(point, ChunkSizeTiles);
                    if (!ChunkToRoadIds.TryGetValue(chunkCoord, out var set))
                    {
                        set = [];
                        ChunkToRoadIds[chunkCoord] = set;
                    }

                    set.Add(road.Id);
                }
            }
        }
    }

    /// <summary>
    /// The blueprint as save data: <c>Seed</c>, <c>Size</c> and the regions, cities and
    /// roads. Lookups and spatial indexes are rebuilt on load, so they aren't saved. Override
    /// it, together with <c>LoadBlueprint</c>, to save what a subclass adds.
    /// </summary>
    public virtual Godot.Collections.Dictionary<string, Variant> SaveBlueprint()
    {
        return new()
        {
            ["seed"] = Seed,
            ["size"] = Size,
            ["regions"] = new Godot.Collections.Array(
                Regions.Select(r => (Variant)BlueprintSerialization.ToData(r))
            ),
            ["cities"] = new Godot.Collections.Array(
                Cities.Select(c => (Variant)BlueprintSerialization.ToData(c))
            ),
            ["roads"] = new Godot.Collections.Array(
                Roads.Select(r => (Variant)BlueprintSerialization.ToData(r))
            ),
        };
    }

    /// <summary>
    /// Fills this empty world from <c>SaveBlueprint</c> data and rebuilds its lookups and
    /// spatial index with the current <c>ChunkSizeTiles</c>. It doesn't set
    /// <c>IsBlueprintGenerated</c>; <c>WorldGenerator.Load</c> does. Throws when the data is
    /// malformed, or when the blueprint is already generated, since chunk jobs may be reading it.
    /// </summary>
    public virtual void LoadBlueprint(Godot.Collections.Dictionary<string, Variant> data)
    {
        if (IsBlueprintGenerated)
        {
            throw new InvalidOperationException(
                "Can't load into a generated blueprint. Load into a fresh WorldState."
            );
        }

        Seed = data["seed"].AsUInt64();
        Size = data["size"].AsInt32();
        Regions = [.. data["regions"].AsGodotArray().Select(BlueprintSerialization.ToRegion)];
        Cities = [.. data["cities"].AsGodotArray().Select(BlueprintSerialization.ToCity)];
        Roads = [.. data["roads"].AsGodotArray().Select(BlueprintSerialization.ToRoad)];
        RebuildLookups();
        RebuildSpatialIndex();
    }

    /// <summary>
    /// Returns all city IDs whose footprint overlaps the given chunk coordinate.
    /// </summary>
    public IReadOnlySet<Guid> GetCitiesInChunk(Vector2I chunkCoord)
    {
        return ChunkToCityIds.GetValueOrDefault(chunkCoord, []);
    }

    /// <summary>
    /// Returns the points of interest whose position lies inside the given chunk, even
    /// outside their city's footprint. Needs <c>RebuildSpatialIndex</c>.
    /// </summary>
    public IReadOnlyList<PointOfInterest> GetPointsOfInterestInChunk(Vector2I chunkCoord)
    {
        return _chunkToPois.GetValueOrDefault(chunkCoord) ?? [];
    }

    /// <summary>
    /// Returns all road IDs whose path overlaps the given chunk coordinate.
    /// </summary>
    public IReadOnlySet<Guid> GetRoadsInChunk(Vector2I chunkCoord)
    {
        return ChunkToRoadIds.GetValueOrDefault(chunkCoord, []);
    }

    /// <summary>
    /// Finds the region whose center is nearest to the given world position
    /// using Voronoi nearest-center partitioning (O(n) in region count).
    /// </summary>
    public Region? FindRegionAt(Vector2I position)
    {
        Region? nearest = null;
        var minDist = float.MaxValue;
        foreach (var region in Regions)
        {
            var dist = position.DistanceSquaredTo(region.Center);
            if (dist < minDist)
            {
                minDist = dist;
                nearest = region;
            }
        }
        return nearest;
    }
}
