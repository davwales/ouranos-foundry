#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Camera.Nodes;

/// <summary>
/// Keeps its parent <c>Camera3D</c>'s position inside a box. It runs after the other nodes
/// that move the camera each frame, such as a <see cref="CameraFollow3D"/>.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class CameraBounds3D : Node
{
    /// <summary>
    /// The box the camera's position stays in, in global space. Give an axis that shouldn't
    /// be limited a large size. A box with no volume limits nothing.
    /// </summary>
    [Export]
    public Aabb Bounds { get; private set; }

    public CameraBounds3D()
    {
        // After the nodes that move the camera, whatever their order in the scene.
        ProcessPriority = 100;
    }

    public override void _Process(double delta)
    {
        if (GetParent() is Camera3D camera && Bounds.HasVolume())
        {
            camera.GlobalPosition = camera.GlobalPosition.Clamp(Bounds.Position, Bounds.End);
        }
    }

    public void SetBounds(Aabb bounds)
    {
        Bounds = bounds;
    }
}
