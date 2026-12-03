#nullable enable

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>A compiled expression. Throws a <c>DialogueException</c> when it can't be evaluated.</summary>
internal delegate DialogueValue DialogueExpression(IDialogueHost host);
