using System;
using System.Collections.Generic;
using System.Threading.Tasks;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Features.ProceduralGeneration.Nodes;
using Ouranos.Foundry.Features.ProceduralGeneration.Nodes.Blueprints;
using Ouranos.Foundry.Features.ProceduralGeneration.Nodes.Generation;
using Ouranos.Foundry.Features.ProceduralGeneration.Resources;
using Ouranos.Foundry.Features.ProceduralGeneration.Types;
using Ouranos.Foundry.Tests.Features.ProceduralGeneration.Resources;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.ProceduralGeneration.Nodes;

[TestSuite]
[RequireGodotRuntime]
public class WorldGeneratorTests
{
    private static readonly TimeSpan WaitTimeout = TimeSpan.FromSeconds(10);

    private static ProceduralGenerationConfig MakeConfig(ChunkConfig chunkConfig)
    {
        return new()
        {
            ChunkConfig = chunkConfig,
            NamingConfig = new NamingConfig(),
            GenerationConfig = new GenerationConfig(),
            BiomeDefinitions = [BiomeDefinition.Default],
            CitySizeDefinitions = [CitySizeDefinition.Default],
            PoiTypeDefinitions = [PoiTypeDefinition.Default],
            RoadTypeDefinitions = [RoadTypeDefinition.Default],
        };
    }

    private static (Node root, WorldGenerator generator, ChunkManager manager) CreateGenerator(
        ChunkConfig chunkConfig,
        Vector2 playerPosition,
        BlueprintPipeline? blueprintPipeline = null,
        GenerationPipeline? generationPipeline = null,
        int maxConcurrentChunkJobs = 4
    )
    {
        var root = new Node();
        var player = new Node2D { Position = playerPosition };
        var manager = new ChunkManager().With(ChunkManager.PropertyName.Player, player);
        var generator = new WorldGenerator()
            .With(WorldGenerator.PropertyName.Config, MakeConfig(chunkConfig))
            .With(WorldGenerator.PropertyName.ChunkManager, manager)
            .With(WorldGenerator.PropertyName.MaxConcurrentChunkJobs, maxConcurrentChunkJobs);
        root.AddChild(player);
        root.AddChild(manager);
        root.AddChild(generator);

        if (blueprintPipeline is not null)
        {
            generator.With(WorldGenerator.PropertyName.BlueprintPipeline, blueprintPipeline);
            root.AddChild(blueprintPipeline);
        }

        if (generationPipeline is not null)
        {
            generator.With(WorldGenerator.PropertyName.GenerationPipeline, generationPipeline);
            root.AddChild(generationPipeline);
            // The tree isn't running, so cache the passes the way _Ready would.
            generationPipeline._Ready();
        }

        return (root, generator, manager);
    }

    private static GenerationPipeline MakeGenerationPipeline(params GenerationPass[] passes)
    {
        var pipeline = new GenerationPipeline();
        foreach (var pass in passes)
        {
            pipeline.AddChild(pass);
        }

        return pipeline;
    }

    private static BlueprintPipeline MakeRealBlueprintPipeline()
    {
        var pipeline = new BlueprintPipeline();
        pipeline.AddPass<RegionBlueprintPass>();
        pipeline.AddPass<CityBlueprintPass>();
        pipeline.AddPass<RoadBlueprintPass>();
        return pipeline;
    }

    [TestCase]
    public async Task Ready_WithChunkSizeTiles32_UsesItEverywhere()
    {
        // Arrange
        var chunkConfig = new ChunkConfig
        {
            ChunkSizeTiles = 32,
            TilePixelSize = 2,
            ViewDistance = 0,
        };
        // 64 px per chunk: x -1 is chunk -1, y 130 is chunk 2.
        var (root, generator, manager) = CreateGenerator(chunkConfig, new Vector2(-1, 130));
        var requested = new List<Vector2I>();
        void OnRequested(Vector2I coords)
        {
            requested.Add(coords);
        }

        manager.RequestChunkGeneration += OnRequested;

        // Act
        generator._Ready();
        var city = new City(Guid.NewGuid(), "Test", new(40, 70), "town", Guid.Empty, [], [], 5);
        generator.WorldState.Cities.Add(city);
        generator.WorldState.RebuildSpatialIndex();

        manager._Process(0);
        // Not ToSignal: its continuation runs inside the emit, and freeing the emitter there errors.
        await TestWait.Until(() => generator.IsChunkReady(new Vector2I(-1, 2)));

        // Assert
        generator.WorldState.ChunkSizeTiles.ShouldBe(32);
        generator.WorldState.ChunkToCityIds.Keys.ShouldBe(new List<Vector2I> { new(1, 2) });
        requested.ShouldBe(new List<Vector2I> { new(-1, 2) });

        var chunk = generator.GetChunk(new Vector2I(-1, 2)).ShouldNotBeNull();
        chunk.Descriptor.ChunkSizeTiles.ShouldBe(32);
        chunk.TerrainData.Length.ShouldBe(32 * 32);

        manager.RequestChunkGeneration -= OnRequested;
        root.Free();
    }

    [TestCase]
    public async Task UnloadChunk_WhileGenerating_DiscardsTheChunk()
    {
        // Arrange
        var gate = new GatedTestPass();
        var after = new GatedTestPass();
        after.Release.Set();
        var (root, generator, manager) = CreateGenerator(
            new ChunkConfig { ViewDistance = 0 },
            Vector2.Zero,
            generationPipeline: MakeGenerationPipeline(gate, after),
            maxConcurrentChunkJobs: 1
        );
        var generated = new List<Vector2I>();
        var failures = new List<string>();
        void OnGenerated(Vector2I coords, ChunkData chunk)
        {
            generated.Add(coords);
        }

        void OnFailed(Vector2I coords, string error)
        {
            failures.Add(error);
        }

        generator.ChunkGenerated += OnGenerated;
        generator.GenerationFailed += OnFailed;
        generator._Ready();

        // Act
        manager._Process(0);
        gate.Entered.Wait(WaitTimeout).ShouldBeTrue();
        generator.UnloadChunk(Vector2I.Zero);
        gate.Release.Set();

        // With one job slot, chunk (1, 0) only starts once the unloaded job has finished.
        manager.Player!.Position = new Vector2(16, 0);
        manager._Process(0);
        await TestWait.Until(() => generated.Count > 0);

        // Assert
        generated.ShouldBe(new List<Vector2I> { new(1, 0) });
        generator.IsChunkReady(Vector2I.Zero).ShouldBeFalse();
        failures.ShouldBeEmpty();
        after.EnteredCount.ShouldBe(1);

        generator.ChunkGenerated -= OnGenerated;
        generator.GenerationFailed -= OnFailed;
        root.Free();
    }

    [TestCase]
    public async Task MaxConcurrentChunkJobs_WhenOne_RunsOneJobAtATime()
    {
        // Arrange
        var gate = new GatedTestPass();
        var (root, generator, manager) = CreateGenerator(
            new ChunkConfig { ViewDistance = 1 },
            Vector2.Zero,
            generationPipeline: MakeGenerationPipeline(gate),
            maxConcurrentChunkJobs: 1
        );
        var generated = new List<Vector2I>();
        void OnGenerated(Vector2I coords, ChunkData chunk)
        {
            generated.Add(coords);
        }

        generator.ChunkGenerated += OnGenerated;
        generator._Ready();

        // Act
        manager._Process(0);
        gate.Entered.Wait(WaitTimeout).ShouldBeTrue();
        var enteredWhileGated = gate.EnteredCount;
        gate.Release.Set();
        await TestWait.Until(() => generated.Count == 9);

        // Assert
        enteredWhileGated.ShouldBe(1);
        gate.EnteredCount.ShouldBe(9);
        gate.MaxConcurrentRuns.ShouldBe(1);

        generator.ChunkGenerated -= OnGenerated;
        root.Free();
    }

    [TestCase]
    public async Task ResetBlueprint_ThenGenerateBlueprint_RegeneratesSameCountsAndChunks()
    {
        // Arrange
        var chunkConfig = new ChunkConfig { ViewDistance = 0 };
        var (root, generator, manager) = CreateGenerator(
            chunkConfig,
            Vector2.Zero,
            blueprintPipeline: MakeRealBlueprintPipeline()
        );
        var generated = new List<Vector2I>();
        var unloaded = new List<Vector2I>();
        void OnGenerated(Vector2I coords, ChunkData chunk)
        {
            generated.Add(coords);
        }

        void OnUnloaded(Vector2I coords)
        {
            unloaded.Add(coords);
        }

        generator.ChunkGenerated += OnGenerated;
        generator.ChunkUnloaded += OnUnloaded;
        generator._Ready();
        var world = generator.WorldState;
        var counts = (world.Regions.Count, world.Cities.Count, world.Roads.Count);
        manager._Process(0);
        await TestWait.Until(() => generated.Count == 1);

        // Act
        generator.ResetBlueprint();
        var resetState = (generator.IsBlueprintGenerated, generator.WorldState.Cities.Count);
        var regenerated = generator.GenerateBlueprint();
        var newWorld = generator.WorldState;
        manager._Process(0);
        await TestWait.Until(() => generated.Count == 2);

        // Assert
        counts.Item2.ShouldBeGreaterThan(0);
        unloaded.ShouldBe(new List<Vector2I> { Vector2I.Zero });
        resetState.ShouldBe((false, 0));
        regenerated.ShouldBeTrue();
        newWorld.ShouldNotBeSameAs(world);
        (newWorld.Regions.Count, newWorld.Cities.Count, newWorld.Roads.Count).ShouldBe(counts);
        newWorld.CityById.Count.ShouldBe(counts.Item2);
        generated.ShouldBe(new List<Vector2I> { Vector2I.Zero, Vector2I.Zero });

        generator.ChunkGenerated -= OnGenerated;
        generator.ChunkUnloaded -= OnUnloaded;
        root.Free();
    }

    [TestCase]
    public void ResetBlueprint_WithAWorldStateSubclass_KeepsItsTypeAndExportsAndStartsEmpty()
    {
        // Arrange
        var (root, generator, _) = CreateGenerator(
            new ChunkConfig(),
            Vector2.Zero,
            blueprintPipeline: MakeRealBlueprintPipeline()
        );
        generator.With(
            WorldGenerator.PropertyName.WorldState,
            new TaggedWorldState
            {
                Seed = 42,
                Size = 600,
                Tag = "custom",
            }
        );
        generator.GenerateBlueprint().ShouldBeTrue();
        var oldWorld = generator.WorldState;
        var cityCount = oldWorld.Cities.Count;

        // Act
        generator.ResetBlueprint();
        var reset = generator.WorldState;
        var regenerated = generator.GenerateBlueprint();

        // Assert
        cityCount.ShouldBeGreaterThan(0);
        reset.ShouldNotBeSameAs(oldWorld);
        var tagged = reset.ShouldBeOfType<TaggedWorldState>();
        (tagged.Seed, tagged.Size, tagged.Tag).ShouldBe((42ul, 600, "custom"));
        reset.Cities.ShouldNotBeSameAs(oldWorld.Cities);
        oldWorld.Cities.Count.ShouldBe(cityCount);
        regenerated.ShouldBeTrue();
        generator.WorldState.ShouldBeSameAs(reset);
        reset.Cities.Count.ShouldBe(cityCount);

        root.Free();
    }

    [TestCase]
    public void ResetBlueprint_WithAWorldStateSubclass_StartsWithAnEmptyBlueprint()
    {
        // Arrange
        var (root, generator, _) = CreateGenerator(
            new ChunkConfig(),
            Vector2.Zero,
            blueprintPipeline: MakeRealBlueprintPipeline()
        );
        generator.With(WorldGenerator.PropertyName.WorldState, new TaggedWorldState());
        generator.GenerateBlueprint().ShouldBeTrue();

        // Act
        generator.ResetBlueprint();

        // Assert
        var reset = generator.WorldState;
        reset.IsBlueprintGenerated.ShouldBeFalse();
        (reset.Regions.Count, reset.Cities.Count, reset.Roads.Count).ShouldBe((0, 0, 0));
        (reset.CityById.Count, reset.RoadById.Count).ShouldBe((0, 0));
        (reset.ChunkToCityIds.Count, reset.ChunkToRoadIds.Count).ShouldBe((0, 0));

        root.Free();
    }

    [TestCase]
    public async Task ResetBlueprint_WhileAChunkIsGenerating_LeavesItsWorldUntouchedAndDropsIt()
    {
        // Arrange
        var gate = new GatedTestPass();
        var (root, generator, manager) = CreateGenerator(
            new ChunkConfig { ViewDistance = 0 },
            Vector2.Zero,
            blueprintPipeline: MakeRealBlueprintPipeline(),
            generationPipeline: MakeGenerationPipeline(gate),
            maxConcurrentChunkJobs: 1
        );
        var generated = new List<Vector2I>();
        void OnGenerated(Vector2I coords, ChunkData chunk)
        {
            generated.Add(coords);
        }

        generator.ChunkGenerated += OnGenerated;
        generator._Ready();
        var oldWorld = generator.WorldState;
        var oldCityCount = oldWorld.Cities.Count;
        manager._Process(0);
        gate.Entered.Wait(WaitTimeout).ShouldBeTrue();

        // Act
        generator.ResetBlueprint();
        generator.GenerateBlueprint();
        manager._Process(0);
        gate.Release.Set();
        // With one job slot, the second job starts only once the first has been handled.
        await TestWait.Until(() => generated.Count > 0);

        // Assert
        oldCityCount.ShouldBeGreaterThan(0);
        gate.Runs.Count.ShouldBe(2);
        gate.Runs[0].ShouldBe((oldWorld, oldCityCount, oldCityCount));
        oldWorld.Cities.Count.ShouldBe(oldCityCount);
        generator.WorldState.ShouldNotBeSameAs(oldWorld);
        gate.Runs[1].World.ShouldBeSameAs(generator.WorldState);
        generated.ShouldBe(new List<Vector2I> { Vector2I.Zero });

        generator.ChunkGenerated -= OnGenerated;
        root.Free();
    }

    [TestCase]
    public void GenerateBlueprint_WhenAPassThrows_StopsAndReportsFailure()
    {
        // Arrange
        var counting = new CountingBlueprintPass();
        var pipeline = new BlueprintPipeline();
        pipeline.AddPass(new ThrowingBlueprintPass());
        pipeline.AddPass(counting);
        var (root, generator, _) = CreateGenerator(
            new ChunkConfig(),
            Vector2.Zero,
            blueprintPipeline: pipeline
        );
        var failures = new List<(string PassName, string Error)>();
        var generatedCount = 0;
        void OnFailed(string passName, string error)
        {
            failures.Add((passName, error));
        }

        void OnGenerated()
        {
            generatedCount++;
        }

        generator.BlueprintFailed += OnFailed;
        generator.BlueprintGenerated += OnGenerated;

        // Act
        var result = generator.GenerateBlueprint();

        // Assert
        result.ShouldBeFalse();
        failures.ShouldBe([(nameof(ThrowingBlueprintPass), ThrowingBlueprintPass.Message)]);
        generatedCount.ShouldBe(0);
        counting.RunCount.ShouldBe(0);
        generator.IsBlueprintGenerated.ShouldBeFalse();

        generator.BlueprintFailed -= OnFailed;
        generator.BlueprintGenerated -= OnGenerated;
        root.Free();
    }

    [TestCase]
    public void GenerateBlueprint_WhenPassesAreMisordered_ReturnsFalseWithoutThrowing()
    {
        // Arrange
        var pipeline = new BlueprintPipeline();
        pipeline.AddPass<CityBlueprintPass>();
        pipeline.AddPass<RegionBlueprintPass>();
        var (root, generator, _) = CreateGenerator(
            new ChunkConfig(),
            Vector2.Zero,
            blueprintPipeline: pipeline
        );
        var passFailures = new List<string>();
        var blueprintFailures = new List<string>();
        void OnPassFailed(string passName, string error)
        {
            passFailures.Add(error);
        }

        void OnBlueprintFailed(string passName, string error)
        {
            blueprintFailures.Add(error);
        }

        pipeline.PassFailed += OnPassFailed;
        generator.BlueprintFailed += OnBlueprintFailed;

        // Act
        var result = Should.NotThrow(() => generator.GenerateBlueprint());

        // Assert
        result.ShouldBeFalse();
        passFailures.Count.ShouldBe(1);
        passFailures[0].ShouldContain("CityBlueprintPass requires RegionBlueprintPass");
        blueprintFailures.ShouldBe(passFailures);
        generator.WorldState.Regions.ShouldBeEmpty();

        pipeline.PassFailed -= OnPassFailed;
        generator.BlueprintFailed -= OnBlueprintFailed;
        root.Free();
    }

    [TestCase]
    public void GenerateBlueprint_WhenConfigIsMissing_ReportsFailure()
    {
        // Arrange
        var generator = new WorldGenerator();
        var failures = new List<string>();
        void OnFailed(string passName, string error)
        {
            failures.Add(passName);
        }

        generator.BlueprintFailed += OnFailed;

        // Act
        var result = generator.GenerateBlueprint();

        // Assert
        result.ShouldBeFalse();
        failures.ShouldBe([nameof(WorldGenerator)]);
        generator.IsBlueprintGenerated.ShouldBeFalse();

        generator.BlueprintFailed -= OnFailed;
        generator.Free();
    }

    [TestCase]
    public void GenerateBlueprint_WhenConfigIsInvalid_RunsNoPassAndReportsEveryMessage()
    {
        // Arrange
        var counting = new CountingBlueprintPass();
        var pipeline = new BlueprintPipeline();
        pipeline.AddPass(counting);
        var (root, generator, _) = CreateGenerator(
            new ChunkConfig { ChunkSizeTiles = 0 },
            Vector2.Zero,
            blueprintPipeline: pipeline
        );
        generator.Config!.GenerationConfig!.RegionCount = 0;
        generator.WorldState.Size = -5;
        var failures = new List<(string PassName, string Error)>();
        void OnFailed(string passName, string error)
        {
            failures.Add((passName, error));
        }

        generator.BlueprintFailed += OnFailed;

        // Act
        var result = generator.GenerateBlueprint();

        // Assert
        string[] expected =
        [
            "ChunkConfig.ChunkSizeTiles (0) must be at least 1.",
            "GenerationConfig.RegionCount (0) must be at least 1.",
            "WorldState.Size (-5) must be at least 1.",
        ];
        result.ShouldBeFalse();
        generator.Validate().ShouldBe(expected);
        failures.ShouldBe([(nameof(WorldGenerator), string.Join("\n", expected))]);
        counting.RunCount.ShouldBe(0);
        generator.IsBlueprintGenerated.ShouldBeFalse();

        generator.BlueprintFailed -= OnFailed;
        root.Free();
    }

    [TestCase]
    public async Task ChunkGeneration_WhenAPassMissesItsDependency_FailsWithoutGenerating()
    {
        // Arrange
        var first = new GatedTestPass();
        first.Release.Set();
        var (root, generator, manager) = CreateGenerator(
            new ChunkConfig { ViewDistance = 0 },
            Vector2.Zero,
            generationPipeline: MakeGenerationPipeline(first, new CityGenerationPass())
        );
        var generated = new List<Vector2I>();
        var failures = new List<string>();
        void OnGenerated(Vector2I coords, ChunkData chunk)
        {
            generated.Add(coords);
        }

        void OnFailed(Vector2I coords, string error)
        {
            failures.Add(error);
        }

        generator.ChunkGenerated += OnGenerated;
        generator.GenerationFailed += OnFailed;
        generator._Ready();

        // Act
        manager._Process(0);
        await TestWait.Until(() => failures.Count > 0);

        // Assert
        failures.Count.ShouldBe(1);
        failures[0].ShouldStartWith($"{nameof(GenerationPipeline)}: ");
        failures[0].ShouldContain("CityGenerationPass requires TerrainGenerationPass");
        generated.ShouldBeEmpty();
        generator.IsChunkReady(Vector2I.Zero).ShouldBeFalse();
        first.EnteredCount.ShouldBe(0);

        generator.ChunkGenerated -= OnGenerated;
        generator.GenerationFailed -= OnFailed;
        root.Free();
    }

    [TestCase]
    public async Task ChunkGenerated_WithCityPois_ListsExactlyThePoisInsideTheChunk()
    {
        // Arrange: no generation passes, so the list doesn't depend on any pass.
        var (root, generator, manager) = CreateGenerator(
            new ChunkConfig { ViewDistance = 0 },
            Vector2.Zero
        );
        generator._Ready();
        var cityId = Guid.NewGuid();
        PointOfInterest[] inside =
        [
            MakePoi(cityId, 0, 0),
            MakePoi(cityId, 15, 15),
            MakePoi(cityId, 7, 3),
        ];
        PointOfInterest[] outside =
        [
            MakePoi(cityId, 16, 0),
            MakePoi(cityId, -1, 5),
            MakePoi(cityId, 4, 16),
        ];
        var city = new City(
            cityId,
            "Test",
            new(8, 8),
            "town",
            Guid.Empty,
            [.. inside, .. outside],
            [],
            10
        );
        generator.WorldState.Cities.Add(city);
        generator.WorldState.RebuildLookups();
        generator.WorldState.RebuildSpatialIndex();

        // Act
        manager._Process(0);
        await TestWait.Until(() => generator.IsChunkReady(Vector2I.Zero));

        // Assert
        var chunk = generator.GetChunk(Vector2I.Zero).ShouldNotBeNull();
        chunk.PointsOfInterest.ShouldBe(inside, ignoreOrder: true);

        root.Free();
    }

    private static PointOfInterest MakePoi(Guid cityId, int x, int y)
    {
        return new PointOfInterest(Guid.NewGuid(), $"poi {x},{y}", "default", new(x, y), cityId);
    }

    [TestCase]
    public async Task ChunkGeneration_WhenAPassThrows_ReportsThePassNameAndMessage()
    {
        // Arrange
        var (root, generator, manager) = CreateGenerator(
            new ChunkConfig { ViewDistance = 0 },
            Vector2.Zero,
            generationPipeline: MakeGenerationPipeline(new ThrowingGenerationPass())
        );
        var failures = new List<string>();
        void OnFailed(Vector2I coords, string error)
        {
            failures.Add(error);
        }

        generator.GenerationFailed += OnFailed;
        generator._Ready();

        // Act
        manager._Process(0);
        await TestWait.Until(() => failures.Count > 0);

        // Assert
        failures.ShouldBe([$"{nameof(ThrowingGenerationPass)}: {ThrowingGenerationPass.Message}"]);

        generator.GenerationFailed -= OnFailed;
        root.Free();
    }

    [TestCase]
    public async Task UnloadChunk_ThenRegenerate_KeepsTheEditedTiles()
    {
        // Arrange
        var (root, generator, manager) = CreateGenerator(
            new ChunkConfig { ViewDistance = 0 },
            Vector2.Zero
        );
        generator._Ready();
        manager._Process(0);
        await TestWait.Until(() => generator.IsChunkReady(Vector2I.Zero));
        generator.GetChunk(Vector2I.Zero)!.SetTile(3, 2, 42);

        // Act
        generator.UnloadChunk(Vector2I.Zero);
        manager.ResetTracking();
        manager._Process(0);
        await TestWait.Until(() => generator.IsChunkReady(Vector2I.Zero));

        // Assert
        var chunk = generator.GetChunk(Vector2I.Zero).ShouldNotBeNull();
        chunk.GetTile(3, 2).ShouldBe(42);
        chunk.EditedTiles.ShouldBe(new Dictionary<int, int> { [2 * 16 + 3] = 42 });

        root.Free();
    }

    [TestCase]
    public async Task Load_IntoAnotherGenerator_RestoresTheBlueprintAndEditedTiles()
    {
        // Arrange: edit a loaded chunk and a chunk that is unloaded by save time.
        var (sourceRoot, source, sourceManager) = CreateGenerator(
            new ChunkConfig { ViewDistance = 0 },
            Vector2.Zero,
            blueprintPipeline: MakeRealBlueprintPipeline()
        );
        source.WorldState.Seed = 1234;
        source._Ready();
        sourceManager._Process(0);
        await TestWait.Until(() => source.IsChunkReady(Vector2I.Zero));
        source.GetChunk(Vector2I.Zero)!.SetTile(1, 1, 7);
        source.UnloadChunk(Vector2I.Zero);
        sourceManager.ResetTracking();
        ((Node2D)sourceManager.Player!).Position = new Vector2(20, 0);
        sourceManager._Process(0);
        await TestWait.Until(() => source.IsChunkReady(new Vector2I(1, 0)));
        source.GetChunk(new Vector2I(1, 0))!.SetTile(0, 15, 9);
        var saved = source.Save();
        var expected = BlueprintDeterminismTests.Describe(source.WorldState);

        var (root, generator, manager) = CreateGenerator(
            new ChunkConfig { ViewDistance = 0 },
            Vector2.Zero,
            blueprintPipeline: MakeRealBlueprintPipeline()
        );
        generator.WorldState.Seed = 99;
        generator._Ready();
        var regenerated = 0;
        void OnBlueprintGenerated()
        {
            regenerated++;
        }

        generator.BlueprintGenerated += OnBlueprintGenerated;

        // Act
        generator.Load(saved);
        manager._Process(0);
        await TestWait.Until(() => generator.IsChunkReady(Vector2I.Zero));
        var originTile = generator.GetChunk(Vector2I.Zero)!.GetTile(1, 1);
        ((Node2D)manager.Player!).Position = new Vector2(20, 0);
        manager._Process(0);
        await TestWait.Until(() => generator.IsChunkReady(new Vector2I(1, 0)));

        // Assert
        regenerated.ShouldBe(1);
        generator.IsBlueprintGenerated.ShouldBeTrue();
        generator.WorldState.Seed.ShouldBe(1234UL);
        BlueprintDeterminismTests.Describe(generator.WorldState).ShouldBe(expected);
        generator.WorldState.CityById.Count.ShouldBe(generator.WorldState.Cities.Count);
        originTile.ShouldBe(7);
        generator.GetChunk(new Vector2I(1, 0))!.GetTile(0, 15).ShouldBe(9);
        ToJson(generator.Save()).ShouldBe(ToJson(saved));

        generator.BlueprintGenerated -= OnBlueprintGenerated;
        sourceRoot.Free();
        root.Free();
    }

    private static string ToJson(Godot.Collections.Dictionary<string, Variant> data)
    {
        return Json.Stringify(Json.FromNative(data));
    }

    [TestCase]
    public void Load_WithAMalformedBlueprint_ReportsFailureAndThrows()
    {
        // Arrange
        var (root, generator, _) = CreateGenerator(new ChunkConfig(), Vector2.Zero);
        generator._Ready();
        var data = generator.Save();
        data["blueprint"] = new Godot.Collections.Dictionary<string, Variant> { ["seed"] = 1 };
        var failures = new List<string>();
        void OnFailed(string passName, string error)
        {
            failures.Add(passName);
        }

        generator.BlueprintFailed += OnFailed;

        // Act
        var load = () => generator.Load(data);

        // Assert
        load.ShouldThrow<InvalidOperationException>();
        failures.ShouldBe([nameof(WorldGenerator)]);
        generator.IsBlueprintGenerated.ShouldBeFalse();

        generator.BlueprintFailed -= OnFailed;
        root.Free();
    }

    [TestCase]
    public void Load_WithUntypedDictionaries_LoadsTheBlueprint()
    {
        // Arrange: a migration may rebuild entries as untyped dictionaries.
        var (sourceRoot, source, _) = CreateGenerator(
            new ChunkConfig(),
            Vector2.Zero,
            blueprintPipeline: MakeRealBlueprintPipeline()
        );
        source._Ready();
        var saved = source.Save();
        var untypedBlueprint = new Godot.Collections.Dictionary();
        foreach (var (key, value) in saved["blueprint"].AsGodotDictionary())
        {
            untypedBlueprint[key] = value;
        }

        saved["blueprint"] = untypedBlueprint;
        var expected = BlueprintDeterminismTests.Describe(source.WorldState);
        var (root, generator, _) = CreateGenerator(new ChunkConfig(), Vector2.Zero);
        generator._Ready();

        // Act
        generator.Load(saved);

        // Assert
        BlueprintDeterminismTests.Describe(generator.WorldState).ShouldBe(expected);

        sourceRoot.Free();
        root.Free();
    }

    // ---- Reloading the scene and leaving the tree ----

    private static Node AddToTree(Node root)
    {
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(root);
        return root;
    }

    [TestCase]
    public async Task Ready_WhenTheSceneIsReloaded_GeneratesAWorldOfItsOwn()
    {
        // Arrange: a scene's sub-resources are cached, so both instances export one WorldState.
        var shared = new WorldState { Seed = 7, Size = 200 };
        var config = new ChunkConfig { ViewDistance = 0 };
        var (oldRoot, old, _) = CreateGenerator(config, Vector2.Zero, MakeRealBlueprintPipeline());
        old.With(WorldGenerator.PropertyName.WorldState, shared);
        AddToTree(oldRoot);
        var (root, generator, _) = CreateGenerator(
            config,
            Vector2.Zero,
            MakeRealBlueprintPipeline()
        );
        generator.With(WorldGenerator.PropertyName.WorldState, shared);

        // Act
        AddToTree(root);
        await TestWait.Until(() => generator.IsChunkReady(Vector2I.Zero));

        // Assert
        generator.Definitions.ShouldNotBeNull();
        generator.WorldState.ShouldNotBeSameAs(old.WorldState);
        generator.WorldState.Seed.ShouldBe(7ul);
        generator.WorldState.Regions.Count.ShouldBe(old.WorldState.Regions.Count);

        oldRoot.Free();
        root.Free();
    }

    [TestCase]
    public async Task EnterTree_AfterLeavingIt_StreamsChunksAgain()
    {
        // Arrange
        var (root, generator, manager) = CreateGenerator(
            new ChunkConfig { ViewDistance = 0 },
            Vector2.Zero
        );
        AddToTree(root);
        await TestWait.Until(() => generator.IsChunkReady(Vector2I.Zero));

        // Act
        root.GetParent().RemoveChild(root);
        AddToTree(root);
        manager.Player!.Position = new Vector2(16 * 5, 0);
        await TestWait.Until(() => generator.IsChunkReady(new Vector2I(5, 0)));

        // Assert
        generator.IsChunkReady(Vector2I.Zero).ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public async Task EnterTree_WhenLeavingCancelledAChunk_GeneratesItAgain()
    {
        // Arrange
        var gate = new GatedTestPass();
        var (root, generator, _) = CreateGenerator(
            new ChunkConfig { ViewDistance = 0 },
            Vector2.Zero,
            generationPipeline: MakeGenerationPipeline(gate)
        );
        AddToTree(root);
        await TestWait.Until(() => gate.Entered.IsSet);

        // Act
        root.GetParent().RemoveChild(root);
        gate.Release.Set();
        AddToTree(root);
        await TestWait.Until(() => generator.IsChunkReady(Vector2I.Zero));

        // Assert
        gate.EnteredCount.ShouldBe(2);

        root.Free();
    }

    [TestCase]
    public void ChunkManagerProcess_WhenThePlayerWasFreed_RequestsNothing()
    {
        // Arrange
        var (root, _, manager) = CreateGenerator(new ChunkConfig(), Vector2.Zero);
        var requests = 0;
        manager.RequestChunkGeneration += _ => requests++;
        manager.Player!.Free();

        // Act
        manager._Process(0);

        // Assert
        requests.ShouldBe(0);

        root.Free();
    }
}
