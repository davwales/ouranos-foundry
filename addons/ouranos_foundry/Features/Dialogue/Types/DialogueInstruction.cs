#nullable enable

using System.Collections.Generic;
using Ouranos.Foundry.Features.Dialogue.Utils;

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>One step of a compiled node. Which members are used depends on <c>Op</c>.</summary>
internal sealed record DialogueInstruction(DialogueOpCode Op, int SourceLine)
{
    public string Speaker { get; init; } = "";

    public DialogueTextTemplate? Text { get; init; }

    public IReadOnlyList<string> Tags { get; init; } = [];

    public string LineId { get; init; } = "";

    public DialogueExpression? Expression { get; init; }

    /// <summary>A variable, node or event name.</summary>
    public string Name { get; init; } = "";

    public IReadOnlyList<DialogueTextTemplate> Args { get; init; } = [];

    /// <summary>A label id while compiling, then an instruction index.</summary>
    public int Target { get; set; }
}
