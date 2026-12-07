#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Interaction.Types;

/// <summary>
/// What <c>InteractionPrompt</c> reads, so one prompt serves <c>Interactor2D</c> and
/// <c>Interactor3D</c>.
/// </summary>
public interface IInteractor
{
    StringName InteractAction { get; }

    IInteractable? Focused { get; }

    /// <summary>0 to 1 while holding on an interactable with a <c>HoldDuration</c>, else 0.</summary>
    float HoldProgress { get; }
}
