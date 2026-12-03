#nullable enable

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;
using Ouranos.Foundry.Features.Dialogue.Types;

namespace Ouranos.Foundry.Features.Dialogue.Utils;

/// <summary>
/// Compiles a Yarn-style expression into a <c>DialogueExpression</c>. Precedence, lowest
/// first: <c>or ||</c>, <c>xor ^</c>, <c>and &amp;&amp;</c>, <c>== != eq neq is</c>,
/// <c>&lt; &lt;= &gt; &gt;= lt lte gt gte</c>, <c>+ -</c>, <c>* / %</c>, then unary
/// <c>not ! -</c>.
/// </summary>
internal sealed class DialogueExpressionParser
{
    private enum TokenKind
    {
        Number,
        String,
        Variable,
        Identifier,
        Symbol,
        End,
    }

    private readonly record struct Token(TokenKind Kind, string Text, double Number = 0);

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

    private readonly List<Token> _tokens;
    private readonly ICollection<string>? _visitedNodes;
    private int _position;

    private DialogueExpressionParser(List<Token> tokens, ICollection<string>? visitedNodes)
    {
        _tokens = tokens;
        _visitedNodes = visitedNodes;
    }

    /// <summary>
    /// Throws a <c>FormatException</c> for invalid syntax. The node names passed to
    /// <c>visited</c>/<c>visited_count</c> as literals are added to
    /// <paramref name="visitedNodes"/>, so the compiler can check they exist.
    /// </summary>
    public static DialogueExpression Parse(string text, ICollection<string>? visitedNodes = null)
    {
        var parser = new DialogueExpressionParser(Tokenize(text), visitedNodes);
        if (parser.Peek.Kind == TokenKind.End)
        {
            throw new FormatException("Expected an expression.");
        }

        var expression = parser.ParseBinary(0);
        if (parser.Peek.Kind != TokenKind.End)
        {
            throw new FormatException($"Unexpected '{parser.Peek.Text}'.");
        }

        return expression;
    }

    private Token Peek => _tokens[_position];

    private DialogueExpression ParseBinary(int level)
    {
        if (level == BinaryLevels.Length)
        {
            return ParseUnary();
        }

        var left = ParseBinary(level + 1);
        while (Peek.Kind == TokenKind.Symbol && BinaryLevels[level].Contains(Peek.Text))
        {
            var op = _tokens[_position++].Text;
            var right = ParseBinary(level + 1);
            left = Binary(op, left, right);
        }

        return left;
    }

    private DialogueExpression ParseUnary()
    {
        if (Peek.Kind == TokenKind.Symbol && Peek.Text is "!" or "-")
        {
            var op = _tokens[_position++].Text;
            var operand = ParseUnary();
            return op == "!" ? host => !operand(host).AsBool() : host => -operand(host).AsNumber();
        }

        return ParsePrimary();
    }

    private DialogueExpression ParsePrimary()
    {
        var token = _tokens[_position++];
        switch (token.Kind)
        {
            case TokenKind.Number:
            {
                DialogueValue value = token.Number;
                return _ => value;
            }
            case TokenKind.String:
            {
                DialogueValue value = token.Text;
                return _ => value;
            }
            case TokenKind.Variable:
                return Variable(token.Text);
            case TokenKind.Identifier when token.Text is "true" or "false":
            {
                DialogueValue value = token.Text == "true";
                return _ => value;
            }
            case TokenKind.Identifier when Peek.Text == "(":
                return ParseCall(token.Text);
            case TokenKind.Identifier:
                throw new FormatException(
                    $"Unknown name '{token.Text}'. Variables start with '$', strings are quoted, and functions need '()'."
                );
            case TokenKind.Symbol when token.Text == "(":
            {
                var inner = ParseBinary(0);
                Expect(")");
                return inner;
            }
            case TokenKind.End:
                throw new FormatException("The expression ends too early.");
            default:
                throw new FormatException($"Unexpected '{token.Text}'.");
        }
    }

    private DialogueExpression ParseCall(string name)
    {
        Expect("(");
        var args = new List<DialogueExpression>();
        var literals = new List<Token>();
        if (Peek.Text != ")")
        {
            do
            {
                literals.Add(Peek);
                args.Add(ParseBinary(0));
            } while (TryConsume(","));
        }

        Expect(")");

        if (name is "visited" or "visited_count")
        {
            if (args.Count != 1)
            {
                throw new FormatException($"{name}() takes one node name.");
            }

            if (literals[0].Kind == TokenKind.String)
            {
                _visitedNodes?.Add(literals[0].Text);
            }

            var node = args[0];
            return name == "visited"
                ? host => host.GetVisitCount(node(host).ToString()) > 0
                : host => host.GetVisitCount(node(host).ToString());
        }

        return host =>
        {
            var values = args.Select(arg => arg(host)).ToArray();
            return host.TryCallFunction(name, values, out var result)
                ? result
                : throw new DialogueException(
                    $"Unknown function '{name}'. Register it with DialogueRunner.RegisterFunction."
                );
        };
    }

    private static DialogueExpression Variable(string name)
    {
        return host =>
            host.TryGetVariable(name, out var value)
                ? value
                : throw new DialogueException(
                    $"${name} has no value. Declare it with <<declare ${name} = …>> or set it from the game."
                );
    }

    private static DialogueExpression Binary(
        string op,
        DialogueExpression left,
        DialogueExpression right
    )
    {
        return op switch
        {
            "||" => host => left(host).AsBool() || right(host).AsBool(),
            "&&" => host => left(host).AsBool() && right(host).AsBool(),
            "^" => host => left(host).AsBool() ^ right(host).AsBool(),
            "==" => host => AreEqual(left(host), right(host)),
            "!=" => host => !AreEqual(left(host), right(host)),
            "<" => host => left(host).AsNumber() < right(host).AsNumber(),
            "<=" => host => left(host).AsNumber() <= right(host).AsNumber(),
            ">" => host => left(host).AsNumber() > right(host).AsNumber(),
            ">=" => host => left(host).AsNumber() >= right(host).AsNumber(),
            "+" => host => Add(left(host), right(host)),
            "-" => host => left(host).AsNumber() - right(host).AsNumber(),
            "*" => host => left(host).AsNumber() * right(host).AsNumber(),
            "/" => host => left(host).AsNumber() / Divisor(right(host)),
            _ => host => left(host).AsNumber() % Divisor(right(host)),
        };
    }

    private static bool AreEqual(DialogueValue left, DialogueValue right)
    {
        return left.Type == right.Type
            ? left == right
            : throw new DialogueException(
                $"Can't compare {left.Describe()} with {right.Describe()}."
            );
    }

    // Strings concatenate with anything; otherwise both sides must be numbers.
    private static DialogueValue Add(DialogueValue left, DialogueValue right)
    {
        if (left.Type == DialogueValueType.String || right.Type == DialogueValueType.String)
        {
            return left.ToString() + right.ToString();
        }

        return left.AsNumber() + right.AsNumber();
    }

    private static double Divisor(DialogueValue value)
    {
        var number = value.AsNumber();
        return number != 0 ? number : throw new DialogueException("Division by zero.");
    }

    private void Expect(string symbol)
    {
        if (!TryConsume(symbol))
        {
            throw new FormatException(
                Peek.Kind == TokenKind.End
                    ? $"Expected '{symbol}' before the end."
                    : $"Expected '{symbol}' but found '{Peek.Text}'."
            );
        }
    }

    private bool TryConsume(string symbol)
    {
        if (Peek.Kind != TokenKind.Symbol || Peek.Text != symbol)
        {
            return false;
        }

        _position++;
        return true;
    }

    private static List<Token> Tokenize(string text)
    {
        var tokens = new List<Token>();
        var i = 0;
        while (i < text.Length)
        {
            var c = text[i];
            if (char.IsWhiteSpace(c))
            {
                i++;
            }
            else if (
                char.IsAsciiDigit(c)
                || (c == '.' && i + 1 < text.Length && char.IsAsciiDigit(text[i + 1]))
            )
            {
                var start = i;
                while (i < text.Length && (char.IsAsciiDigit(text[i]) || text[i] == '.'))
                {
                    i++;
                }

                var literal = text[start..i];
                if (
                    !double.TryParse(
                        literal,
                        NumberStyles.Float,
                        CultureInfo.InvariantCulture,
                        out var number
                    )
                )
                {
                    throw new FormatException($"'{literal}' is not a number.");
                }

                tokens.Add(new Token(TokenKind.Number, literal, number));
            }
            else if (c == '"')
            {
                tokens.Add(new Token(TokenKind.String, ReadString(text, ref i)));
            }
            else if (c == '$' || IsNameChar(c))
            {
                var start = c == '$' ? i + 1 : i;
                i = start;
                while (i < text.Length && IsNameChar(text[i]))
                {
                    i++;
                }

                var name = text[start..i];
                if (c == '$')
                {
                    tokens.Add(
                        name.Length > 0
                            ? new Token(TokenKind.Variable, name)
                            : throw new FormatException("'$' must be followed by a variable name.")
                    );
                }
                else
                {
                    tokens.Add(
                        WordOperators.TryGetValue(name, out var op)
                            ? new Token(TokenKind.Symbol, op)
                            : new Token(TokenKind.Identifier, name)
                    );
                }
            }
            else
            {
                var two = i + 1 < text.Length ? text.Substring(i, 2) : "";
                if (two is "==" or "!=" or "<=" or ">=" or "&&" or "||")
                {
                    tokens.Add(new Token(TokenKind.Symbol, two));
                    i += 2;
                }
                else if ("+-*/%<>!^(),".Contains(c))
                {
                    tokens.Add(new Token(TokenKind.Symbol, c.ToString()));
                    i++;
                }
                else if (c == '=')
                {
                    throw new FormatException("Use '==' (or 'is') to compare values.");
                }
                else
                {
                    throw new FormatException($"Unexpected character '{c}'.");
                }
            }
        }

        tokens.Add(new Token(TokenKind.End, "end"));
        return tokens;
    }

    private static string ReadString(string text, ref int i)
    {
        var builder = new StringBuilder();
        i++;
        while (i < text.Length && text[i] != '"')
        {
            if (text[i] == '\\' && i + 1 < text.Length)
            {
                i++;
            }

            builder.Append(text[i++]);
        }

        if (i >= text.Length)
        {
            throw new FormatException("A string has no closing '\"'.");
        }

        i++;
        return builder.ToString();
    }

    private static bool IsNameChar(char c)
    {
        return char.IsLetterOrDigit(c) || c == '_' || c == '.';
    }
}
