#nullable enable

using System;
using System.Collections.Generic;
using System.Text;
using Ouranos.Foundry.Features.Dialogue.Types;

namespace Ouranos.Foundry.Features.Dialogue.Utils;

/// <summary>
/// Text with <c>{expression}</c> interpolation. A backslash escapes the next character, so
/// <c>\{</c>, <c>\#</c> and <c>\\</c> are literal.
/// </summary>
internal sealed class DialogueTextTemplate
{
    // Each part is either literal text or an expression.
    private readonly List<(string? Text, DialogueExpression? Expression)> _parts = [];

    private DialogueTextTemplate() { }

    /// <summary>Text with no interpolation, e.g. a translation's fallback.</summary>
    public bool IsLiteral => _parts.TrueForAll(part => part.Expression is null);

    /// <summary>Throws a <c>FormatException</c> for an unclosed or invalid <c>{…}</c>.</summary>
    public static DialogueTextTemplate Parse(string text, ICollection<string>? visitedNodes = null)
    {
        var template = new DialogueTextTemplate();
        var literal = new StringBuilder();
        var i = 0;
        while (i < text.Length)
        {
            var c = text[i];
            if (c == '\\' && i + 1 < text.Length)
            {
                literal.Append(text[i + 1]);
                i += 2;
                continue;
            }

            if (c != '{')
            {
                literal.Append(c);
                i++;
                continue;
            }

            var end = FindClosingBrace(text, i);
            if (end < 0)
            {
                throw new FormatException("'{' has no closing '}'.");
            }

            if (literal.Length > 0)
            {
                template._parts.Add((literal.ToString(), null));
                literal.Clear();
            }

            var expression = text[(i + 1)..end];
            template._parts.Add((null, DialogueExpressionParser.Parse(expression, visitedNodes)));
            i = end + 1;
        }

        if (literal.Length > 0 || template._parts.Count == 0)
        {
            template._parts.Add((literal.ToString(), null));
        }

        return template;
    }

    public string Render(IDialogueHost host)
    {
        if (_parts.Count == 1 && _parts[0].Text is { } only)
        {
            return only;
        }

        var builder = new StringBuilder();
        foreach (var (text, expression) in _parts)
        {
            builder.Append(text ?? expression!(host).ToString());
        }

        return builder.ToString();
    }

    /// <summary>The index of the '}' closing the '{' at <paramref name="open"/>, or -1.</summary>
    public static int FindClosingBrace(string text, int open)
    {
        var inString = false;
        for (var i = open + 1; i < text.Length; i++)
        {
            var c = text[i];
            if (c == '\\')
            {
                i++;
            }
            else if (c == '"')
            {
                inString = !inString;
            }
            else if (c == '}' && !inString)
            {
                return i;
            }
        }

        return -1;
    }
}
