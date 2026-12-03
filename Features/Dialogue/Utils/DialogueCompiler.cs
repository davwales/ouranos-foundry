#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using Ouranos.Foundry.Features.Dialogue.Types;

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
        return new Compilation(source, sourceName).Run();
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

    [GeneratedRegex(@"^\$(\w+)\s*(?:\bto\b|=)\s*(.+?)(?:\s+as\s+\w+)?$")]
    private static partial Regex AssignmentPattern();

    [GeneratedRegex(@"^[\w.]+$")]
    private static partial Regex NodeNamePattern();

    private readonly record struct BodyLine(int Indent, string Text, int Number);

    private sealed class Compilation(string source, string sourceName)
    {
        private readonly List<DialogueError> _errors = [];
        private readonly List<(
            string,
            IReadOnlyList<string>,
            IReadOnlyList<DialogueInstruction>
        )> _nodes = [];
        private readonly List<(string, DialogueExpression, int)> _declarations = [];

        // Node references to check once every node is known: (name, line).
        private readonly List<(string Name, int Line)> _nodeReferences = [];

        // Per node.
        private List<BodyLine> _lines = [];
        private int _position;
        private List<DialogueInstruction> _code = [];
        private List<int> _labels = [];

        public DialogueProgram Run()
        {
            var lines = source.Replace("\r\n", "\n").Split('\n');
            if (!lines.Any(line => StripComment(line).Trim().Length > 0))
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

            var titles = _nodes.Select(node => node.Item1).ToHashSet();
            foreach (
                var (name, line) in _nodeReferences.Where(reference =>
                    !titles.Contains(reference.Name)
                )
            )
            {
                Error(line, $"There's no node called '{name}'.");
            }

            return new DialogueProgram(_errors, _nodes, _declarations);
        }

        private void SplitNodes(string[] lines)
        {
            var i = 0;
            while (i < lines.Length)
            {
                // Header: "key: value" lines up to "---".
                string? title = null;
                IReadOnlyList<string> tags = [];
                var headerStart = i;
                for (; i < lines.Length && lines[i].Trim() != "---"; i++)
                {
                    var header = StripComment(lines[i]).Trim();
                    if (header.Length == 0)
                    {
                        continue;
                    }

                    var colon = header.IndexOf(':');
                    if (colon < 0)
                    {
                        Error(
                            i + 1,
                            $"Expected a header such as 'title: Start' or '---', found '{header}'."
                        );
                        continue;
                    }

                    var key = header[..colon].Trim();
                    var value = header[(colon + 1)..].Trim();
                    if (key == "title")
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
                    if (lines[headerStart..].Any(line => StripComment(line).Trim().Length > 0))
                    {
                        Error(headerStart + 1, "A node header must end with '---'.");
                    }

                    return;
                }

                var separator = i + 1;
                var bodyStart = ++i;
                while (i < lines.Length && lines[i].Trim() != "===")
                {
                    i++;
                }

                if (title is null)
                {
                    Error(separator, "This node has no 'title:' header.");
                }
                else if (_nodes.Any(node => node.Item1 == title))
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

        private void CompileNode(
            string title,
            IReadOnlyList<string> tags,
            string[] lines,
            int firstIndex
        )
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
            _code = [];
            _labels = [];
            ParseBlock(0, inIf: false);

            foreach (var instruction in _code)
            {
                if (
                    instruction.Op
                    is DialogueOpCode.Jump
                        or DialogueOpCode.JumpIfFalse
                        or DialogueOpCode.Option
                )
                {
                    instruction.Target = _labels[instruction.Target];
                }
            }

            _nodes.Add((title, tags, _code));
        }

        private void ParseBlock(int minIndent, bool inIf)
        {
            while (_position < _lines.Count)
            {
                var line = _lines[_position];
                if (line.Indent < minIndent)
                {
                    return;
                }

                var keyword = CommandKeyword(line.Text);
                if (keyword is "elseif" or "else" or "endif")
                {
                    if (inIf)
                    {
                        return;
                    }

                    Error(line.Number, $"<<{keyword}>> without a matching <<if>>.");
                    _position++;
                    continue;
                }

                if (line.Text.StartsWith("=>"))
                {
                    Error(line.Number, "Line groups ('=>') aren't supported.");
                    _position++;
                }
                else if (keyword is not null && UnsupportedCommands.Contains(keyword))
                {
                    Error(line.Number, $"<<{keyword}>> isn't supported.");
                    _position++;
                }
                else if (line.Text.StartsWith("->"))
                {
                    ParseOptions(line.Indent);
                }
                else if (keyword is not null)
                {
                    ParseCommand(line, keyword, minIndent);
                }
                else
                {
                    ParseLine(line);
                }
            }
        }

        private void ParseLine(BodyLine line)
        {
            _position++;
            var (text, tags, lineId) = SplitTags(line.Text);
            var speaker = "";
            var colon = FindSpeakerColon(text);
            if (colon > 0)
            {
                speaker = text[..colon].Trim();
                text = text[(colon + 1)..].Trim();
            }

            if (Template(text, line.Number) is { } template)
            {
                Emit(
                    new DialogueInstruction(DialogueOpCode.Line, line.Number)
                    {
                        Speaker = speaker,
                        Text = template,
                        Tags = tags,
                        LineId = lineId,
                    }
                );
            }
        }

        // Every "->" line at this indent is one choice; each option's body is indented deeper.
        private void ParseOptions(int indent)
        {
            var bodies = new List<(int Label, int Start)>();
            while (
                _position < _lines.Count
                && _lines[_position].Indent == indent
                && _lines[_position].Text.StartsWith("->")
            )
            {
                var line = _lines[_position];
                var (text, tags, lineId) = SplitTags(line.Text[2..].Trim());
                DialogueExpression? condition = null;
                var conditionStart = text.LastIndexOf("<<if ", StringComparison.Ordinal);
                if (text.EndsWith(">>") && conditionStart >= 0)
                {
                    condition = Expression(text[(conditionStart + 5)..^2], line.Number);
                    text = text[..conditionStart].TrimEnd();
                }

                var label = NewLabel();
                Emit(
                    new DialogueInstruction(DialogueOpCode.Option, line.Number)
                    {
                        Text = Template(text, line.Number),
                        Tags = tags,
                        LineId = lineId,
                        Expression = condition,
                        Target = label,
                    }
                );

                _position++;
                bodies.Add((label, _position));
                while (_position < _lines.Count && _lines[_position].Indent > indent)
                {
                    _position++;
                }
            }

            var end = _position;
            var endLabel = NewLabel();
            Emit(
                new DialogueInstruction(
                    DialogueOpCode.ShowOptions,
                    _lines[bodies[0].Start - 1].Number
                )
            );
            foreach (var (label, start) in bodies)
            {
                MarkLabel(label);
                _position = start;
                ParseBlock(indent + 1, inIf: false);
                Emit(new DialogueInstruction(DialogueOpCode.Jump, 0) { Target = endLabel });
            }

            MarkLabel(endLabel);
            _position = end;
        }

        private void ParseCommand(BodyLine line, string keyword, int minIndent)
        {
            _position++;
            if (CommandBody(line, keyword) is not { } body)
            {
                return;
            }

            switch (keyword)
            {
                case "if":
                    ParseIf(line, body, minIndent);
                    break;
                case "set":
                case "declare":
                    ParseAssignment(line, keyword, body);
                    break;
                case "jump":
                    if (!NodeNamePattern().IsMatch(body))
                    {
                        Error(line.Number, "<<jump>> needs a node title, e.g. <<jump Start>>.");
                        break;
                    }

                    _nodeReferences.Add((body, line.Number));
                    Emit(
                        new DialogueInstruction(DialogueOpCode.RunNode, line.Number) { Name = body }
                    );
                    break;
                case "stop":
                    Emit(new DialogueInstruction(DialogueOpCode.Stop, line.Number));
                    break;
                case "":
                    Error(line.Number, "Expected a command name after '<<'.");
                    break;
                default:
                    var args = SplitArguments(body)
                        .Select(arg => Template(arg, line.Number))
                        .ToList();
                    Emit(
                        new DialogueInstruction(DialogueOpCode.Event, line.Number)
                        {
                            Name = keyword,
                            Args = [.. args.OfType<DialogueTextTemplate>()],
                        }
                    );
                    break;
            }
        }

        // <<if>> … [<<elseif>> …]* [<<else>> …] <<endif>>. Indentation inside is free.
        private void ParseIf(BodyLine ifLine, string condition, int minIndent)
        {
            var endLabel = NewLabel();
            var line = ifLine;
            var keyword = "if";
            while (true)
            {
                var nextLabel = NewLabel();
                if (keyword != "else")
                {
                    if (condition.Length == 0)
                    {
                        Error(line.Number, $"<<{keyword}>> needs a condition.");
                    }

                    Emit(
                        new DialogueInstruction(DialogueOpCode.JumpIfFalse, line.Number)
                        {
                            Expression =
                                condition.Length > 0 ? Expression(condition, line.Number) : null,
                            Target = nextLabel,
                        }
                    );
                }

                ParseBlock(minIndent, inIf: true);
                Emit(new DialogueInstruction(DialogueOpCode.Jump, 0) { Target = endLabel });
                MarkLabel(nextLabel);

                // ParseBlock stopped at the end, at a dedent, or at <<elseif>>/<<else>>/<<endif>>.
                if (_position >= _lines.Count || _lines[_position].Indent < minIndent)
                {
                    Error(ifLine.Number, "This <<if>> has no <<endif>>.");
                    break;
                }

                var previous = keyword;
                line = _lines[_position++];
                keyword = CommandKeyword(line.Text)!;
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

            MarkLabel(endLabel);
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

        private void ParseAssignment(BodyLine line, string keyword, string body)
        {
            var match = AssignmentPattern().Match(body);
            if (!match.Success)
            {
                Error(line.Number, $"Expected <<{keyword} $name to value>>.");
                return;
            }

            var name = match.Groups[1].Value;
            if (Expression(match.Groups[2].Value, line.Number) is not { } value)
            {
                return;
            }

            if (keyword == "declare")
            {
                _declarations.Add((name, value, line.Number));
            }
            else
            {
                Emit(
                    new DialogueInstruction(DialogueOpCode.Set, line.Number)
                    {
                        Name = name,
                        Expression = value,
                    }
                );
            }
        }

        private DialogueExpression? Expression(string text, int line)
        {
            try
            {
                var visited = new List<string>();
                var expression = DialogueExpressionParser.Parse(text, visited);
                _nodeReferences.AddRange(visited.Select(node => (node, line)));
                return expression;
            }
            catch (FormatException e)
            {
                Error(line, $"In '{text.Trim()}': {e.Message}");
                return null;
            }
        }

        private DialogueTextTemplate? Template(string text, int line)
        {
            try
            {
                var visited = new List<string>();
                var template = DialogueTextTemplate.Parse(text, visited);
                _nodeReferences.AddRange(visited.Select(node => (node, line)));
                return template;
            }
            catch (FormatException e)
            {
                Error(line, e.Message);
                return null;
            }
        }

        private void Emit(DialogueInstruction instruction)
        {
            _code.Add(instruction);
        }

        private int NewLabel()
        {
            _labels.Add(-1);
            return _labels.Count - 1;
        }

        private void MarkLabel(int label)
        {
            _labels[label] = _code.Count;
        }

        private void Error(int line, string message)
        {
            _errors.Add(new DialogueError(sourceName, line, message));
        }
    }

    // "<<name args>>" → "name"; null for anything else.
    private static string? CommandKeyword(string text)
    {
        if (!text.StartsWith("<<"))
        {
            return null;
        }

        var inner = text[2..].TrimStart();
        var end = 0;
        while (end < inner.Length && (char.IsLetterOrDigit(inner[end]) || inner[end] == '_'))
        {
            end++;
        }

        return inner[..end];
    }

    // Removes a "//" comment that isn't escaped or inside a string.
    private static string StripComment(string line)
    {
        var inString = false;
        for (var i = 0; i < line.Length - 1; i++)
        {
            switch (line[i])
            {
                case '\\':
                    i++;
                    break;
                case '"':
                    inString = !inString;
                    break;
                case '/' when line[i + 1] == '/' && !inString:
                    return line[..i];
            }
        }

        return line;
    }

    // Splits trailing "#tag" words off a line. "#line:id" also sets the line id.
    private static (string Text, IReadOnlyList<string> Tags, string LineId) SplitTags(string text)
    {
        var start = -1;
        var depth = 0;
        for (var i = 0; i < text.Length; i++)
        {
            var c = text[i];
            if (c == '\\')
            {
                i++;
            }
            else if (c == '{')
            {
                depth++;
            }
            else if (c == '}')
            {
                depth--;
            }
            else if (c == '#' && depth == 0 && (i == 0 || char.IsWhiteSpace(text[i - 1])))
            {
                start = i;
                break;
            }
        }

        if (start < 0)
        {
            return (text, [], "");
        }

        var tags = text[start..]
            .Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries)
            .Select(tag => tag.TrimStart('#'))
            .Where(tag => tag.Length > 0)
            .ToList();
        var lineId = tags.FirstOrDefault(tag => tag.StartsWith("line:"))?["line:".Length..] ?? "";
        return (text[..start].TrimEnd(), tags, lineId);
    }

    // The ':' after a speaker's name: the first unescaped one outside braces that is followed
    // by whitespace, so "It's 5:30" has no speaker.
    private static int FindSpeakerColon(string text)
    {
        for (var i = 0; i < text.Length; i++)
        {
            switch (text[i])
            {
                case '\\':
                case '{':
                    return -1;
                case ':' when i + 1 == text.Length || char.IsWhiteSpace(text[i + 1]):
                    return i;
            }
        }

        return -1;
    }

    // Splits command arguments on whitespace; a quoted argument may contain spaces.
    private static List<string> SplitArguments(string text)
    {
        var args = new List<string>();
        var current = new System.Text.StringBuilder();
        var inQuotes = false;
        var hasArg = false;
        for (var i = 0; i < text.Length; i++)
        {
            var c = text[i];
            if (c == '\\' && i + 1 < text.Length)
            {
                current.Append(c).Append(text[++i]);
                hasArg = true;
            }
            else if (c == '"')
            {
                inQuotes = !inQuotes;
                hasArg = true;
            }
            else if (char.IsWhiteSpace(c) && !inQuotes)
            {
                if (hasArg)
                {
                    args.Add(current.ToString());
                    current.Clear();
                    hasArg = false;
                }
            }
            else
            {
                if (c == '{')
                {
                    // Keep an interpolation whole, even if it contains spaces.
                    var end = DialogueTextTemplate.FindClosingBrace(text, i);
                    if (end > i)
                    {
                        current.Append(text, i, end - i + 1);
                        i = end;
                        hasArg = true;
                        continue;
                    }
                }

                current.Append(c);
                hasArg = true;
            }
        }

        if (hasArg)
        {
            args.Add(current.ToString());
        }

        return args;
    }
}
