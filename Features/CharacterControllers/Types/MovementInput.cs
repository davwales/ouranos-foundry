#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.CharacterControllers.Types;

/// <summary>
/// What a character wants to do during one physics tick, wherever it came from: a player's
/// input, AI or a cutscene.
/// </summary>
/// <param name="Direction">Steering direction, at most one unit long.</param>
/// <param name="Target">A world-space destination to move to while there is no direction.</param>
/// <param name="JumpPressed">A jump was requested this tick.</param>
/// <param name="JumpHeld">The jump input is being held.</param>
public readonly record struct MovementInput(
    Vector2 Direction,
    Vector2? Target = null,
    bool JumpPressed = false,
    bool JumpHeld = false
);
