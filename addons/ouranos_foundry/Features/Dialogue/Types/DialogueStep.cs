#nullable enable

namespace Ouranos.Foundry.Features.Dialogue.Types;

/// <summary>Where a <c>DialogueSession</c> stopped.</summary>
public enum DialogueStep
{
    /// <summary>Not running: never started, finished or stopped.</summary>
    Ended,

    /// <summary>Showing <c>CurrentLine</c>; call <c>Continue</c>.</summary>
    Line,

    /// <summary>Showing <c>CurrentChoices</c>; call <c>Choose</c>.</summary>
    Choices,

    /// <summary>Raised <c>CurrentEvent</c>; call <c>Continue</c> once it's handled.</summary>
    Event,
}
