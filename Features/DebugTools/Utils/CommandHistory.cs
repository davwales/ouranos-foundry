#nullable enable

using System.Collections.Generic;

namespace Ouranos.Foundry.Features.DebugTools.Utils;

/// <summary>
/// Shell-style line history: <c>Previous</c>/<c>Next</c> walk it like Up/Down, and walking
/// past the newest line gives back what was being typed. Empty lines and immediate repeats
/// aren't recorded; the oldest lines drop off past <c>Capacity</c>.
/// </summary>
public sealed class CommandHistory(int capacity = 50)
{
    private readonly List<string> _lines = [];
    private int _cursor;
    private string _draft = "";

    public int Capacity { get; } = capacity;

    public IReadOnlyList<string> Lines => _lines;

    public void Add(string line)
    {
        if (!string.IsNullOrWhiteSpace(line) && (_lines.Count == 0 || _lines[^1] != line))
        {
            _lines.Add(line);
            if (_lines.Count > Capacity)
            {
                _lines.RemoveRange(0, _lines.Count - Capacity);
            }
        }

        _cursor = _lines.Count;
        _draft = "";
    }

    /// <summary>
    /// The line before the current one, or null at the oldest. <paramref name="current"/> is
    /// the text being edited, restored by <c>Next</c> when walking back past the newest line.
    /// </summary>
    public string? Previous(string current)
    {
        if (_cursor == 0)
        {
            return null;
        }

        if (_cursor == _lines.Count)
        {
            _draft = current;
        }

        return _lines[--_cursor];
    }

    /// <summary>The line after the current one, the draft after the newest, or null.</summary>
    public string? Next()
    {
        if (_cursor >= _lines.Count)
        {
            return null;
        }

        _cursor++;
        return _cursor == _lines.Count ? _draft : _lines[_cursor];
    }
}
