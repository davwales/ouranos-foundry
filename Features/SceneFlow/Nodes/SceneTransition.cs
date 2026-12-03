#nullable enable

using System.Threading.Tasks;
using Godot;

namespace Ouranos.Foundry.Features.SceneFlow.Nodes;

/// <summary>
/// Hides the screen while a <see cref="SceneManager"/> swaps scenes, then shows it again.
/// <c>Cover</c> completes once the screen is fully hidden, <c>Reveal</c> once it's fully
/// visible. Subclass it for a custom effect, or use <see cref="AnimationTransition"/> to
/// drive one from an <c>AnimationPlayer</c> without code.
/// </summary>
[GlobalClass]
public abstract partial class SceneTransition : Node
{
    public abstract Task Cover();

    public abstract Task Reveal();
}
