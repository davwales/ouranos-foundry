using System.Linq;
using System.Threading.Tasks;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Features.Dialogue.Nodes;
using Ouranos.Foundry.Features.Dialogue.Resources;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Dialogue;

[TestSuite]
[RequireGodotRuntime]
public class DialogueBoxTests
{
    private const string Script = """
        Guard: Halt, traveller!
        -> Pay <<if false>>
        -> Talk
            Guard: Fine.
        -> Leave
        """;

    // A runner and a box under one root in the scene tree, so _Ready runs.
    private static (Control root, DialogueRunner runner, DialogueBox box) Create(
        float charactersPerSecond = 10f
    )
    {
        var root = new Control();
        var guard = new DialogueCharacter
        {
            Name = "Guard",
            DisplayName = "Gate Guard",
            NameColor = Colors.Red,
            Portrait = new PlaceholderTexture2D { Size = new Vector2(8, 8) },
        };
        var runner = new DialogueRunner()
            .With(DialogueRunner.PropertyName.Graph, DialogueGraph.FromSource(Script))
            .With(DialogueRunner.PropertyName.ShowUnavailableChoices, true)
            .With(
                DialogueRunner.PropertyName.Characters,
                new Godot.Collections.Array<DialogueCharacter> { guard }
            );
        var box = new DialogueBox()
            .With(DialogueBox.PropertyName.Target, runner)
            .With(DialogueBox.PropertyName.CharactersPerSecond, charactersPerSecond);
        root.AddChild(runner);
        root.AddChild(box);
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(root);
        return (root, runner, box);
    }

    // Lets queued frees (the cleared choice buttons) and deferred calls run.
    private static async Task NextFrame()
    {
        var tree = (SceneTree)Engine.GetMainLoop();
        await tree.ToSignal(tree, SceneTree.SignalName.ProcessFrame);
        await tree.ToSignal(tree, SceneTree.SignalName.ProcessFrame);
    }

    private static Button[] Buttons(DialogueBox box)
    {
        return [.. box.ChoiceContainer!.GetChildren().OfType<Button>()];
    }

    [TestCase]
    public void Ready_WithoutCustomNodes_BuildsALayoutAndHides()
    {
        // Arrange & Act
        var (root, _, box) = Create();

        // Assert
        box.TextLabel.ShouldNotBeNull();
        box.NameLabel.ShouldNotBeNull();
        box.Portrait.ShouldNotBeNull();
        box.ChoiceContainer.ShouldNotBeNull();
        box.Visible.ShouldBeFalse();
        box.AnchorBottom.ShouldBe(1f);

        root.Free();
    }

    [TestCase]
    public void LineStarted_ShowsTheCharacterAndStartsTyping()
    {
        // Arrange
        var (root, runner, box) = Create();

        // Act
        runner.Start();

        // Assert
        box.Visible.ShouldBeTrue();
        box.NameLabel!.Text.ShouldBe("Gate Guard");
        box.NameLabel.GetThemeColor("font_color").ShouldBe(Colors.Red);
        box.Portrait!.Visible.ShouldBeTrue();
        box.TextLabel!.Text.ShouldBe("Halt, traveller!");
        box.TextLabel.VisibleCharacters.ShouldBe(0);
        box.IsTyping.ShouldBeTrue();

        root.Free();
    }

    [TestCase]
    public void Process_RevealsCharactersAtTheTypewriterSpeed()
    {
        // Arrange
        var (root, runner, box) = Create(charactersPerSecond: 10f);
        runner.Start();

        // Act
        box._Process(0.5);
        var halfway = box.TextLabel!.VisibleCharacters;
        box._Process(5);

        // Assert
        halfway.ShouldBe(5);
        box.IsTyping.ShouldBeFalse();
        box.TextLabel.VisibleCharacters.ShouldBe(-1);

        root.Free();
    }

    [TestCase]
    public void Advance_FirstFinishesTypingThenAdvances()
    {
        // Arrange
        var (root, runner, box) = Create();
        runner.Start();

        // Act
        box.Advance();
        var stillOnLine = runner.CurrentLine is not null;
        box.Advance();

        // Assert
        stillOnLine.ShouldBeTrue();
        runner.CurrentChoices.Count.ShouldBe(3);

        root.Free();
    }

    [TestCase]
    public void CharactersPerSecondZero_ShowsTheLineAtOnce()
    {
        // Arrange
        var (root, runner, box) = Create(charactersPerSecond: 0f);

        // Act
        runner.Start();

        // Assert
        box.IsTyping.ShouldBeFalse();
        box.TextLabel!.VisibleCharacters.ShouldBe(-1);

        root.Free();
    }

    [TestCase]
    public async Task ChoicesPresented_CreatesButtonsThatChoose()
    {
        // Arrange
        var (root, runner, box) = Create(charactersPerSecond: 0f);
        runner.Start();
        runner.Advance();
        var buttons = Buttons(box);

        // Act
        buttons[1].EmitSignal(BaseButton.SignalName.Pressed);

        // Assert
        buttons.Select(button => button.Text).ShouldBe(["1. Pay", "2. Talk", "3. Leave"]);
        buttons.Select(button => button.Disabled).ShouldBe([true, false, false]);
        runner.CurrentLine!.Text.ShouldBe("Fine.");
        Buttons(box).ShouldBeEmpty();

        await NextFrame();
        root.Free();
    }

    [TestCase]
    public async Task ChoicesPresented_FocusesTheFirstAvailableChoice()
    {
        // Arrange
        var (root, runner, box) = Create(charactersPerSecond: 0f);
        runner.Start();

        // Act
        runner.Advance();
        await NextFrame();

        // Assert
        Buttons(box)[1].HasFocus().ShouldBeTrue();

        root.Free();
    }

    [TestCase]
    public async Task NumberKey_ChoosesThatChoice()
    {
        // Arrange
        var (root, runner, box) = Create(charactersPerSecond: 0f);
        runner.Start();
        runner.Advance();

        // Act
        box._UnhandledInput(new InputEventKey { Keycode = Key.Key1, Pressed = true });
        var afterUnavailable = runner.CurrentChoices.Count;
        box._UnhandledInput(new InputEventKey { Keycode = Key.Key2, Pressed = true });

        // Assert
        afterUnavailable.ShouldBe(3);
        runner.CurrentLine!.Text.ShouldBe("Fine.");

        await NextFrame();
        root.Free();
    }

    [TestCase]
    public async Task DialogueEnded_HidesTheBox()
    {
        // Arrange
        var (root, runner, box) = Create(charactersPerSecond: 0f);
        runner.Start();
        runner.Advance();

        // Act
        runner.Choose(2);

        // Assert
        box.Visible.ShouldBeFalse();
        Buttons(box).ShouldBeEmpty();

        await NextFrame();
        root.Free();
    }

    [TestCase]
    public void MonitorRunner_WhenTheDialogueIsRunning_ShowsTheCurrentLine()
    {
        // Arrange
        var (root, runner, box) = Create(charactersPerSecond: 0f);
        box.MonitorRunner(null);
        runner.Start();

        // Act
        var hidden = box.Visible;
        box.MonitorRunner(runner);

        // Assert
        hidden.ShouldBeFalse();
        box.Visible.ShouldBeTrue();
        box.TextLabel!.Text.ShouldBe("Halt, traveller!");

        root.Free();
    }

    // ---- Placement ----

    // A box as a scene holds it, under a screen-sized control.
    private static (Control Screen, DialogueBox Box) CreatePlaced(Vector2 position, Vector2 size)
    {
        var screen = new Control { Size = new Vector2(1152, 648) };
        var box = new DialogueBox { Position = position, Size = size };
        screen.AddChild(box);
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(screen);
        return (screen, box);
    }

    [TestCase(0f)]
    [TestCase(40f)] // What the editor gives a control added with Add Child Node.
    public async Task Ready_WhenTheBoxWasNeverPlaced_DocksToTheBottom(float size)
    {
        // Arrange / Act
        var (screen, box) = CreatePlaced(Vector2.Zero, new Vector2(size, size));
        await NextFrame();

        // Assert
        box.Size.X.ShouldBe(1152 - 2 * 16);
        box.GetRect().End.Y.ShouldBe(648 - 16);

        screen.Free();
    }

    [TestCase]
    public async Task Ready_WhenTheBoxWasPlaced_StaysThere()
    {
        // Arrange / Act
        var (screen, box) = CreatePlaced(new Vector2(200, 100), new Vector2(600, 400));
        await NextFrame();

        // Assert
        box.GetRect().ShouldBe(new Rect2(200, 100, 600, 400));

        screen.Free();
    }
}
