#nullable enable

using System;

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>
/// A mistake in a dialogue script: invalid syntax, a type mismatch, an unset variable, an
/// unknown function.
/// </summary>
public sealed class DialogueException(string message) : Exception(message);
