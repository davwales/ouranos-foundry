#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Camera.Nodes;

/// <summary>
/// Keeps its parent <c>Camera2D</c> inside a level by setting the camera's limits, from the
/// used area of a <c>TileMapLayer</c> or from a rectangle.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class CameraBounds2D : Node
{
    /// <summary>The level: the camera stays inside the area its tiles cover.</summary>
    [Export]
    public TileMapLayer? TileMap { get; private set; }

    /// <summary>
    /// The bounds in global pixels, used when <c>TileMap</c> is unset. With neither, the
    /// camera's limits are left as they are.
    /// </summary>
    [Export]
    public Rect2 Bounds { get; private set; }

    public override void _Ready()
    {
        Apply();
    }

    public void SetTileMap(TileMapLayer? tileMap)
    {
        TileMap = tileMap;
        Apply();
    }

    public void SetBounds(Rect2 bounds)
    {
        Bounds = bounds;
        Apply();
    }

    /// <summary>
    /// Sets the camera's limits again. Call it after the tile map's tiles change or it moves.
    /// </summary>
    public void Apply()
    {
        if (GetParent() is not Camera2D camera)
        {
            GD.PushError($"CameraBounds2D: {GetPath()} must be the child of a Camera2D.");
            return;
        }

        var bounds = IsInstanceValid(TileMap) ? GetTileMapBounds(TileMap) : Bounds;
        if (!bounds.HasArea())
        {
            // Nothing to keep to yet: a level may hand over its tile map or bounds later.
            return;
        }

        camera.LimitLeft = Mathf.RoundToInt(bounds.Position.X);
        camera.LimitTop = Mathf.RoundToInt(bounds.Position.Y);
        camera.LimitRight = Mathf.RoundToInt(bounds.End.X);
        camera.LimitBottom = Mathf.RoundToInt(bounds.End.Y);
    }

    // The used cells' outer edges, in global pixels.
    private static Rect2 GetTileMapBounds(TileMapLayer tileMap)
    {
        var used = tileMap.GetUsedRect();
        if (!used.HasArea() || tileMap.TileSet is null)
        {
            return new Rect2();
        }

        var halfTile = (Vector2)tileMap.TileSet.TileSize / 2f;
        var first = tileMap.MapToLocal(used.Position);
        var last = tileMap.MapToLocal(used.End - Vector2I.One);
        var local = new Rect2(first, Vector2.Zero).Expand(last);
        local = local.GrowIndividual(halfTile.X, halfTile.Y, halfTile.X, halfTile.Y);
        return tileMap.GlobalTransform * local;
    }
}
