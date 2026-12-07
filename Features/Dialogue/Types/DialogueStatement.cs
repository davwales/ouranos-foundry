#nullable enable

using System;
using System.Collections.Generic;
using Ouranos.Foundry.Features.Dialogue.Utils;

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>One statement of a compiled node. Which members are used depends on <c>Type</c>.</summary>
internal sealed record DialogueStatement(DialogueStatement.Kind Type, int Line)
{
    public enum Kind
    {
        Line,

        /// <summary><c>Body</c> holds its <c>Option</c>s; each option's <c>Body</c> is what it runs.</summary>
        Choice,
        Option,

        /// <summary><c>Body</c> holds its <c>Branch</c>es; a branch without a <c>Value</c> is the else.</summary>
        If,
        Branch,
        Set,

        /// <summary>A <c>Set</c> that only applies to a variable without a value.</summary>
        Declare,
        Event,
        Jump,
        Stop,
    }

    /// <summary>A speaker, variable, node or event name.</summary>
    public string Name { get; init; } = "";

    public Func<DialogueSession, string>? Text { get; init; }

    /// <summary>A condition, or the value to assign.</summary>
    public Func<DialogueSession, object>? Value { get; init; }

    public IReadOnlyList<string> Tags { get; init; } = [];

    public string LineId { get; init; } = "";

    public IReadOnlyList<Func<DialogueSession, string>> Args { get; init; } = [];

    public IReadOnlyList<DialogueStatement> Body { get; init; } = [];
}
