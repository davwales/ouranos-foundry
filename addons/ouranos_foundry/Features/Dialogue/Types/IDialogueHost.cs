#nullable enable

using System.Collections.Generic;

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>
/// What a running dialogue reads and writes: variables, visit counts, functions and
/// translations. <c>DialogueHost</c> is the default implementation. <c>DialogueRunner</c>
/// routes it through virtual methods, so a game can back variables with its own state.
/// </summary>
public interface IDialogueHost
{
    /// <summary>Variable names come without the <c>$</c>.</summary>
    bool TryGetVariable(string name, out DialogueValue value);

    void SetVariable(string name, DialogueValue value);

    /// <summary>How many times the dialogue has left the node.</summary>
    int GetVisitCount(string node);

    void MarkVisited(string node);

    /// <summary>Calls a game function. Returns false when there's no function by that name.</summary>
    bool TryCallFunction(string name, IReadOnlyList<DialogueValue> args, out DialogueValue result);

    /// <summary>
    /// The translation of a <c>#line:</c> id, or null to use the script's text. A translation
    /// may use <c>{…}</c> interpolation like the script.
    /// </summary>
    string? Localize(string lineId);
}
