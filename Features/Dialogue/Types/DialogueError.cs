#nullable enable

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>A compile error in a dialogue script, at a 1-based line of <c>Source</c>.</summary>
public sealed record DialogueError(string Source, int Line, string Message)
{
    public override string ToString()
    {
        return $"{Source}:{Line}: {Message}";
    }
}
