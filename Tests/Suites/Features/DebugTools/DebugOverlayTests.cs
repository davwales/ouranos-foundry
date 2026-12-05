using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Core.Utils;
using Ouranos.Foundry.Features.DebugTools.Nodes;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.DebugTools;

[TestSuite]
[RequireGodotRuntime]
public class DebugOverlayTests
{
    private static DebugOverlay CreateOverlay()
    {
        var overlay = new DebugOverlay();
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(overlay);
        return overlay;
    }

    [TestCase]
    public void Ready_InAReleaseBuild_StaysHiddenAndReadsNothing()
    {
        // Arrange
        DebugBuild.Override = false;
        var reads = 0;

        // Act
        var overlay = CreateOverlay();
        DebugWatches.Watch(overlay, "dot_release", () => reads++);
        overlay.Refresh();

        // Assert
        overlay.IsQueuedForDeletion().ShouldBeFalse();
        overlay.IsEnabled.ShouldBeFalse();
        overlay.Visible.ShouldBeFalse();
        overlay.IsProcessing().ShouldBeFalse();
        reads.ShouldBe(0);
        DebugCommands.Has(DebugOverlay.WatchesToggle).ShouldBeFalse();

        overlay.Free();
        DebugBuild.Override = null;
    }

    [TestCase]
    public void Refresh_ShowsWatchedValues()
    {
        // Arrange
        var overlay = CreateOverlay();
        var gold = 5;
        DebugWatches.Watch(overlay, "dot_gold", () => gold);
        DebugWatches.Watch(overlay, "dot_pos", () => new Vector2(1, 2));

        // Act
        gold = 12;
        overlay.Refresh();

        // Assert
        overlay.Visible.ShouldBeTrue();
        overlay.Text.ShouldContain("dot_gold  12");
        overlay.Text.ShouldContain($"dot_pos   {new Vector2(1, 2)}");

        overlay.Free();
    }

    [TestCase]
    public void Unwatch_RemovesTheLineAndHidesWhenEmpty()
    {
        // Arrange
        var overlay = CreateOverlay();
        DebugWatches.Watch(overlay, "dot_temp", () => 1);

        // Act
        overlay.Unwatch("dot_temp");
        overlay.Refresh();

        // Assert
        overlay.Text.ShouldNotContain("dot_temp");
        overlay.Visible.ShouldBe(overlay.Text.Length > 0);

        overlay.Free();
    }

    [TestCase]
    public void WatchCallable_ShowsTheCallableResult()
    {
        // Arrange
        var overlay = CreateOverlay();

        // Act
        overlay.Watch("dot_callable", Callable.From(() => 42));
        overlay.Refresh();

        // Assert
        overlay.Text.ShouldContain("dot_callable  42");

        overlay.Unwatch("dot_callable");
        overlay.Free();
    }

    [TestCase]
    public void FpsToggle_ShowsThePerformanceBlock()
    {
        // Arrange
        var overlay = CreateOverlay();

        // Act
        DebugCommands.Execute($"{DebugOverlay.PerformanceToggle} on");
        var shown = overlay.Text;
        DebugCommands.Execute($"{DebugOverlay.PerformanceToggle} off");

        // Assert
        shown.ShouldContain("FPS ");
        shown.ShouldContain("Draw calls ");
        shown.ShouldContain("Memory ");
        overlay.Text.ShouldNotContain("FPS ");

        overlay.Free();
    }

    [TestCase]
    public void WatchesToggle_HidesWatches()
    {
        // Arrange
        var overlay = CreateOverlay();
        DebugWatches.Watch(overlay, "dot_hidden", () => 1);

        // Act
        DebugCommands.Execute($"{DebugOverlay.WatchesToggle} off");
        var hidden = overlay.Text;
        DebugCommands.Execute($"{DebugOverlay.WatchesToggle} on");

        // Assert
        hidden.ShouldNotContain("dot_hidden");
        overlay.Text.ShouldContain("dot_hidden");

        overlay.Free();
    }
}
