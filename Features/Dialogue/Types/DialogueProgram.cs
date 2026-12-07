#nullable enable

using System.Collections.Generic;

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>
/// A compiled dialogue script. A program with errors can't be run. Build one with
/// <c>DialogueCompiler.Compile</c>.
/// </summary>
public sealed class DialogueProgram
{
    /// <summary>Names the script in error messages, e.g. its file path.</summary>
    public string Source { get; internal init; } = "";

    /// <summary>Compile errors, each as <c>source:line: message</c>.</summary>
    public IReadOnlyList<string> Errors { get; internal init; } = [];

    public bool IsValid => Errors.Count == 0;

    /// <summary>The node titles, in script order.</summary>
    public IReadOnlyList<string> NodeNames { get; internal init; } = [];

    /// <summary>The tags in each node's <c>tags:</c> header.</summary>
    public IReadOnlyDictionary<string, IReadOnlyList<string>> NodeTags { get; internal init; } =
        new Dictionary<string, IReadOnlyList<string>>();

    internal IReadOnlyDictionary<string, IReadOnlyList<DialogueStatement>> Nodes { get; init; } =
        new Dictionary<string, IReadOnlyList<DialogueStatement>>();

    internal IReadOnlyList<DialogueStatement> Declarations { get; init; } = [];

    public bool HasNode(string title)
    {
        return Nodes.ContainsKey(title);
    }
}
