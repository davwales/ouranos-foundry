#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Dialogue.Resources;

/// <summary>
/// How a speaker looks in a <c>DialogueBox</c>. <c>Name</c> matches the speaker as written in
/// the script (<c>Guard: Halt!</c>).
/// </summary>
[GlobalClass]
public partial class DialogueCharacter : Resource
{
    [Export]
    public string Name { get; set; } = "";

    /// <summary>The name shown, translated with <c>tr()</c>. Empty: <c>Name</c>.</summary>
    [Export]
    public string DisplayName { get; set; } = "";

    [Export]
    public Texture2D? Portrait { get; set; }

    [Export]
    public Color NameColor { get; set; } = Colors.White;
}
