#nullable enable

using System;

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>
/// A dialogue error at run time: a type mismatch, an unset variable, an unknown function. The
/// session fills in the node and line it happened on.
/// </summary>
public sealed class DialogueException(string message) : Exception(message)
{
    public string? Node { get; init; }

    /// <summary>The 1-based source line, or 0 when unknown.</summary>
    public int Line { get; init; }

    public override string ToString()
    {
        return Node is null ? Message : $"{Node}, line {Line}: {Message}";
    }
}
