#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using Ouranos.Foundry.Features.Dialogue.Types;
using Kind = Ouranos.Foundry.Features.Dialogue.Types.DialogueStatement.Kind;

namespace Ouranos.Foundry.Features.Dialogue.Utils;

/// <summary>
/// Compiles a dialogue script, written in a subset of Yarn Spinner's syntax, into a
/// <c>DialogueProgram</c>. See the feature README for the supported syntax. Never throws:
/// problems are returned in <c>DialogueProgram.Errors</c>, each with its line number.
/// </summary>
public static partial class DialogueCompiler
{
    /// <summary>The node a script without <c>title:</c> headers is compiled into.</summary>
    public const string DefaultNodeName = "Start";

    /// <param name="source">The script.</param>
    /// <param name="sourceName">Names the script in error messages, e.g. its file path.</param>
    public static DialogueProgram Compile(string source, string sourceName = "dialogue")
    {
        return new Compilation(sourceName).Run(source);
    }

    // Yarn Spinner commands this subset doesn't implement; they'd otherwise become events.
    private static readonly HashSet<string> UnsupportedCommands =
    [
        "once",
        "endonce",
        "detour",
        "return",
        "enum",
        "case",
        "endenum",
        "local",
    ];

    private readonly record struct BodyLine(int Indent, string Text, int Number);

    private sealed class Compilation(string sourceName)
    {
        private readonly List<string> _errors = [];
        private readonly List<string> _titles = [];
        private readonly Dictionary<string, IReadOnlyList<string>> _tags = [];
        private readonly Dictionary<string, IReadOnlyList<DialogueStatement>> _nodes = [];
        private readonly List<DialogueStatement> _declarations = [];

        // Node references to check once every node is known: (name, line).
        private readonly List<(string Name, int Line)> _references = [];

        // The node being compiled.
        private List<BodyLine> _lines = [];
        private int _position;

        public DialogueProgram Run(string source)
        {
            var lines = source.Replace("\r\n", "\n").Split('\n');
            if (lines.All(IsBlank))
            {
                Error(1, "The script is empty.");
            }
            else if (!lines.Any(line => line.Trim() == "---"))
            {
                CompileNode(DefaultNodeName, [], lines, 0);
            }
            else
            {
                SplitNodes(lines);
            }

            foreach (var (name, line) in _references.Where(r => !_nodes.ContainsKey(r.Name)))
            {
                Error(line, $"There's no node called '{name}'.");
            }

            return new DialogueProgram
            {
                Source = sourceName,
                Errors = _errors,
                NodeNames = _titles,
                NodeTags = _tags,
                Nodes = _nodes,
                Declarations = _declarations,
            };
        }

        private void SplitNodes(string[] lines)
        {
            var i = 0;
            while (i < lines.Length)
            {
                // Header: "key: value" lines up to "---".
                string? title = null;
                string[] tags = [];
                var headerStart = i;
                for (; i < lines.Length && lines[i].Trim() != "---"; i++)
                {
                    var header = StripComment(lines[i]).Trim();
                    var colon = header.IndexOf(':');
                    var key = colon < 0 ? "" : header[..colon].Trim();
                    var value = header[(colon + 1)..].Trim();
                    if (header.Length > 0 && colon < 0)
                    {
                        Error(
                            i + 1,
                            $"Expected a header such as 'title: Start' or '---', found '{header}'."
                        );
                    }
                    else if (key == "title")
                    {
                        title = value;
                        if (!NodeNamePattern().IsMatch(value))
                        {
                            Error(
                                i + 1,
                                $"'{value}' is not a valid node title: use letters, digits, '_' and '.'."
                            );
                        }
                    }
                    else if (key == "when")
                    {
                        Error(i + 1, "Node groups ('when:' headers) aren't supported.");
                    }
                    else if (key == "tags")
                    {
                        tags = value.Split(' ', StringSplitOptions.RemoveEmptyEntries);
                    }
                }

                if (i >= lines.Length)
                {
                    // Trailing blank lines or comments after the last node are fine.
                    if (!lines[headerStart..].All(IsBlank))
                    {
                        Error(headerStart + 1, "A node header must end with '---'.");
                    }

                    return;
                }

                var bodyStart = ++i;
                var end = Array.FindIndex(lines, bodyStart, line => line.Trim() == "===");
                i = end < 0 ? lines.Length : end;
                if (title is null)
                {
                    Error(bodyStart, "This node has no 'title:' header.");
                }
                else if (_nodes.ContainsKey(title))
                {
                    Error(headerStart + 1, $"There's already a node called '{title}'.");
                }
                else
                {
                    CompileNode(title, tags, lines[bodyStart..i], bodyStart);
                }

                i++; // Skip "===".
            }
        }

        private void CompileNode(string title, string[] tags, string[] lines, int firstIndex)
        {
            _lines = [];
            for (var i = 0; i < lines.Length; i++)
            {
                var text = StripComment(lines[i]);
                var trimmed = text.TrimStart();
                if (trimmed.Length > 0)
                {
                    var indent = text[..^trimmed.Length].Sum(c => c == '\t' ? 4 : 1);
                    _lines.Add(new BodyLine(indent, trimmed.TrimEnd(), firstIndex + i + 1));
                }
            }

            _position = 0;
            _titles.Add(title);
            _tags[title] = tags;
            _nodes[title] = ParseBlock(0);
        }

        // Statements until a dedent below minIndent or, inside an <<if>>, its next keyword.
        private List<DialogueStatement> ParseBlock(int minIndent, bool inIf = false)
        {
            var block = new List<DialogueStatement>();
            while (_position < _lines.Count && _lines[_position].Indent >= minIndent)
            {
                var line = _lines[_position];
                var keyword = CommandKeyword(line.Text);
                if (keyword is "elseif" or "else" or "endif" && inIf)
                {
                    break;
                }

                if (line.Text.StartsWith("->"))
                {
                    block.Add(ParseOptions(line.Indent));
                    continue;
                }

                _position++;
                if (keyword is "elseif" or "else" or "endif")
                {
                    Error(line.Number, $"<<{keyword}>> without a matching <<if>>.");
                }
                else if (line.Text.StartsWith("=>"))
                {
                    Error(line.Number, "Line groups ('=>') aren't supported.");
                }
                else if (keyword is not null && UnsupportedCommands.Contains(keyword))
                {
                    Error(line.Number, $"<<{keyword}>> isn't supported.");
                }
                else if (keyword is null)
                {
                    var (text, tags, lineId) = SplitTags(line.Text);
                    var speaker = SpeakerPattern().Match(text);
                    block.Add(
                        new DialogueStatement(Kind.Line, line.Number)
                        {
                            Name = speaker.Groups[1].Value.Trim(),
                            Text = Text(text[speaker.Length..].Trim(), line.Number),
                            Tags = tags,
                            LineId = lineId,
                        }
                    );
                }
                else if (ParseCommand(line, keyword, minIndent) is { } statement)
                {
                    block.Add(statement);
                }
            }

            return block;
        }

        // Every "->" line at this indent is one choice; each option's body is indented deeper.
        private DialogueStatement ParseOptions(int indent)
        {
            var first = _lines[_position].Number;
            var options = new List<DialogueStatement>();
            while (
                _position < _lines.Count
                && _lines[_position].Indent == indent
                && _lines[_position].Text.StartsWith("->")
            )
            {
                var line = _lines[_position++];
                var (text, tags, lineId) = SplitTags(line.Text[2..].Trim());
                Func<DialogueSession, object>? condition = null;
                var conditionStart = text.LastIndexOf("<<if ", StringComparison.Ordinal);
                if (text.EndsWith(">>") && conditionStart >= 0)
                {
                    condition = Expression(text[(conditionStart + 5)..^2], line.Number);
                    text = text[..conditionStart].TrimEnd();
                }

                options.Add(
                    new DialogueStatement(Kind.Option, line.Number)
                    {
                        Text = Text(text, line.Number),
                        Value = condition,
                        Tags = tags,
                        LineId = lineId,
                        Body = ParseBlock(indent + 1),
                    }
                );
            }

            return new DialogueStatement(Kind.Choice, first) { Body = options };
        }

        private DialogueStatement? ParseCommand(BodyLine line, string keyword, int minIndent)
        {
            if (CommandBody(line, keyword) is not { } body)
            {
                return null;
            }

            switch (keyword)
            {
                case "if":
                    return ParseIf(line, body, minIndent);
                case "set":
                case "declare":
                    var match = AssignmentPattern().Match(body);
                    if (!match.Success)
                    {
                        Error(line.Number, $"Expected <<{keyword} $name to value>>.");
                        return null;
                    }

                    var assignment = new DialogueStatement(
                        keyword == "set" ? Kind.Set : Kind.Declare,
                        line.Number
                    )
                    {
                        Name = match.Groups[1].Value,
                        Value = Expression(match.Groups[2].Value, line.Number),
                    };
                    if (keyword == "set")
                    {
                        return assignment;
                    }

                    _declarations.Add(assignment);
                    return null;
                case "jump":
                    if (!NodeNamePattern().IsMatch(body))
                    {
                        Error(line.Number, "<<jump>> needs a node title, e.g. <<jump Start>>.");
                        return null;
                    }

                    _references.Add((body, line.Number));
                    return new DialogueStatement(Kind.Jump, line.Number) { Name = body };
                case "stop":
                    return new DialogueStatement(Kind.Stop, line.Number);
                case "":
                    Error(line.Number, "Expected a command name after '<<'.");
                    return null;
                default:
                    return new DialogueStatement(Kind.Event, line.Number)
                    {
                        Name = keyword,
                        Args =
                        [
                            .. ArgumentPattern()
                                .Matches(body)
                                .Select(arg => Text(Unquote(arg.Value), line.Number)),
                        ],
                    };
            }
        }

        // <<if>> … [<<elseif>> …]* [<<else>> …] <<endif>>. Indentation inside is free.
        private DialogueStatement ParseIf(BodyLine ifLine, string condition, int minIndent)
        {
            var branches = new List<DialogueStatement>();
            var line = ifLine;
            var keyword = "if";
            while (true)
            {
                if (keyword != "else" && condition.Length == 0)
                {
                    Error(line.Number, $"<<{keyword}>> needs a condition.");
                }

                branches.Add(
                    new DialogueStatement(Kind.Branch, line.Number)
                    {
                        Value =
                            keyword == "else" || condition.Length == 0
                                ? null
                                : Expression(condition, line.Number),
                        Body = ParseBlock(minIndent, inIf: true),
                    }
                );

                // ParseBlock stopped at the end, at a dedent, or at <<elseif>>/<<else>>/<<endif>>.
                if (_position >= _lines.Count || _lines[_position].Indent < minIndent)
                {
                    Error(ifLine.Number, "This <<if>> has no <<endif>>.");
                    break;
                }

                var previous = keyword;
                line = _lines[_position++];
                keyword = CommandKeyword(line.Text) ?? "";
                if (keyword == "endif")
                {
                    break;
                }

                if (previous == "else")
                {
                    Error(line.Number, $"<<{keyword}>> can't follow <<else>>.");
                }

                condition = CommandBody(line, keyword) ?? "";
            }

            return new DialogueStatement(Kind.If, ifLine.Number) { Body = branches };
        }

        // The text after the keyword of "<<keyword …>>", or null (with an error) without ">>".
        private string? CommandBody(BodyLine line, string keyword)
        {
            if (!line.Text.EndsWith(">>"))
            {
                Error(line.Number, $"<<{keyword} is missing its closing '>>'.");
                return null;
            }

            return line.Text[2..^2].Trim()[keyword.Length..].Trim();
        }

        // Compiles with compile, turning a syntax error into an error at the line.
        private T Compile<T>(
            string text,
            int line,
            Func<string, ICollection<string>, T> compile,
            T fallback,
            string prefix = ""
        )
        {
            try
            {
                var visited = new List<string>();
                var compiled = compile(text, visited);
                _references.AddRange(visited.Select(node => (node, line)));
                return compiled;
            }
            catch (DialogueException e)
            {
                Error(line, prefix + e.Message);
                return fallback;
            }
        }

        private Func<DialogueSession, object> Expression(string text, int line)
        {
            return Compile(
                text,
                line,
                DialogueExpressionParser.Parse,
                _ => false,
                $"In '{text.Trim()}': "
            );
        }

        private Func<DialogueSession, string> Text(string text, int line)
        {
            return Compile(text, line, DialogueExpressionParser.ParseText, _ => "");
        }

        private void Error(int line, string message)
        {
            _errors.Add($"{sourceName}:{line}: {message}");
        }
    }

    // "<<name args>>" → "name"; null for anything else.
    private static string? CommandKeyword(string text)
    {
        var match = CommandPattern().Match(text);
        return match.Success ? match.Groups[1].Value : null;
    }

    private static bool IsBlank(string line)
    {
        return StripComment(line).Trim().Length == 0;
    }

    // Removes a "//" comment that isn't escaped or inside a string.
    private static string StripComment(string line)
    {
        return CommentPattern().Match(line).Groups[1].Value;
    }

    // Splits trailing "#tag" words off a line. "#line:id" also sets the line id.
    private static (string Text, IReadOnlyList<string> Tags, string LineId) SplitTags(string text)
    {
        var match = TagsPattern().Match(text);
        if (!match.Success)
        {
            return (text, [], "");
        }

        string[] tags =
        [
            .. match
                .Groups[2]
                .Value.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries)
                .Select(tag => tag.TrimStart('#'))
                .Where(tag => tag.Length > 0),
        ];
        var lineId = tags.FirstOrDefault(tag => tag.StartsWith("line:"))?["line:".Length..] ?? "";
        return (match.Groups[1].Value.TrimEnd(), tags, lineId);
    }

    // Removes the quotes around the quoted parts of a command argument.
    private static string Unquote(string argument)
    {
        return ArgumentPartPattern()
            .Replace(argument, part =>
                part.Value[0] != '"' ? part.Value
                : part.Value.Length > 1 && part.Value[^1] == '"' ? part.Value[1..^1]
                : part.Value[1..]
            );
    }

    private const string Quoted = @"""(?:\\.|[^""\\])*""?";
    private const string Braced = @"\{(?:" + Quoted + @"|[^}""])*\}";

    [GeneratedRegex(@"^\$(\w+)\s*(?:\bto\b|=)\s*(.+?)(?:\s+as\s+\w+)?$")]
    private static partial Regex AssignmentPattern();

    [GeneratedRegex(@"^<<\s*(\w*)")]
    private static partial Regex CommandPattern();

    [GeneratedRegex(@"^[\w.]+$")]
    private static partial Regex NodeNamePattern();

    // Everything before a "//" that isn't escaped or inside a string.
    [GeneratedRegex(@"^((?:\\.?|" + Quoted + @"|[^/""\\]|/(?!/))*)")]
    private static partial Regex CommentPattern();

    // "Name: " at the start of a line: the first ':' followed by whitespace, with no escape
    // or interpolation before it, so "It's 5:30" has no speaker.
    [GeneratedRegex(@"^((?:[^\\{:]|:(?!\s|$))+):(?:\s|$)")]
    private static partial Regex SpeakerPattern();

    // The first unescaped '#' after whitespace and outside braces starts the tags.
    [GeneratedRegex(@"^((?:\\.|\{[^}]*\}|[^\\{])*?)(?<!\S)(#.*)$")]
    private static partial Regex TagsPattern();

    // A command argument: whitespace separates them, except inside quotes or braces.
    [GeneratedRegex(@"(?:\\.|" + Quoted + "|" + Braced + @"|[^\s""])+")]
    private static partial Regex ArgumentPattern();

    [GeneratedRegex(@"\\.|" + Quoted + "|" + Braced)]
    private static partial Regex ArgumentPartPattern();
}
