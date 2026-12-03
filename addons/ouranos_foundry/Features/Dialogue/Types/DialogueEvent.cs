#nullable enable

using System.Collections.Generic;

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>
/// A custom <c>&lt;&lt;command&gt;&gt;</c>: its name and its arguments, split on spaces
/// (a quoted argument may contain spaces), with interpolation applied.
/// </summary>
public sealed record DialogueEvent(string Name, IReadOnlyList<string> Args);
