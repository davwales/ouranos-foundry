#nullable enable

using System;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.ProceduralGeneration.Resources;
using Ouranos.Foundry.Features.ProceduralGeneration.Types;
using Ouranos.Foundry.Features.ProceduralGeneration.Utils;

namespace Ouranos.Foundry.Features.ProceduralGeneration.Nodes;

[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class BlueprintPipeline : Node
{
    [Signal]
    public delegate void PassStartedEventHandler(string passName);

    [Signal]
    public delegate void PassCompletedEventHandler(string passName);

    [Signal]
    public delegate void PassFailedEventHandler(string passName, string error);

    private PassSequence<BlueprintPass> _passes = new([]);

    public override void _Ready()
    {
        CachePasses();
    }

    private void CachePasses()
    {
        _passes = new([.. GetChildren().OfType<BlueprintPass>()]);
    }

    /// <summary>
    /// Adds a pass to the pipeline as a child node and updates the cache.
    /// </summary>
    public void AddPass(BlueprintPass pass)
    {
        AddChild(pass);
        CachePasses();
    }

    /// <summary>
    /// Creates and adds a pass of type T to the pipeline.
    /// </summary>
    public void AddPass<T>()
        where T : BlueprintPass, new()
    {
        AddPass(new T());
    }

    /// <summary>
    /// Runs the passes in child order and rebuilds <paramref name="world"/>'s lookups and
    /// spatial index after each one, so a pass sees what the passes before it added and
    /// chunk generation sees the whole blueprint. Stops at the first failure (a dependency
    /// violation or a pass that throws), emits <c>PassFailed</c> with the exception's
    /// message and returns the failing pass and the exception. Returns null on success.
    /// </summary>
    public (string PassName, Exception Error)? RunPasses(
        ProceduralGenerationConfig config,
        GenerationDefinitions definitions,
        WorldState world,
        LogLevel logLevel = LogLevel.Basic
    )
    {
        var failure = _passes.Run(nameof(BlueprintPipeline), pass =>
        {
            var passName = pass.GetType().Name;
            EmitSignal(SignalName.PassStarted, passName);
            var rng = new SeededRng(world.Seed, pass.RngSalt);
            pass.RunPass(
                new GenerationContext(config, definitions, world, rng, logLevel, GD.Print)
            );
            world.RebuildLookups();
            world.RebuildSpatialIndex();
            EmitSignal(SignalName.PassCompleted, passName);
        });

        if (failure is { } f)
        {
            EmitSignal(SignalName.PassFailed, f.PassName, f.Error.Message);
        }

        return failure;
    }
}
