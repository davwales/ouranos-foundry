#nullable enable

using System.Collections.Generic;

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>
/// One option of a choice. <c>Index</c> is its position among all the options of its group,
/// unavailable ones included. <c>IsAvailable</c> is false when its <c>&lt;&lt;if&gt;&gt;</c>
/// condition failed.
/// </summary>
public sealed record DialogueChoice(
    int Index,
    string Text,
    bool IsAvailable,
    IReadOnlyList<string> Tags,
    string LineId
);
