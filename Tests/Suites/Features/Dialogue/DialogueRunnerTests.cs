using System.Collections.Generic;
using System.Threading.Tasks;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Dialogue.Nodes;
using Ouranos.Foundry.Features.Dialogue.Resources;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Dialogue;

[TestSuite]
[RequireGodotRuntime]
public class DialogueRunnerTests
{
    private const string Script = """
        title: Start
        ---
        Guard: Halt! #line:test_halt #angry
        <<open_gate east>>
        -> Pay <<if $gold >= 10>>
            <<set $gold to $gold - 10>>
            Guard: Pass.
        -> Leave
        ===
        """;

    private static (DialogueRunner runner, List<string> log) CreateRunner(string source = Script)
    {
        var runner = new DialogueRunner().With(
            DialogueRunner.PropertyName.Graph,
            DialogueGraph.FromSource(source)
        );
        var log = new List<string>();
        runner.DialogueStarted += node => log.Add($"started {node}");
        runner.NodeStarted += node => log.Add($"node {node}");
        runner.LineStarted += (speaker, text, tags) =>
            log.Add($"line {speaker}|{text}|{string.Join(",", tags)}");
        runner.ChoicesPresented += (choices, available) =>
            log.Add($"choices {string.Join(",", choices)}|{string.Join(",", available)}");
        runner.EventTriggered += (name, args) => log.Add($"event {name} {string.Join(",", args)}");
        runner.DialogueEnded += () => log.Add("ended");
        return (runner, log);
    }

    [TestCase]
    public void Start_EmitsTheFirstLine()
    {
        // Arrange
        var (runner, log) = CreateRunner();

        // Act
        var started = runner.Start();

        // Assert
        started.ShouldBeTrue();
        runner.IsRunning.ShouldBeTrue();
        runner.CurrentNode.ShouldBe("Start");
        log.ShouldBe(["started Start", "node Start", "line Guard|Halt!|line:test_halt,angry"]);

        runner.Free();
    }

    [TestCase]
    public void Advance_RunsEventsThenHidesUnavailableChoices()
    {
        // Arrange
        var (runner, log) = CreateRunner();
        runner.SetVariable("gold", 5);
        runner.Start();
        log.Clear();

        // Act
        runner.Advance();

        // Assert
        log.ShouldBe(["event open_gate east", "choices Leave|True"]);
        runner.CurrentChoices.Count.ShouldBe(1);

        runner.Free();
    }

    [TestCase]
    public void Choose_WithShowUnavailableChoices_IndexesThePresentedList()
    {
        // Arrange
        var (runner, log) = CreateRunner();
        runner.With(DialogueRunner.PropertyName.ShowUnavailableChoices, true);
        runner.SetVariable("gold", 5);
        runner.Start();
        runner.Advance();

        // Act
        var unavailable = runner.Choose(0);
        var leave = runner.Choose(1);

        // Assert
        log.ShouldContain("choices Pay,Leave|False,True");
        unavailable.ShouldBeFalse();
        leave.ShouldBeTrue();
        log[^1].ShouldBe("ended");
        runner.IsRunning.ShouldBeFalse();

        runner.Free();
    }

    [TestCase]
    public void Choose_RunsTheBodyAndSetsVariables()
    {
        // Arrange
        var (runner, log) = CreateRunner();
        var changes = new List<string>();
        runner.VariableChanged += (name, value) => changes.Add($"{name}={value}");
        runner.SetVariable("$gold", 12);
        runner.Start();
        runner.Advance();

        // Act
        runner.Choose(0);

        // Assert
        log[^1].ShouldBe("line Guard|Pass.|");
        runner.GetVariable("gold").AsInt32().ShouldBe(2);
        changes.ShouldBe(["gold=12", "gold=2"]);

        runner.Free();
    }

    [TestCase]
    public void Wait_HoldsTheDialogueUntilResume()
    {
        // Arrange
        var (runner, log) = CreateRunner();
        runner.EventTriggered += (_, _) => runner.Wait();
        runner.SetVariable("gold", 0);
        runner.Start();
        runner.Advance();
        log.Clear();

        // Act
        var advanced = runner.Advance();
        var waiting = runner.IsWaiting;
        runner.Resume();

        // Assert
        advanced.ShouldBeFalse();
        waiting.ShouldBeTrue();
        runner.IsWaiting.ShouldBeFalse();
        log.ShouldBe(["choices Leave|True"]);

        runner.Free();
    }

    [TestCase]
    public void Stop_EndsOnceAndStartRestarts()
    {
        // Arrange
        var (runner, log) = CreateRunner();
        runner.Start();

        // Act
        runner.Stop();
        runner.Stop();
        var advanced = runner.Advance();
        runner.Start();

        // Assert
        advanced.ShouldBeFalse();
        log.FindAll(entry => entry == "ended").Count.ShouldBe(1);
        runner.IsRunning.ShouldBeTrue();
        runner.GetVisitCount("Start").ShouldBe(1);

        runner.Free();
    }

    [TestCase]
    public void Advance_FromALineHandler_KeepsTheOrder()
    {
        // Arrange
        var (runner, log) = CreateRunner("One.\nTwo.\nThree.");
        runner.LineStarted += (_, _, _) => runner.Advance();

        // Act
        runner.Start();

        // Assert
        log.ShouldBe([
            "started Start",
            "node Start",
            "line |One.|",
            "line |Two.|",
            "line |Three.|",
            "ended",
        ]);

        runner.Free();
    }

    [TestCase]
    public void Start_WithErrorsOrAMissingNode_ReturnsFalse()
    {
        // Arrange
        var (runner, log) = CreateRunner();

        // Act
        var broken = runner.Start(DialogueGraph.FromSource("<<jump Nowhere>>"));
        var missing = runner.Start(null, "Missing");

        // Assert
        broken.ShouldBeFalse();
        missing.ShouldBeFalse();
        log.ShouldBeEmpty();

        runner.Free();
    }

    [TestCase]
    public void Start_WhenTheScriptFails_EndsTheDialogue()
    {
        // Arrange
        var (runner, log) = CreateRunner("Gold: {$gold}");

        // Act
        runner.Start();

        // Assert
        runner.IsRunning.ShouldBeFalse();
        log.ShouldBe(["started Start", "node Start", "ended"]);

        runner.Free();
    }

    [TestCase]
    public void Start_UsesTranslationsAndFallsBack()
    {
        // Arrange
        var translation = new Translation { Locale = TranslationServer.GetLocale() };
        translation.AddMessage("test_greet", "Bonjour, {$name}!");
        TranslationServer.AddTranslation(translation);
        var (runner, log) = CreateRunner(
            "Hello, {$name}! #line:test_greet\nUntranslated. #line:test_none"
        );
        runner.SetVariable("name", "Ada");

        // Act
        runner.Start();
        runner.Advance();

        // Assert
        log[2].ShouldBe("line |Bonjour, Ada!|line:test_greet");
        log[3].ShouldBe("line |Untranslated.|line:test_none");

        TranslationServer.RemoveTranslation(translation);
        runner.Free();
    }

    [TestCase]
    public void RegisterFunctionAndCallable_AreCallableFromTheScript()
    {
        // Arrange
        var (runner, log) = CreateRunner("{twice(4)} {shout(\"hi\")}");
        runner.RegisterFunction("twice", (int value) => value * 2);
        runner.RegisterCallable("shout", Callable.From((string text) => text.ToUpperInvariant()));

        // Act
        runner.Start();

        // Assert
        log[2].ShouldBe("line |8 HI|");

        runner.Free();
    }

    [TestCase]
    public void Variables_WhenOverridden_ComeFromTheGame()
    {
        // Arrange
        var runner = new InventoryDialogueRunner().With(
            DialogueRunner.PropertyName.Graph,
            DialogueGraph.FromSource("<<set $gold to $gold + 5>>\nYou have {$gold}.")
        );
        var lines = new List<string>();
        runner.LineStarted += (_, text, _) => lines.Add(text);

        // Act
        runner.Start();

        // Assert
        lines.ShouldBe(["You have 105."]);
        runner.Gold.ShouldBe(105);

        runner.Free();
    }

    [TestCase]
    public void SaveAndLoad_RestoreVariablesAndVisits()
    {
        // Arrange
        var (runner, _) = CreateRunner(
            "<<set $met to true>>\n<<set $name to \"Bo\">>\n<<set $gold to 2.5>>"
        );
        runner.Start();
        var data = ((ISaveable)runner).Save();
        var (restored, _) = CreateRunner();

        // Act
        restored.SetVariable("stale", 1);
        ((ISaveable)restored).Load(data);

        // Assert
        restored.GetVariable("met").AsBool().ShouldBeTrue();
        restored.GetVariable("name").AsString().ShouldBe("Bo");
        restored.GetVariable("gold").AsDouble().ShouldBe(2.5);
        restored.GetVariable("stale").VariantType.ShouldBe(Variant.Type.Nil);
        restored.GetVisitCount("Start").ShouldBe(1);

        runner.Free();
        restored.Free();
    }

    [TestCase]
    public void SetVariable_WithAnUnsupportedType_IsIgnored()
    {
        // Arrange
        var (runner, _) = CreateRunner();

        // Act
        runner.SetVariable("where", Vector2.One);

        // Assert
        runner.GetVariable("where").VariantType.ShouldBe(Variant.Type.Nil);

        runner.Free();
    }

    [TestCase]
    public async Task WaitCommand_PausesThenContinues()
    {
        // Arrange
        var (runner, log) = CreateRunner("<<wait 0.05>>\nLater.");
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(runner);

        // Act
        runner.Start();
        var waiting = runner.IsWaiting;
        await TestWait.Until(() => !runner.IsWaiting);

        // Assert
        waiting.ShouldBeTrue();
        log.ShouldBe(["started Start", "node Start", "line |Later.|"]);

        runner.Free();
    }
}
