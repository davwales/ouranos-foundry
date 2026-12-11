#nullable enable

using System.Collections.Generic;
using System.Linq;
using Godot;

namespace Ouranos.Foundry.Features.ProceduralGeneration.Types;

/// <summary>
/// The edited tiles (tile index to value) of chunks that aren't loaded, kept so they can be
/// applied again when a chunk regenerates, and the saved form of every chunk's edits.
/// </summary>
internal sealed class ChunkEditStore
{
    private const string CoordsKey = "coords";
    private const string TilesKey = "tiles";

    private readonly Dictionary<Vector2I, Dictionary<int, int>> _edits = [];

    /// <summary>Keeps a copy of an unloading chunk's edits. Does nothing when it has none.</summary>
    public void Keep(Vector2I coords, IReadOnlyDictionary<int, int> tiles)
    {
        if (tiles.Count > 0)
        {
            _edits[coords] = new(tiles);
        }
    }

    /// <summary>Hands over a chunk's edits and forgets them, or returns null when it has none.</summary>
    public Dictionary<int, int>? Take(Vector2I coords)
    {
        _edits.Remove(coords, out var tiles);
        return tiles;
    }

    public void Clear()
    {
        _edits.Clear();
    }

    /// <summary>
    /// One entry per chunk with edits, the kept ones and <paramref name="loaded"/> alike,
    /// sorted by coordinates so equal worlds save equally.
    /// </summary>
    public Godot.Collections.Array Save(
        IEnumerable<(Vector2I Coords, IReadOnlyDictionary<int, int> Tiles)> loaded
    )
    {
        var edits = loaded
            .Concat(
                _edits.Select(pair =>
                    (Coords: pair.Key, Tiles: (IReadOnlyDictionary<int, int>)pair.Value)
                )
            )
            .Where(edit => edit.Tiles.Count > 0)
            .OrderBy(edit => edit.Coords.X)
            .ThenBy(edit => edit.Coords.Y);

        var array = new Godot.Collections.Array();
        foreach (var (coords, tiles) in edits)
        {
            array.Add(
                new Godot.Collections.Dictionary<string, Variant>
                {
                    [CoordsKey] = coords,
                    [TilesKey] = tiles
                        .OrderBy(tile => tile.Key)
                        .SelectMany(tile => new[] { tile.Key, tile.Value })
                        .ToArray(),
                }
            );
        }

        return array;
    }

    /// <summary>Replaces the kept edits with what <c>Save</c> wrote. Throws on malformed data.</summary>
    public void Load(Godot.Collections.Array saved)
    {
        // Parse everything first, so malformed data leaves the store as it was.
        var edits = new Dictionary<Vector2I, Dictionary<int, int>>();
        foreach (var chunk in saved)
        {
            var edit = chunk.AsGodotDictionary();
            edits[edit[CoordsKey].AsVector2I()] = edit[TilesKey]
                .AsInt32Array()
                .Chunk(2)
                .Where(pair => pair.Length == 2)
                .ToDictionary(pair => pair[0], pair => pair[1]);
        }

        _edits.Clear();
        foreach (var (coords, tiles) in edits)
        {
            _edits[coords] = tiles;
        }
    }
}
