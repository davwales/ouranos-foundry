using System;
using System.Collections.Generic;
using System.Linq;
using GdUnit4;
using Ouranos.Foundry.Features.Dialogue.Types;
using Ouranos.Foundry.Features.Dialogue.Utils;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Dialogue;

[TestSuite]
public class DialogueSessionTests
{
    private static DialogueSession CreateSession(string source, DialogueHost? host = null)
    {
        var program = DialogueCompiler.Compile(source);
        program.Errors.ShouldBeEmpty();
        return new DialogueSession(program, host ?? new DialogueHost());
    }

    // Runs the dialogue to the end, picking choices by index in order, and records each step.
    private static List<string> Play(
        DialogueSession session,
        string node = "Start",
        params int[] picks
    )
    {
        var log = new List<string>();
        var pending = new Queue<int>(picks);
        var step = session.Start(node);
        while (step != DialogueStep.Ended)
        {
            switch (step)
            {
                case DialogueStep.Line:
                    var line = session.CurrentLine!;
                    log.Add(line.Speaker.Length > 0 ? $"{line.Speaker}: {line.Text}" : line.Text);
                    step = session.Continue();
                    break;
                case DialogueStep.Event:
                    log.Add(
                        $"<{session.CurrentEvent!.Name} {string.Join("|", session.CurrentEvent.Args)}>"
                    );
                    step = session.Continue();
                    break;
                default:
                    log.Add(
                        "["
                            + string.Join(
                                ", ",
                                session.CurrentChoices.Select(choice =>
                                    choice.IsAvailable ? choice.Text : $"({choice.Text})"
                                )
                            )
                            + "]"
                    );
                    step = session.Choose(pending.Dequeue());
                    break;
            }
        }

        return log;
    }

    private static List<string> Play(string source, params int[] picks)
    {
        return Play(CreateSession(source), "Start", picks);
    }

    [TestCase]
    public void Start_ShowsLinesWithSpeakers()
    {
        // Act
        var log = Play("Guard: Halt!\nThe wind howls.\nIt's 5:30.");

        // Assert
        log.ShouldBe(["Guard: Halt!", "The wind howls.", "It's 5:30."]);
    }

    [TestCase]
    public void Start_ReadsTagsAndLineIds()
    {
        // Arrange
        var session = CreateSession("Guard: Halt! #line:guard_halt #angry\nI'm \\#1.");

        // Act
        session.Start("Start");
        var first = session.CurrentLine!;
        session.Continue();
        var second = session.CurrentLine!;

        // Assert
        first.Text.ShouldBe("Halt!");
        first.Tags.ShouldBe(["line:guard_halt", "angry"]);
        first.LineId.ShouldBe("guard_halt");
        second.Text.ShouldBe("I'm #1.");
        second.Tags.ShouldBeEmpty();
    }

    [TestCase]
    public void Start_Interpolates()
    {
        // Arrange
        var host = new DialogueHost();
        host.SetVariable("gold", 12);
        host.SetVariable("name", "Ada");

        // Act
        var log = Play(
            CreateSession(
                "{$name} has {$gold} gold, {$gold * 2 + 0.5} doubled. \\{literal\\}",
                host
            )
        );

        // Assert
        log.ShouldBe(["Ada has 12 gold, 24.5 doubled. {literal}"]);
    }

    [TestCase]
    public void Choose_RunsTheChosenBodyThenContinues()
    {
        // Arrange
        const string source = """
            Who goes there?
            -> A friend.
                Pass, friend.
            -> An enemy!
                Guards!
                -> Fight
                -> Flee
                    You run.
            The end.
            """;

        // Act
        var friend = Play(source, 0);
        var flee = Play(source, 1, 1);

        // Assert
        friend.ShouldBe(["Who goes there?", "[A friend., An enemy!]", "Pass, friend.", "The end."]);
        flee.ShouldBe([
            "Who goes there?",
            "[A friend., An enemy!]",
            "Guards!",
            "[Fight, Flee]",
            "You run.",
            "The end.",
        ]);
    }

    [TestCase]
    public void Choose_MarksOptionsWhoseConditionFailsUnavailable()
    {
        // Arrange
        var host = new DialogueHost();
        host.SetVariable("gold", 5);
        var session = CreateSession("-> Bribe <<if $gold >= 10>> #costly\n-> Leave", host);

        // Act
        session.Start("Start");

        // Assert
        session
            .CurrentChoices.Select(choice => (choice.Index, choice.Text, choice.IsAvailable))
            .ShouldBe([(0, "Bribe", false), (1, "Leave", true)]);
        session.CurrentChoices[0].Tags.ShouldBe(["costly"]);
        Should.Throw<ArgumentOutOfRangeException>(() => session.Choose(0));
    }

    [TestCase]
    public void Start_WhenNoOptionIsAvailable_SkipsTheChoice()
    {
        // Act
        var log = Play("-> A <<if false>>\n-> B <<if 1 > 2>>\nAfter.");

        // Assert
        log.ShouldBe(["After."]);
    }

    [TestCase]
    public void Start_FollowsIfElseifElse()
    {
        // Arrange
        const string source = """
            <<if $gold >= 10>>
                Rich.
            <<elseif $gold > 0>>
                Some.
            <<else>>
                Broke.
            <<endif>>
            """;

        // Act
        string Run(int gold)
        {
            var host = new DialogueHost();
            host.SetVariable("gold", gold);
            return Play(CreateSession(source, host)).Single();
        }

        // Assert
        Run(20).ShouldBe("Rich.");
        Run(5).ShouldBe("Some.");
        Run(0).ShouldBe("Broke.");
    }

    [TestCase]
    public void Start_SupportsNestedIfsInsideOptions()
    {
        // Arrange
        const string source = """
            <<declare $met = false>>
            -> Talk
                <<if $met>>
                    Again?
                <<else>>
                    Nice to meet you.
                    <<set $met to true>>
                <<endif>>
            <<jump Start>>
            """;
        var session = CreateSession(source);

        // Act
        session.Start("Start");
        session.Choose(0);
        var first = session.CurrentLine!.Text;
        session.Continue();
        session.Choose(0);
        var second = session.CurrentLine!.Text;

        // Assert
        first.ShouldBe("Nice to meet you.");
        second.ShouldBe("Again?");
    }

    [TestCase]
    public void Start_JumpsBetweenNodesAndStops()
    {
        // Arrange
        const string source = """
            title: Start
            ---
            One.
            <<jump Second>>
            Never.
            ===
            title: Second
            ---
            Two.
            <<stop>>
            Never.
            ===
            """;
        var session = CreateSession(source);
        var nodes = new List<string>();
        session.NodeStarted += nodes.Add;

        // Act
        var log = Play(session);

        // Assert
        log.ShouldBe(["One.", "Two."]);
        nodes.ShouldBe(["Start", "Second"]);
        session.CurrentNode.ShouldBe("");
    }

    [TestCase]
    public void Visited_CountsNodesThatWereLeft()
    {
        // Arrange
        const string source = """
            title: Start
            ---
            {visited("Start")} {visited_count("Start")} {visited("Other")}
            ===
            title: Other
            ---
            Other.
            ===
            """;
        var host = new DialogueHost();
        var session = CreateSession(source, host);

        // Act
        var first = Play(session).Single();
        var second = Play(session).Single();
        Play(session, "Other");

        // Assert
        first.ShouldBe("false 0 false");
        second.ShouldBe("true 1 false");
        host.VisitCounts.ShouldBe(new Dictionary<string, int> { ["Start"] = 2, ["Other"] = 1 });
    }

    [TestCase]
    public void Declare_SetsOnlyVariablesWithoutAValue()
    {
        // Arrange
        var host = new DialogueHost();
        host.SetVariable("gold", 3);
        var session = CreateSession(
            "<<declare $gold = 10>>\n<<declare $name = \"Bo\" as String>>\n{$gold} {$name}",
            host
        );

        // Act
        var log = Play(session);

        // Assert
        log.ShouldBe(["3 Bo"]);
    }

    [TestCase]
    public void Set_AssignsWithToOrEquals()
    {
        // Arrange
        var host = new DialogueHost();
        var session = CreateSession(
            "<<set $a to 2>>\n<<set $b = $a * 3>>\n<<set $c to \"x\" + $b>>",
            host
        );

        // Act
        Play(session);

        // Assert
        host.Variables["a"].ShouldBe((DialogueValue)2);
        host.Variables["b"].ShouldBe((DialogueValue)6);
        host.Variables["c"].ShouldBe((DialogueValue)"x6");
    }

    [TestCase]
    public void Set_WhenTheTypeChanges_ThrowsWithNodeAndLine()
    {
        // Arrange
        var session = CreateSession("Hi.\n<<set $gold to 1>>\n<<set $gold to \"lots\">>");
        session.Start("Start");

        // Act
        var error = Should.Throw<DialogueException>(() => session.Continue());

        // Assert
        error
            .ToString()
            .ShouldBe(
                "Start, line 3: $gold holds a number; it can't be set to the string \"lots\"."
            );
        session.IsRunning.ShouldBeFalse();
    }

    [TestCase]
    public void Start_WhenAVariableIsUnset_ThrowsWithAHint()
    {
        // Arrange
        var session = CreateSession("You have {$gold}.");

        // Act
        var error = Should.Throw<DialogueException>(() => session.Start("Start"));

        // Assert
        error.Line.ShouldBe(1);
        error.Message.ShouldContain("$gold has no value. Declare it with <<declare $gold");
    }

    [TestCase]
    public void Events_CarryInterpolatedArguments()
    {
        // Arrange
        var host = new DialogueHost();
        host.SetVariable("n", 3);

        // Act
        var log = Play(
            CreateSession("<<shake 2 \"big boom\" {$n + 1}>>\n<<fade_out>>\nDone.", host)
        );

        // Assert
        log.ShouldBe(["<shake 2|big boom|4>", "<fade_out >", "Done."]);
    }

    [TestCase]
    public void Functions_AreCalledWithConvertedArguments()
    {
        // Arrange
        var host = new DialogueHost();
        host.RegisterFunction("has_item", (string id, int count = 1) => id == "key" && count <= 2);
        host.RegisterFunction("double", (double value) => value * 2);

        // Act
        var log = Play(
            CreateSession("{has_item(\"key\")} {has_item(\"key\", 3)} {double(1.5)}", host)
        );

        // Assert
        log.ShouldBe(["true false 3"]);
    }

    [TestCase]
    public void Functions_WithTheWrongArgumentCount_Throw()
    {
        // Arrange
        var host = new DialogueHost();
        host.RegisterFunction("one", (int value) => value);
        var session = CreateSession("{one()}", host);

        // Act
        var error = Should.Throw<DialogueException>(() => session.Start("Start"));

        // Assert
        error.Message.ShouldBe("one() takes 1 arguments, not 0.");
    }

    [TestCase]
    public void Functions_WhenUnknown_Throw()
    {
        // Arrange
        var session = CreateSession("{nope()}");

        // Act
        var error = Should.Throw<DialogueException>(() => session.Start("Start"));

        // Assert
        error.Message.ShouldContain("Unknown function 'nope'");
    }

    [TestCase]
    public void RegisterFunction_WithAnUnsupportedSignature_Throws()
    {
        // Arrange
        var host = new DialogueHost();

        // Act & Assert
        Should.Throw<ArgumentException>(() =>
            host.RegisterFunction("bad", (object value) => value)
        );
    }

    [TestCase]
    public void Localize_ReplacesTheTextOfLinesAndOptions()
    {
        // Arrange
        var host = new DialogueHost
        {
            Localizer = id =>
                id switch
                {
                    "hi" => "Hallo {$name}!",
                    "go" => "Gehen",
                    _ => null,
                },
        };
        host.SetVariable("name", "Ada");

        // Act
        var log = Play(
            CreateSession(
                "Hello {$name}! #line:hi\nUntranslated. #line:other\n-> Go #line:go",
                host
            ),
            "Start",
            0
        );

        // Assert
        log.ShouldBe(["Hallo Ada!", "Untranslated.", "[Gehen]"]);
    }

    [TestCase]
    public void Start_WithAnEndlessLoop_Throws()
    {
        // Arrange
        var session = CreateSession("title: Start\n---\n<<jump Start>>\n===");

        // Act & Assert
        Should
            .Throw<DialogueException>(() => session.Start("Start"))
            .Message.ShouldContain("endless");
    }

    [TestCase]
    public void Start_WithErrorsOrAnUnknownNode_Throws()
    {
        // Arrange
        var broken = new DialogueSession(
            DialogueCompiler.Compile("<<jump Nowhere>>"),
            new DialogueHost()
        );
        var session = CreateSession("Hi.");

        // Act & Assert
        Should
            .Throw<ArgumentException>(() => broken.Start("Start"))
            .Message.ShouldContain("no node called 'Nowhere'");
        Should.Throw<ArgumentException>(() => session.Start("Missing"));
    }

    [TestCase]
    public void Continue_AtTheWrongStep_Throws()
    {
        // Arrange
        var session = CreateSession("-> A");
        session.Start("Start");

        // Act & Assert
        Should.Throw<InvalidOperationException>(() => session.Continue());
    }

    [TestCase]
    public void Stop_EndsAndMarksTheNodeVisited()
    {
        // Arrange
        var host = new DialogueHost();
        var session = CreateSession("One.\nTwo.", host);
        session.Start("Start");

        // Act
        session.Stop();

        // Assert
        session.Step.ShouldBe(DialogueStep.Ended);
        session.CurrentLine.ShouldBeNull();
        host.GetVisitCount("Start").ShouldBe(1);
    }
}
