using System;
using GdUnit4;
using Ouranos.Foundry.Features.Dialogue.Types;
using Ouranos.Foundry.Features.Dialogue.Utils;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Dialogue;

[TestSuite]
public class DialogueExpressionParserTests
{
    private static DialogueValue Evaluate(string expression, DialogueHost? host = null)
    {
        host ??= new DialogueHost();
        host.SetVariable("gold", 10);
        host.SetVariable("name", "Ada");
        host.SetVariable("brave", true);
        return DialogueExpressionParser.Parse(expression)(host);
    }

    [TestCase]
    public void Parse_Literals_EvaluateToTheirValues()
    {
        // Assert
        Evaluate("42").ShouldBe((DialogueValue)42);
        Evaluate("2.5").ShouldBe((DialogueValue)2.5);
        Evaluate("\"say \\\"hi\\\"\"").ShouldBe((DialogueValue)"say \"hi\"");
        Evaluate("true").ShouldBe((DialogueValue)true);
        Evaluate("false").ShouldBe((DialogueValue)false);
    }

    [TestCase]
    public void Parse_Arithmetic_FollowsPrecedence()
    {
        // Assert
        Evaluate("1 + 2 * 3").ShouldBe((DialogueValue)7);
        Evaluate("(1 + 2) * 3").ShouldBe((DialogueValue)9);
        Evaluate("10 - 4 - 3").ShouldBe((DialogueValue)3);
        Evaluate("-$gold + 7 % 4").ShouldBe((DialogueValue)(-7));
        Evaluate("$gold / 4").ShouldBe((DialogueValue)2.5);
    }

    [TestCase]
    public void Parse_Comparisons_AcceptSymbolsAndWords()
    {
        // Assert
        Evaluate("$gold >= 10").ShouldBe((DialogueValue)true);
        Evaluate("$gold gt 10").ShouldBe((DialogueValue)false);
        Evaluate("$gold lte 10 and $gold < 11").ShouldBe((DialogueValue)true);
        Evaluate("$name == \"Ada\"").ShouldBe((DialogueValue)true);
        Evaluate("$name is \"Bo\"").ShouldBe((DialogueValue)false);
        Evaluate("$name neq \"Bo\"").ShouldBe((DialogueValue)true);
        Evaluate("$gold eq 10").ShouldBe((DialogueValue)true);
    }

    [TestCase]
    public void Parse_Logic_FollowsPrecedence()
    {
        // Assert
        Evaluate("true or false and false").ShouldBe((DialogueValue)true);
        Evaluate("not $brave or true").ShouldBe((DialogueValue)true);
        Evaluate("!($brave || false)").ShouldBe((DialogueValue)false);
        Evaluate("true xor true").ShouldBe((DialogueValue)false);
        Evaluate("$gold > 5 && $brave").ShouldBe((DialogueValue)true);
    }

    [TestCase]
    public void Parse_And_ShortCircuits()
    {
        // Assert: the right side would throw for an unset variable.
        Evaluate("false and $unset").ShouldBe((DialogueValue)false);
        Evaluate("true or $unset").ShouldBe((DialogueValue)true);
    }

    [TestCase]
    public void Parse_Plus_ConcatenatesStrings()
    {
        // Assert
        Evaluate("\"Hi \" + $name").ShouldBe((DialogueValue)"Hi Ada");
        Evaluate("$name + $gold").ShouldBe((DialogueValue)"Ada10");
    }

    [TestCase]
    public void Evaluate_WithMismatchedTypes_Throws()
    {
        // Assert
        Should
            .Throw<DialogueException>(() => Evaluate("$gold and true"))
            .Message.ShouldBe("Expected a bool, got the number 10.");
        Should
            .Throw<DialogueException>(() => Evaluate("$name > 3"))
            .Message.ShouldBe("Expected a number, got the string \"Ada\".");
        Should
            .Throw<DialogueException>(() => Evaluate("$name == 3"))
            .Message.ShouldBe("Can't compare the string \"Ada\" with the number 3.");
        Should
            .Throw<DialogueException>(() => Evaluate("1 / 0"))
            .Message.ShouldBe("Division by zero.");
    }

    [TestCase]
    public void Evaluate_WithAnUnsetVariable_Throws()
    {
        // Assert
        Should
            .Throw<DialogueException>(() => Evaluate("$missing"))
            .Message.ShouldStartWith("$missing has no value.");
    }

    [TestCase]
    public void Parse_InvalidSyntax_Throws()
    {
        // Assert
        Should
            .Throw<FormatException>(() => DialogueExpressionParser.Parse(""))
            .Message.ShouldBe("Expected an expression.");
        Should
            .Throw<FormatException>(() => DialogueExpressionParser.Parse("(1 + 2"))
            .Message.ShouldBe("Expected ')' before the end.");
        Should
            .Throw<FormatException>(() => DialogueExpressionParser.Parse("1 2"))
            .Message.ShouldBe("Unexpected '2'.");
        Should
            .Throw<FormatException>(() => DialogueExpressionParser.Parse("1 +"))
            .Message.ShouldBe("The expression ends too early.");
        Should
            .Throw<FormatException>(() => DialogueExpressionParser.Parse("\"open"))
            .Message.ShouldBe("A string has no closing '\"'.");
        Should
            .Throw<FormatException>(() => DialogueExpressionParser.Parse("1 @ 2"))
            .Message.ShouldBe("Unexpected character '@'.");
        Should
            .Throw<FormatException>(() => DialogueExpressionParser.Parse("visited()"))
            .Message.ShouldBe("visited() takes one node name.");
    }
}
