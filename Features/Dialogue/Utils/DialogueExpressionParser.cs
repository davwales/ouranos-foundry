#nullable enable

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text.RegularExpressions;
using Ouranos.Foundry.Features.Dialogue.Types;

namespace Ouranos.Foundry.Features.Dialogue.Utils;

/// <summary>
/// Compiles Yarn-style expressions and <c>{expression}</c> text into delegates. Values are
/// <c>double</c>, <c>bool</c> or <c>string</c>. Precedence, lowest first: <c>or ||</c>,
/// <c>xor ^</c>, <c>and &amp;&amp;</c>, <c>== != eq neq is</c>,
/// <c>&lt; &lt;= &gt; &gt;= lt lte gt gte</c>, <c>+ -</c>, <c>* / %</c>, then unary
/// <c>not ! -</c>. Invalid syntax throws a <c>DialogueException</c>.
/// </summary>
internal sealed partial class DialogueExpressionParser
{
    private const string QuotedString = @"""(?:\\.|[^""\\])*""";

    private static readonly Dictionary<string, string> WordOperators = new()
    {
        ["or"] = "||",
        ["xor"] = "^",
        ["and"] = "&&",
        ["not"] = "!",
        ["eq"] = "==",
        ["is"] = "==",
        ["neq"] = "!=",
        ["lt"] = "<",
        ["lte"] = "<=",
        ["gt"] = ">",
        ["gte"] = ">=",
    };

    private static readonly string[][] BinaryLevels =
    [
        ["||"],
        ["^"],
        ["&&"],
        ["==", "!="],
        ["<", "<=", ">", ">="],
        ["+", "-"],
        ["*", "/", "%"],
    ];

    private readonly List<(string Kind, string Text)> _tokens = [];
    private readonly ICollection<string>? _nodes;
    private int _position;

    private DialogueExpressionParser(string text, ICollection<string>? nodes)
    {
        _nodes = nodes;
        text = text.Trim();
        for (var i = 0; i < text.Length; )
        {
            var match = TokenPattern().Match(text, i);
            if (!match.Success)
            {
                throw new DialogueException(
                    text[i..].TrimStart()[0] switch
                    {
                        '=' => "Use '==' (or 'is') to compare values.",
                        '"' => "A string has no closing '\"'.",
                        '$' => "'$' must be followed by a variable name.",
                        var c => $"Unexpected character '{c}'.",
                    }
                );
            }

            i += match.Length;
            var group = match.Groups.Values.Last(group => group.Success);
            _tokens.Add(
                group.Name == "id" && WordOperators.TryGetValue(group.Value, out var op)
                    ? ("op", op)
                    : (group.Name, group.Name == "str" ? Unescape(group.Value) : group.Value)
            );
        }

        _tokens.Add(("end", "the end"));
    }

    private (string Kind, string Text) Peek => _tokens[_position];

    /// <summary>
    /// The node names passed to <c>visited</c>/<c>visited_count</c> as literals are added to
    /// <paramref name="nodes"/>, so the compiler can check they exist.
    /// </summary>
    public static Func<DialogueSession, object> Parse(
        string text,
        ICollection<string>? nodes = null
    )
    {
        var parser = new DialogueExpressionParser(text, nodes);
        var expression = parser.ParseBinary(0);
        return parser.Peek.Kind == "end"
            ? expression
            : throw new DialogueException($"Unexpected '{parser.Peek.Text}'.");
    }

    /// <summary>
    /// Text with <c>{expression}</c> interpolation. A backslash makes the next character
    /// literal: <c>\{</c>, <c>\#</c>, <c>\\</c>.
    /// </summary>
    public static Func<DialogueSession, string> ParseText(
        string text,
        ICollection<string>? nodes = null
    )
    {
        var parts = new List<Func<DialogueSession, object>>();
        var last = 0;
        foreach (Match match in TextPattern().Matches(text))
        {
            var literal = text[last..match.Index] + match.Groups["escaped"].Value;
            parts.Add(_ => literal);
            last = match.Index + match.Length;
            if (match.Groups["expression"].Success)
            {
                parts.Add(Parse(match.Groups["expression"].Value, nodes));
            }
            else if (match.Value == "{")
            {
                throw new DialogueException("'{' has no closing '}'.");
            }
        }

        var rest = text[last..];
        return parts.Count == 0
            ? _ => rest
            : session => string.Concat(parts.Select(part => Text(part(session)))) + rest;
    }

    public static string Unescape(string text)
    {
        return EscapePattern().Replace(text, "$1");
    }

    public static double Number(object value)
    {
        return value as double? ?? throw Mismatch("a number", value);
    }

    public static bool Bool(object value)
    {
        return value as bool? ?? throw Mismatch("a bool", value);
    }

    /// <summary>The value as interpolation shows it: 3, 2.5, true, hello.</summary>
    public static string Text(object value)
    {
        return value switch
        {
            double number => number.ToString(CultureInfo.InvariantCulture),
            bool flag => flag ? "true" : "false",
            _ => value.ToString() ?? "",
        };
    }

    /// <summary>A short description for error messages, e.g. <c>the string "abc"</c>.</summary>
    public static string Describe(object value)
    {
        return value switch
        {
            double => $"the number {Text(value)}",
            bool => $"the bool {Text(value)}",
            _ => $"the string \"{value}\"",
        };
    }

    private static DialogueException Mismatch(string expected, object value)
    {
        return new DialogueException($"Expected {expected}, got {Describe(value)}.");
    }

    private Func<DialogueSession, object> ParseBinary(int level)
    {
        if (level == BinaryLevels.Length)
        {
            return ParseUnary();
        }

        var left = ParseBinary(level + 1);
        while (Peek.Kind == "op" && BinaryLevels[level].Contains(Peek.Text))
        {
            left = Binary(_tokens[_position++].Text, left, ParseBinary(level + 1));
        }

        return left;
    }

    private Func<DialogueSession, object> ParseUnary()
    {
        if (Peek is ("op", "!" or "-"))
        {
            var negate = _tokens[_position++].Text == "-";
            var operand = ParseUnary();
            return negate ? s => -Number(operand(s)) : s => !Bool(operand(s));
        }

        var (kind, text) = _tokens[_position++];
        switch (kind)
        {
            case "num":
                object number = double.Parse(text, CultureInfo.InvariantCulture);
                return _ => number;
            case "str":
                return _ => text;
            case "var":
                return s => s.GetVariable(text);
            case "id" when text is "true" or "false":
                object flag = text == "true";
                return _ => flag;
            case "id" when Peek.Text == "(":
                return ParseCall(text);
            case "id":
                throw new DialogueException(
                    $"Unknown name '{text}'. Variables start with '$', strings are quoted, and functions need '()'."
                );
            case "op" when text == "(":
                var inner = ParseBinary(0);
                Expect(")");
                return inner;
            case "end":
                throw new DialogueException(
                    _tokens.Count == 1
                        ? "Expected an expression."
                        : "The expression ends too early."
                );
            default:
                throw new DialogueException($"Unexpected '{text}'.");
        }
    }

    private Func<DialogueSession, object> ParseCall(string name)
    {
        Expect("(");
        if (
            name is "visited" or "visited_count"
            && Peek.Kind == "str"
            && _tokens[_position + 1].Text == ")"
        )
        {
            _nodes?.Add(Peek.Text);
        }

        var args = new List<Func<DialogueSession, object>>();
        while (Peek.Text != ")" || Peek.Kind != "op")
        {
            if (args.Count > 0)
            {
                Expect(",");
            }

            args.Add(ParseBinary(0));
        }

        _position++;
        return s => s.Call(name, [.. args.Select(arg => arg(s))]);
    }

    private static Func<DialogueSession, object> Binary(
        string op,
        Func<DialogueSession, object> left,
        Func<DialogueSession, object> right
    )
    {
        return op switch
        {
            "||" => s => Bool(left(s)) || Bool(right(s)),
            "&&" => s => Bool(left(s)) && Bool(right(s)),
            "^" => s => Bool(left(s)) ^ Bool(right(s)),
            "==" => s => AreEqual(left(s), right(s)),
            "!=" => s => !AreEqual(left(s), right(s)),
            "<" => s => Number(left(s)) < Number(right(s)),
            "<=" => s => Number(left(s)) <= Number(right(s)),
            ">" => s => Number(left(s)) > Number(right(s)),
            ">=" => s => Number(left(s)) >= Number(right(s)),
            "+" => s => Add(left(s), right(s)),
            "-" => s => Number(left(s)) - Number(right(s)),
            "*" => s => Number(left(s)) * Number(right(s)),
            "/" => s => Number(left(s)) / Divisor(right(s)),
            _ => s => Number(left(s)) % Divisor(right(s)),
        };
    }

    private static bool AreEqual(object left, object right)
    {
        return left.GetType() == right.GetType()
            ? left.Equals(right)
            : throw new DialogueException(
                $"Can't compare {Describe(left)} with {Describe(right)}."
            );
    }

    // Strings concatenate with anything; otherwise both sides must be numbers.
    private static object Add(object left, object right)
    {
        return left is string || right is string
            ? Text(left) + Text(right)
            : Number(left) + Number(right);
    }

    private static double Divisor(object value)
    {
        var number = Number(value);
        return number != 0 ? number : throw new DialogueException("Division by zero.");
    }

    private void Expect(string symbol)
    {
        var (kind, text) = _tokens[_position++];
        if ((kind, text) != ("op", symbol))
        {
            throw new DialogueException(
                kind == "end"
                    ? $"Expected '{symbol}' before the end."
                    : $"Expected '{symbol}' but found '{text}'."
            );
        }
    }

    [GeneratedRegex(
        @"\G\s*(?:(?<num>\d+\.?\d*|\.\d+)|""(?<str>(?:\\.|[^""\\])*)""|\$(?<var>[\w.]+)|(?<id>[\w.]+)"
            + @"|(?<op>==|!=|<=|>=|&&|\|\||[-+*/%<>!^(),]))"
    )]
    private static partial Regex TokenPattern();

    // An escaped character, an {expression} (which may hold strings containing '}'), or a
    // '{' that is never closed.
    [GeneratedRegex(
        @"\\(?<escaped>.)|\{(?<expression>(?:" + QuotedString + @"|[^}""])*)\}|\{",
        RegexOptions.Singleline
    )]
    private static partial Regex TextPattern();

    [GeneratedRegex(@"\\(.)", RegexOptions.Singleline)]
    private static partial Regex EscapePattern();
}
