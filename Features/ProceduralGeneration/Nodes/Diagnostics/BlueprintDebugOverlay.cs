#nullable enable

using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.ProceduralGeneration.Resources;

namespace Ouranos.Foundry.Features.ProceduralGeneration.Nodes.Diagnostics;

/// <summary>
/// Debug overlay for visualizing the procedural world blueprint.
/// Add DebugDrawer children (CityDrawer, RoadDrawer, StainedGlassRegionDrawer, etc.)
/// to compose the visualization layers.
/// <para>
/// Registers debug toggles: <c>procgen_overlay</c> shows or hides the whole overlay, and
/// <c>procgen_&lt;layer&gt;</c> each drawer child present when it enters the tree, named
/// after the drawer node (<c>CityDrawer</c> → <c>procgen_city</c>).
/// </para>
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class BlueprintDebugOverlay : Node2D
{
    [Export]
    public WorldGenerator? Generator { get; private set; }

    private WorldState? _cachedWorldState;
    private bool _cachedIsGenerated;
    private bool _dirty = true;
    private readonly HashSet<DebugDrawer> _hiddenDrawers = [];

    public void MarkDirty()
    {
        _dirty = true;
    }

    public override void _EnterTree()
    {
        DebugCommands.RegisterToggle(
            this,
            "procgen_overlay",
            "Show or hide the procedural generation debug overlay.",
            visible => Visible = visible,
            Visible
        );

        foreach (var drawer in GetChildren().OfType<DebugDrawer>())
        {
            var layer = drawer.Name.ToString();
            layer = layer.EndsWith("Drawer") ? layer[..^"Drawer".Length] : layer;
            DebugCommands.RegisterToggle(
                this,
                $"procgen_{layer.ToSnakeCase()}",
                $"Show or hide the {drawer.Name} layer.",
                visible => SetDrawerVisible(drawer, visible),
                !_hiddenDrawers.Contains(drawer)
            );
        }
    }

    public override void _Process(double delta)
    {
        if (Generator is null)
        {
            return;
        }

        var current = Generator.WorldState;
        if (
            current != _cachedWorldState
            || current.IsBlueprintGenerated != _cachedIsGenerated
            || _dirty
        )
        {
            _cachedWorldState = current;
            _cachedIsGenerated = current.IsBlueprintGenerated;
            _dirty = false;
            foreach (var drawer in GetChildren().OfType<DebugDrawer>())
            {
                drawer.OnWorldStateChanged(current);
            }

            QueueRedraw();
        }
    }

    public override void _Draw()
    {
        if (Generator is null || !Generator.IsBlueprintGenerated)
        {
            return;
        }

        var world = Generator.WorldState;
        foreach (var drawer in GetChildren().OfType<DebugDrawer>())
        {
            if (!_hiddenDrawers.Contains(drawer))
            {
                drawer.Draw(this, world, Generator.Definitions);
            }
        }
    }

    private void SetDrawerVisible(DebugDrawer drawer, bool visible)
    {
        var changed = visible ? _hiddenDrawers.Remove(drawer) : _hiddenDrawers.Add(drawer);
        if (changed)
        {
            QueueRedraw();
        }
    }
}
