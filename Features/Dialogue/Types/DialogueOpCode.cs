#nullable enable

namespace Ouranos.Foundry.Features.Dialogue.Types;

internal enum DialogueOpCode
{
    /// <summary>Show a line and wait.</summary>
    Line,

    /// <summary>Add an option to the pending choice; <c>Target</c> is its body.</summary>
    Option,

    /// <summary>Present the pending options and wait, or continue when none is available.</summary>
    ShowOptions,

    Jump,

    /// <summary>Jump to <c>Target</c> when <c>Expression</c> is false.</summary>
    JumpIfFalse,

    /// <summary>Set the variable <c>Name</c> to <c>Expression</c>.</summary>
    Set,

    /// <summary>Raise the event <c>Name</c> with <c>Args</c> and wait.</summary>
    Event,

    /// <summary>Leave the current node and start the node <c>Name</c>.</summary>
    RunNode,

    Stop,
}
