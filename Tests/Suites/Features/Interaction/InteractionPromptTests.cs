using System.Threading.Tasks;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Features.Interaction.Nodes;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Interaction;

[TestSuite]
[RequireGodotRuntime]
public partial class InteractionPromptTests
{
    private const string Action = "interaction_prompt_test";

    private static Node TreeRoot => ((SceneTree)Engine.GetMainLoop()).Root;

    /// <summary>
    /// A world in the tree: an interactor bound to <c>Action</c> (the E key), a prompt, and
    /// an interactable in reach that takes <paramref name="holdDuration"/> to use.
    /// </summary>
    private static (Node World, Interactor2D Interactor, InteractionPrompt Prompt) CreateWorld(
        double holdDuration = 0,
        bool bindPrompt = true
    )
    {
        InputMap.AddAction(Action);
        InputMap.ActionAddEvent(Action, new InputEventKey { PhysicalKeycode = Key.E });

        var world = new Node();
        var interactor = WithShape(new Interactor2D())
            .With(Interactor2D.PropertyName.InteractAction, Action);
        var interactable = WithShape(new Interactable2D())
            .With(Interactable2D.PropertyName.Prompt, "Open")
            .With(Interactable2D.PropertyName.HoldDuration, holdDuration);
        var prompt = new InteractionPrompt();
        if (bindPrompt)
        {
            prompt.With(InteractionPrompt.PropertyName.Target, interactor);
        }

        world.AddChild(interactor);
        world.AddChild(interactable);
        world.AddChild(prompt);
        TreeRoot.AddChild(world);
        return (world, interactor, prompt);
    }

    private static T WithShape<T>(T area)
        where T : Area2D
    {
        area.AddChild(new CollisionShape2D { Shape = new CircleShape2D { Radius = 20f } });
        return area;
    }

    private static void Free(Node world)
    {
        world.Free();
        InputMap.EraseAction(Action);
    }

    [TestCase]
    public async Task Process_WithAFocus_ShowsTheBindingAndThePrompt()
    {
        // Arrange
        var (world, interactor, prompt) = CreateWorld();
        var hiddenBeforeFocus = !prompt.Visible;

        // Act
        await TestWait.Until(() => interactor.Focused is not null);
        prompt._Process(0);

        // Assert
        hiddenBeforeFocus.ShouldBeTrue();
        prompt.Visible.ShouldBeTrue();
        prompt.Label.ShouldNotBeNull().Text.ShouldBe("[E] Open");

        Free(world);
    }

    [TestCase]
    public async Task Process_WhenTheFocusIsLost_Hides()
    {
        // Arrange
        var (world, interactor, prompt) = CreateWorld();
        await TestWait.Until(() => prompt.Visible);

        // Act
        interactor.Position = new Vector2(500f, 0f);
        await TestWait.Until(() => interactor.Focused is null);
        prompt._Process(0);

        // Assert
        prompt.Visible.ShouldBeFalse();

        Free(world);
    }

    [TestCase]
    public async Task Process_WhileHolding_ShowsTheProgress()
    {
        // Arrange
        var (world, interactor, prompt) = CreateWorld(holdDuration: 2);
        await TestWait.Until(() => interactor.Focused is not null);

        // Act
        interactor.BeginInteract();
        await TestWait.Until(() => interactor.HoldProgress > 0f);
        prompt._Process(0);

        // Assert
        prompt.HoldBar.ShouldNotBeNull().Value.ShouldBe(interactor.HoldProgress, 0.001);

        Free(world);
    }

    [TestCase]
    public async Task MonitorInteractor_BindsAPromptThatHadNoTarget()
    {
        // Arrange
        var (world, interactor, prompt) = CreateWorld(bindPrompt: false);
        await TestWait.Until(() => interactor.Focused is not null);
        prompt._Process(0);
        var visibleUnbound = prompt.Visible;

        // Act
        prompt.MonitorInteractor(interactor);

        // Assert
        visibleUnbound.ShouldBeFalse();
        prompt.Visible.ShouldBeTrue();

        Free(world);
    }

    [TestCase(0f)]
    [TestCase(40f)] // What the editor gives a control added with Add Child Node.
    public void Ready_WhenThePromptWasNeverPlaced_DocksToTheBottomCentre(float size)
    {
        // Arrange
        var screen = new Control { Size = new Vector2(1152, 648) };
        var prompt = new InteractionPrompt { Size = new Vector2(size, size) };
        screen.AddChild(prompt);

        // Act
        TreeRoot.AddChild(screen);

        // Assert
        prompt.GetRect().GetCenter().X.ShouldBe(1152 / 2f, 1f);
        prompt.GetRect().End.Y.ShouldBe(648 - 48);

        screen.Free();
    }

    [TestCase]
    public void Ready_WhenThePromptWasPlaced_StaysThere()
    {
        // Arrange
        var screen = new Control { Size = new Vector2(1152, 648) };
        var prompt = new InteractionPrompt
        {
            Position = new Vector2(300, 200),
            Size = new Vector2(200, 60),
        };
        screen.AddChild(prompt);

        // Act
        TreeRoot.AddChild(screen);

        // Assert
        prompt.GetRect().ShouldBe(new Rect2(300, 200, 200, 60));

        screen.Free();
    }
}
