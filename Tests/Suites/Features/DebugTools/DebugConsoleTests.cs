using System.Collections.Generic;
using System.Linq;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Core.Utils;
using Ouranos.Foundry.Features.DebugTools.Nodes;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.DebugTools;

[TestSuite]
[RequireGodotRuntime]
public class DebugConsoleTests
{
    private static DebugConsole CreateConsole(int maxLines = 500)
    {
        var console = new DebugConsole().With(DebugConsole.PropertyName.MaxLines, maxLines);
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(console);
        return console;
    }

    private static LineEdit InputOf(DebugConsole console)
    {
        return (LineEdit)console.FindChild("Input", recursive: true, owned: false);
    }

    [TestCase]
    public void Ready_CreatesAClosedConsoleWithAnOverlay()
    {
        // Act
        var console = CreateConsole();

        // Assert
        console.IsOpen.ShouldBeFalse();
        console.Overlay.ShouldNotBeNull();
        console.Overlay.GetParent().ShouldBe(console);
        DebugCommands.Has("help").ShouldBeTrue();

        console.Free();
        DebugCommands.Has("help").ShouldBeFalse();
    }

    [TestCase]
    public void Ready_InAReleaseBuild_StaysInTheTreeHiddenAndInert()
    {
        // Arrange
        DebugBuild.Override = false;
        var runs = 0;
        using var command = DebugCommands.Register("dbc_release", "", () => runs++);

        // Act
        var console = CreateConsole();
        console.Open();
        console.Submit("dbc_release");
        console.Overlay?.Watch("dbc_release_watch", Callable.From(() => 1));

        // Assert
        console.IsQueuedForDeletion().ShouldBeFalse();
        console.IsEnabled.ShouldBeFalse();
        console.Visible.ShouldBeFalse();
        console.IsOpen.ShouldBeFalse();
        console.IsProcessingInput().ShouldBeFalse();
        console.GetNodeOrNull("Panel").ShouldBeNull();
        console.Overlay.ShouldNotBeNull();
        console.Overlay.Visible.ShouldBeFalse();
        console.Overlay.IsProcessing().ShouldBeFalse();
        runs.ShouldBe(0);
        DebugCommands.Has("help").ShouldBeFalse();
        DebugCommands.Has(DebugOverlay.PerformanceToggle).ShouldBeFalse();

        console.Overlay.Unwatch("dbc_release_watch");
        console.Free();
        DebugBuild.Override = null;
    }

    [TestCase]
    public void Ready_InAReleaseBuildWithEnabledInRelease_EnablesTheConsoleAndItsOverlay()
    {
        // Arrange
        DebugBuild.Override = false;
        var console = new DebugConsole().With(DebugConsole.PropertyName.EnabledInRelease, true);

        // Act
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(console);
        console.Open();

        // Assert
        console.IsEnabled.ShouldBeTrue();
        console.IsOpen.ShouldBeTrue();
        console.Overlay.ShouldNotBeNull();
        console.Overlay.IsEnabled.ShouldBeTrue();
        DebugCommands.Has("help").ShouldBeTrue();
        DebugCommands.Has(DebugOverlay.PerformanceToggle).ShouldBeTrue();

        console.Free();
        DebugBuild.Override = null;
    }

    [TestCase]
    public void Submit_EchoesTheLineAndPrintsTheOutput()
    {
        // Arrange
        var console = CreateConsole();
        DebugCommands.Register(console, "dbc_echo", "", (string text) => text);

        // Act
        console.Submit("  dbc_echo \"hi there\" ");
        console.Submit("dbc_nope");

        // Assert
        console.Lines.ShouldBe([
            "> dbc_echo \"hi there\"",
            "hi there",
            "> dbc_nope",
            "Unknown command 'dbc_nope'. Type 'help' for a list.",
        ]);
        console.History.ShouldBe(["dbc_echo \"hi there\"", "dbc_nope"]);

        console.Free();
    }

    [TestCase]
    public void Submit_Help_ListsCommandsAndDescribesOne()
    {
        // Arrange
        var console = CreateConsole();

        // Act
        console.Submit("help");
        var listing = console.Lines.ToList();
        console.Clear();
        console.Submit("help timescale");

        // Assert
        listing.ShouldContain(line =>
            line.StartsWith("clear ") && line.EndsWith(" Clear the console.")
        );
        listing.ShouldContain(line => line.StartsWith("fps ") && line.Contains("Show FPS"));
        console.Lines.ShouldBe([
            "> help timescale",
            "timescale [scale]",
            "  Show or set Engine.TimeScale (1 is normal speed).",
        ]);

        console.Free();
    }

    [TestCase]
    public void Submit_Timescale_SetsAndReportsTheTimeScale()
    {
        // Arrange
        var console = CreateConsole();

        // Act
        console.Submit("timescale 0.5");
        var scale = Engine.TimeScale;
        console.Submit("timescale 1");

        // Assert
        scale.ShouldBe(0.5);
        console.Lines[1].ShouldBe("timescale: 0.5");

        console.Free();
    }

    [TestCase]
    public void Print_PastMaxLines_DropsTheOldest()
    {
        // Arrange
        var console = CreateConsole(maxLines: 3);

        // Act
        console.Print("a\nb");
        console.Print("c");
        console.PrintError("d");

        // Assert
        console.Lines.ShouldBe(["b", "c", "d"]);

        console.Free();
    }

    [TestCase]
    public void ShowHistory_WalksTheSubmittedLines()
    {
        // Arrange
        var console = CreateConsole();
        console.Submit("clear");
        console.Submit("help");
        var input = InputOf(console);
        input.Text = "draft";

        // Act & Assert
        console.ShowHistory(previous: true);
        input.Text.ShouldBe("help");
        console.ShowHistory(previous: true);
        input.Text.ShouldBe("clear");
        console.ShowHistory(previous: false);
        console.ShowHistory(previous: false);
        input.Text.ShouldBe("draft");

        console.Free();
    }

    [TestCase]
    public void AutoComplete_OneMatch_FillsItIn()
    {
        // Arrange
        var console = CreateConsole();
        var input = InputOf(console);
        input.Text = "times";

        // Act
        console.AutoComplete();

        // Assert
        input.Text.ShouldBe("timescale ");
        input.CaretColumn.ShouldBe(input.Text.Length);

        console.Free();
    }

    [TestCase]
    public void AutoComplete_SeveralMatches_FillsTheSharedPrefixThenLists()
    {
        // Arrange
        var console = CreateConsole();
        DebugCommands.Register(console, "dbc_spawn", "", () => { });
        DebugCommands.Register(console, "dbc_speed", "", () => { });
        var input = InputOf(console);
        input.Text = "dbc_s";

        // Act
        console.AutoComplete();
        var filled = input.Text;
        console.AutoComplete();

        // Assert
        filled.ShouldBe("dbc_sp");
        console.Lines.ShouldBe(["dbc_spawn  dbc_speed"]);

        console.Free();
    }

    [TestCase]
    public void ToggleKey_OpensAndClosesTheConsole()
    {
        // Arrange
        var console = CreateConsole();
        var toggles = new List<bool>();
        console.Toggled += toggles.Add;
        var key = new InputEventKey { Keycode = Key.Quoteleft, Pressed = true };

        // Act
        console._Input(key);
        var opened = console.IsOpen;
        console._Input(key);

        // Assert
        opened.ShouldBeTrue();
        console.IsOpen.ShouldBeFalse();
        toggles.ShouldBe([true, false]);

        console.Toggled -= toggles.Add;
        console.Free();
    }

    [TestCase]
    public void Open_WithPauseWhileOpen_PausesUntilClosed()
    {
        // Arrange
        var console = new DebugConsole().With(DebugConsole.PropertyName.PauseWhileOpen, true);
        var tree = (SceneTree)Engine.GetMainLoop();
        tree.Root.AddChild(console);

        // Act
        console.Open();
        var paused = tree.Paused;
        console.Close();

        // Assert
        paused.ShouldBeTrue();
        tree.Paused.ShouldBeFalse();

        console.Free();
    }
}
