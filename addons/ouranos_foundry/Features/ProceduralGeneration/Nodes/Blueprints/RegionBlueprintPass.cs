#nullable enable

using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Core.Utils;
using Ouranos.Foundry.Features.ProceduralGeneration.Resources;
using Ouranos.Foundry.Features.ProceduralGeneration.Types;

namespace Ouranos.Foundry.Features.ProceduralGeneration.Nodes.Blueprints;

/// <summary>
/// Partitions the world into regions using Voronoi-like partitioning based on
/// seeded random points. Assigns biomes and names to each region.
/// Must be the first blueprint pass - other passes rely on region data.
/// </summary>
[GlobalClass]
public partial class RegionBlueprintPass : BlueprintPass
{
    public override ulong RngSalt => 1000;

    public override void RunPass(GenerationContext ctx)
    {
        var (definitions, worldState, rng) = (ctx.Definitions, ctx.World, ctx.Rng);
        var naming = definitions.Naming;
        var genConfig = definitions.Generation;

        var worldSize = worldState.Size;
        var regionCenters = GenerateRegionCenters(rng, worldSize, genConfig);

        for (var i = 0; i < regionCenters.Count; i++)
        {
            var center = regionCenters[i];
            var biomeDef = rng.NextElement(definitions.Biomes);
            var name = GenerateName(rng, naming);

            var region = new Region(
                Id: StableId.Create(worldState.Seed, "region", (ulong)i),
                Name: name,
                Center: center,
                BiomeId: biomeDef.Id,
                CityIds: [],
                RoadIds: []
            );

            worldState.Regions.Add(region);
        }

        ctx.Log($"Placed {worldState.Regions.Count} regions.");
    }

    private static List<Vector2I> GenerateRegionCenters(
        SeededRng rng,
        int worldSize,
        GenerationConfig config
    )
    {
        var margin = worldSize / 10;
        var centers = new List<Vector2I>();

        for (var i = 0; i < config.RegionCount; i++)
        {
            centers.Add(FindCenter());
        }

        return centers;

        Vector2I FindCenter()
        {
            for (var attempt = 0; attempt < config.MaxPlacementAttempts; attempt++)
            {
                var candidate = NextCandidate();
                if (!TooClose(candidate))
                {
                    return candidate;
                }
            }

            // Out of attempts: place it wherever the next draw lands.
            return NextCandidate();
        }

        Vector2I NextCandidate()
        {
            var x = rng.Next(margin, worldSize - margin);
            var y = rng.Next(margin, worldSize - margin);
            return new Vector2I(x, y);
        }

        bool TooClose(Vector2I candidate)
        {
            return centers.Any(existing =>
                candidate.DistanceTo(existing) < config.MinRegionSeparation
            );
        }
    }

    private static string GenerateName(SeededRng rng, NamingConfig naming)
    {
        var prefix = rng.NextElement(naming.RegionPrefixes);
        var suffix = rng.NextElement(naming.RegionSuffixes);
        return $"{prefix} {suffix}";
    }
}
