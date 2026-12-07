#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Interaction.Types;

/// <summary>
/// Something an interactor can focus and use. <c>Interactable2D</c> and
/// <c>Interactable3D</c> implement it; an area of your own that implements it is found by
/// interactors too.
/// </summary>
public interface IInteractable
{
    /// <summary>What using it does, e.g. "Open". Shown by <c>InteractionPrompt</c>.</summary>
    string Prompt { get; }

    bool Enabled { get; }

    /// <summary>Among several candidates the highest priority is focused, then the nearest.</summary>
    int FocusPriority { get; }

    /// <summary>Seconds the interactor must hold to use it. 0: a press is enough.</summary>
    double HoldDuration { get; }

    bool CanInteract(Node interactor);

    /// <summary>Uses it. Returns false when it is disabled or refuses the interactor.</summary>
    bool Interact(Node interactor);

    void EnterFocus(Node interactor);

    void ExitFocus(Node interactor);
}
