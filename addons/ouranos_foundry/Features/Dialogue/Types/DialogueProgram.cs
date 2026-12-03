#nullable enable

using System.Collections.Generic;
using System.Linq;

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>
/// A compiled dialogue script: its nodes, the variables it declares, and any compile errors.
/// A program with errors can't be run. Build one with <c>DialogueCompiler.Compile</c>.
/// </summary>
public sealed class DialogueProgram
{
    internal DialogueProgram(
        IReadOnlyList<DialogueError> errors,
        IReadOnlyList<(
            string Title,
            IReadOnlyList<string> Tags,
            IReadOnlyList<DialogueInstruction> Code
        )> nodes,
        IReadOnlyList<(string Name, DialogueExpression Value, int Line)> declarations
    )
    {
        Errors = errors;
        NodeNames = [.. nodes.Select(node => node.Title)];
        Nodes = nodes.ToDictionary(node => node.Title, node => node.Code);
        NodeTags = nodes.ToDictionary(node => node.Title, node => node.Tags);
        Declarations = declarations;
    }

    public IReadOnlyList<DialogueError> Errors { get; }

    public bool IsValid => Errors.Count == 0;

    /// <summary>The node titles, in script order.</summary>
    public IReadOnlyList<string> NodeNames { get; }

    internal IReadOnlyDictionary<string, IReadOnlyList<DialogueInstruction>> Nodes { get; }

    internal IReadOnlyList<(string Name, DialogueExpression Value, int Line)> Declarations { get; }

    private IReadOnlyDictionary<string, IReadOnlyList<string>> NodeTags { get; }

    public bool HasNode(string title)
    {
        return Nodes.ContainsKey(title);
    }

    /// <summary>The tags in a node's <c>tags:</c> header, or empty for an unknown node.</summary>
    public IReadOnlyList<string> GetNodeTags(string title)
    {
        return NodeTags.TryGetValue(title, out var tags) ? tags : [];
    }
}
