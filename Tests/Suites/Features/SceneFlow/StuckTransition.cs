using System;
using System.Threading.Tasks;
using Ouranos.Foundry.Features.SceneFlow.Nodes;

namespace Ouranos.Foundry.Tests.Features.SceneFlow;

/// <summary>Covers at once, then never finishes revealing, or throws when asked to.</summary>
public partial class StuckTransition : SceneTransition
{
    public bool ThrowOnReveal { get; set; }

    public override Task Cover()
    {
        return Task.CompletedTask;
    }

    public override Task Reveal()
    {
        return ThrowOnReveal
            ? throw new InvalidOperationException("Reveal failed.")
            : new TaskCompletionSource().Task;
    }
}
