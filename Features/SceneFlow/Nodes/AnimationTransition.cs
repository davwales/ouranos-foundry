#nullable enable

using System.Threading.Tasks;
using Godot;

namespace Ouranos.Foundry.Features.SceneFlow.Nodes;

/// <summary>
/// A transition made in the editor: plays <c>CoverAnimation</c> to hide the screen and
/// <c>RevealAnimation</c> to show it, on <c>Player</c> or, when that's unset, the first
/// <c>AnimationPlayer</c> below this node. Put the visuals (a <c>CanvasLayer</c> with a
/// wipe, an iris, a logo) next to the player, and leave them hidden at the end of the reveal.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class AnimationTransition : SceneTransition
{
    [Export]
    public AnimationPlayer? Player { get; private set; }

    [Export]
    public StringName CoverAnimation { get; private set; } = "cover";

    [Export]
    public StringName RevealAnimation { get; private set; } = "reveal";

    public override Task Cover()
    {
        return Play(CoverAnimation);
    }

    public override Task Reveal()
    {
        return Play(RevealAnimation);
    }

    private async Task Play(StringName animation)
    {
        Player ??= FindPlayer(this);
        if (Player is null || !Player.HasAnimation(animation))
        {
            GD.PushError(
                $"AnimationTransition '{Name}': no AnimationPlayer with an animation '{animation}'."
            );
            return;
        }

        Player.Play(animation);
        if (!Player.IsInsideTree())
        {
            return;
        }

        while (true)
        {
            var finished = await ToSignal(Player, AnimationMixer.SignalName.AnimationFinished);
            if (finished[0].AsStringName() == animation)
            {
                return;
            }
        }
    }

    private static AnimationPlayer? FindPlayer(Node node)
    {
        foreach (var child in node.GetChildren())
        {
            if (child is AnimationPlayer player)
            {
                return player;
            }

            if (FindPlayer(child) is { } nested)
            {
                return nested;
            }
        }

        return null;
    }
}
