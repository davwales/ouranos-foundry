#nullable enable

using System.Collections.Generic;

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>
/// One line of dialogue, with interpolation applied. <c>Speaker</c> is empty for narration.
/// <c>LineId</c> is the id of the line's <c>#line:</c> tag, or empty.
/// </summary>
public sealed record DialogueLine(
    string Speaker,
    string Text,
    IReadOnlyList<string> Tags,
    string LineId
);
