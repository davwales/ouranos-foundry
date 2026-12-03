using System.Linq;
using GdUnit4;
using Ouranos.Foundry.Features.Dialogue.Utils;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Dialogue;

[TestSuite]
public class DialogueCompilerTests
{
    private static string[] ErrorsOf(string source)
    {
        return
        [
            .. DialogueCompiler
                .Compile(source, "test.yarn")
                .Errors.Select(error => error.ToString()),
        ];
    }

    [TestCase]
    public void Compile_WithHeaders_ReadsNodesInOrder()
    {
        // Arrange
        const string source = """
            title: Start
            tags: intro cave
            ---
            Hello.
            ===
            title: Next
            position: 10,20
            ---
            Bye.
            ===
            """;

        // Act
        var program = DialogueCompiler.Compile(source);

        // Assert
        program.IsValid.ShouldBeTrue();
        program.NodeNames.ShouldBe(["Start", "Next"]);
        program.GetNodeTags("Start").ShouldBe(["intro", "cave"]);
        program.GetNodeTags("Missing").ShouldBeEmpty();
    }

    [TestCase]
    public void Compile_WithoutHeaders_MakesOneStartNode()
    {
        // Act
        var program = DialogueCompiler.Compile("Guard: Halt!\nWho goes there?");

        // Assert
        program.IsValid.ShouldBeTrue();
        program.NodeNames.ShouldBe([DialogueCompiler.DefaultNodeName]);
    }

    [TestCase]
    public void Compile_WithEmptySource_ReportsIt()
    {
        // Act
        var errors = ErrorsOf("");

        // Assert
        errors.ShouldBe(["test.yarn:1: The script is empty."]);
    }

    [TestCase]
    public void Compile_WhenANodeHasNoTitle_ReportsTheSeparatorLine()
    {
        // Act
        var errors = ErrorsOf("tags: a\n---\nHi.\n===");

        // Assert
        errors.ShouldBe(["test.yarn:2: This node has no 'title:' header."]);
    }

    [TestCase]
    public void Compile_WithDuplicateTitles_ReportsTheSecond()
    {
        // Act
        var errors = ErrorsOf("title: A\n---\nHi.\n===\ntitle: A\n---\nBye.\n===");

        // Assert
        errors.ShouldBe(["test.yarn:5: There's already a node called 'A'."]);
    }

    [TestCase]
    public void Compile_WithAnInvalidTitle_ReportsIt()
    {
        // Act
        var errors = ErrorsOf("title: Two words\n---\nHi.\n===");

        // Assert
        errors
            .ShouldHaveSingleItem()
            .ShouldContain("test.yarn:1: 'Two words' is not a valid node title");
    }

    [TestCase]
    public void Compile_WhenAJumpTargetIsMissing_ReportsTheJumpLine()
    {
        // Act
        var errors = ErrorsOf("title: Start\n---\nHi.\n<<jump Nowhere>>\n===");

        // Assert
        errors.ShouldBe(["test.yarn:4: There's no node called 'Nowhere'."]);
    }

    [TestCase]
    public void Compile_WhenVisitedNamesAMissingNode_ReportsIt()
    {
        // Act
        var errors = ErrorsOf("<<if visited(\"Gate\")>>\nHi.\n<<endif>>");

        // Assert
        errors.ShouldBe(["test.yarn:1: There's no node called 'Gate'."]);
    }

    [TestCase]
    public void Compile_WhenIfHasNoEndif_ReportsTheIfLine()
    {
        // Act
        var errors = ErrorsOf("Hi.\n<<if true>>\nThere.");

        // Assert
        errors.ShouldBe(["test.yarn:2: This <<if>> has no <<endif>>."]);
    }

    [TestCase]
    public void Compile_WithAStrayEndif_ReportsIt()
    {
        // Act
        var errors = ErrorsOf("Hi.\n<<endif>>");

        // Assert
        errors.ShouldBe(["test.yarn:2: <<endif>> without a matching <<if>>."]);
    }

    [TestCase]
    public void Compile_WhenElseifFollowsElse_ReportsIt()
    {
        // Act
        var errors = ErrorsOf("<<if true>>\nA\n<<else>>\nB\n<<elseif false>>\nC\n<<endif>>");

        // Assert
        errors.ShouldBe(["test.yarn:5: <<elseif>> can't follow <<else>>."]);
    }

    [TestCase]
    public void Compile_WithAnUnclosedCommand_ReportsIt()
    {
        // Act
        var errors = ErrorsOf("<<set $a to 1");

        // Assert
        errors.ShouldBe(["test.yarn:1: <<set is missing its closing '>>'."]);
    }

    [TestCase]
    public void Compile_WithABadSet_ReportsTheExpectedForm()
    {
        // Act
        var errors = ErrorsOf("<<set gold to 1>>");

        // Assert
        errors.ShouldBe(["test.yarn:1: Expected <<set $name to value>>."]);
    }

    [TestCase]
    public void Compile_WithABadExpression_ReportsTheExpressionAndLine()
    {
        // Act
        var errors = ErrorsOf("Hi.\n<<if $gold = 10>>\nA\n<<endif>>");

        // Assert
        errors.ShouldBe(["test.yarn:2: In '$gold = 10': Use '==' (or 'is') to compare values."]);
    }

    [TestCase]
    public void Compile_WithAnUnclosedInterpolation_ReportsIt()
    {
        // Act
        var errors = ErrorsOf("You have {$gold coins.");

        // Assert
        errors.ShouldBe(["test.yarn:1: '{' has no closing '}'."]);
    }

    [TestCase]
    public void Compile_WithABareWordInAnExpression_ExplainsTheSyntax()
    {
        // Act
        var errors = ErrorsOf("<<if gold > 1>>\nA\n<<endif>>");

        // Assert
        errors
            .ShouldHaveSingleItem()
            .ShouldContain("Unknown name 'gold'. Variables start with '$'");
    }

    [TestCase]
    public void Compile_WithSeveralErrors_ReportsEach()
    {
        // Act
        var errors = ErrorsOf("title: Start\n---\n<<jump A>>\n<<set $x>>\n===");

        // Assert
        errors.Length.ShouldBe(2);
    }

    [TestCase]
    public void Compile_WithCommentsAndBlankLines_IgnoresThem()
    {
        // Arrange
        const string source = """
            // A comment before the node.
            title: Start // the first node
            ---

            Hi. // trailing comment
            // a whole-line comment
            ===
            """;

        // Act
        var program = DialogueCompiler.Compile(source);

        // Assert
        program.IsValid.ShouldBeTrue();
    }

    [TestCase]
    public void Compile_WithUnsupportedYarnSyntax_ReportsEachLine()
    {
        // Act
        var errors = ErrorsOf(
            "title: Start\nwhen: once\n---\n=> A\n<<once>>\nHi.\n<<endonce>>\n<<detour Start>>\n==="
        );

        // Assert
        errors.ShouldBe([
            "test.yarn:2: Node groups ('when:' headers) aren't supported.",
            "test.yarn:4: Line groups ('=>') aren't supported.",
            "test.yarn:5: <<once>> isn't supported.",
            "test.yarn:7: <<endonce>> isn't supported.",
            "test.yarn:8: <<detour>> isn't supported.",
        ]);
    }
}
