#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;
using Ouranos.Foundry.Features.Dialogue.Types;

namespace Ouranos.Foundry.Features.Dialogue.Utils;

/// <summary>
/// Runs a <c>DialogueProgram</c> one step at a time, without the engine. Each call runs until
/// the dialogue shows a line, presents choices, raises an event or ends, and returns which.
/// <c>DialogueRunner</c> wraps it for the scene tree.
/// <para>
/// Errors at run time (a type mismatch, an unset variable) end the dialogue and throw a
/// <c>DialogueException</c> that names the node and line.
/// </para>
/// </summary>
public sealed class DialogueSession(DialogueProgram program, IDialogueHost host)
{
    // A node that loops without showing anything would otherwise hang the game.
    private const int MaxInstructionsPerStep = 100_000;

    private readonly List<(DialogueChoice Choice, int Target)> _options = [];
    private readonly Dictionary<string, DialogueTextTemplate> _translations = [];
    private IReadOnlyList<DialogueInstruction> _code = [];
    private int _pc;

    public DialogueProgram Program => program;

    public DialogueStep Step { get; private set; } = DialogueStep.Ended;

    public bool IsRunning => Step != DialogueStep.Ended;

    /// <summary>The node being run, or empty when not running.</summary>
    public string CurrentNode { get; private set; } = "";

    /// <summary>The line shown, while <c>Step</c> is <c>Line</c>.</summary>
    public DialogueLine? CurrentLine { get; private set; }

    /// <summary>Every option of the choice, while <c>Step</c> is <c>Choices</c>.</summary>
    public IReadOnlyList<DialogueChoice> CurrentChoices { get; private set; } = [];

    /// <summary>The event raised, while <c>Step</c> is <c>Event</c>.</summary>
    public DialogueEvent? CurrentEvent { get; private set; }

    /// <summary>Raised whenever a node starts, including the first one.</summary>
    public event Action<string>? NodeStarted;

    /// <summary>
    /// Starts at <paramref name="node"/>, after giving every <c>&lt;&lt;declare&gt;&gt;</c>d
    /// variable that has no value yet its declared value. Throws an
    /// <c>ArgumentException</c> for a program with errors or an unknown node.
    /// </summary>
    public DialogueStep Start(string node)
    {
        if (!program.IsValid)
        {
            throw new ArgumentException(
                $"The dialogue has errors:\n{string.Join("\n", program.Errors)}"
            );
        }

        if (!program.HasNode(node))
        {
            throw new ArgumentException($"The dialogue has no node called '{node}'.");
        }

        Clear();
        foreach (var (name, value, line) in program.Declarations)
        {
            if (!host.TryGetVariable(name, out _))
            {
                Guard(line, "<<declare>>", () => host.SetVariable(name, value(host)));
            }
        }

        Step = DialogueStep.Line; // Running, until Run decides.
        Enter(node);
        return Run();
    }

    /// <summary>Continues after a line or an event.</summary>
    public DialogueStep Continue()
    {
        if (Step is not (DialogueStep.Line or DialogueStep.Event))
        {
            throw new InvalidOperationException($"Can't continue while the step is {Step}.");
        }

        return Run();
    }

    /// <summary>Picks the choice with this <c>DialogueChoice.Index</c>; it must be available.</summary>
    public DialogueStep Choose(int index)
    {
        if (Step != DialogueStep.Choices)
        {
            throw new InvalidOperationException("There's no choice to make.");
        }

        if (index < 0 || index >= _options.Count || !_options[index].Choice.IsAvailable)
        {
            throw new ArgumentOutOfRangeException(
                nameof(index),
                $"Choice {index} isn't available."
            );
        }

        _pc = _options[index].Target;
        return Run();
    }

    /// <summary>Ends the dialogue. The current node counts as visited.</summary>
    public void Stop()
    {
        if (IsRunning)
        {
            End();
        }
    }

    private DialogueStep Run()
    {
        Clear();
        for (var executed = 0; executed < MaxInstructionsPerStep; executed++)
        {
            if (_pc >= _code.Count)
            {
                return End();
            }

            var instruction = _code[_pc++];
            var stop = Guard(instruction.SourceLine, CurrentNode, () => Execute(instruction));
            if (stop is { } step)
            {
                return step;
            }
        }

        var node = CurrentNode;
        Step = DialogueStep.Ended;
        throw new DialogueException(
            $"Ran {MaxInstructionsPerStep} steps without showing anything; is there an endless <<jump>> loop?"
        )
        {
            Node = node,
        };
    }

    // Runs one instruction; returns the step to stop at, or null to keep going.
    private DialogueStep? Execute(DialogueInstruction instruction)
    {
        switch (instruction.Op)
        {
            case DialogueOpCode.Line:
                CurrentLine = new DialogueLine(
                    instruction.Speaker,
                    Render(instruction),
                    instruction.Tags,
                    instruction.LineId
                );
                return Step = DialogueStep.Line;

            case DialogueOpCode.Option:
                var available = instruction.Expression?.Invoke(host).AsBool() ?? true;
                var choice = new DialogueChoice(
                    _options.Count,
                    Render(instruction),
                    available,
                    instruction.Tags,
                    instruction.LineId
                );
                _options.Add((choice, instruction.Target));
                return null;

            case DialogueOpCode.ShowOptions:
                if (!_options.Any(option => option.Choice.IsAvailable))
                {
                    _options.Clear();
                    return null;
                }

                CurrentChoices = [.. _options.Select(option => option.Choice)];
                return Step = DialogueStep.Choices;

            case DialogueOpCode.Jump:
                _pc = instruction.Target;
                return null;

            case DialogueOpCode.JumpIfFalse:
                if (!instruction.Expression!(host).AsBool())
                {
                    _pc = instruction.Target;
                }

                return null;

            case DialogueOpCode.Set:
                Assign(instruction.Name, instruction.Expression!(host));
                return null;

            case DialogueOpCode.Event:
                CurrentEvent = new DialogueEvent(
                    instruction.Name,
                    [.. instruction.Args.Select(arg => arg.Render(host))]
                );
                return Step = DialogueStep.Event;

            case DialogueOpCode.RunNode:
                host.MarkVisited(CurrentNode);
                Enter(instruction.Name);
                return null;

            default:
                return End();
        }
    }

    private void Assign(string name, DialogueValue value)
    {
        if (host.TryGetVariable(name, out var current) && current.Type != value.Type)
        {
            throw new DialogueException(
                $"${name} holds a {current.Type.ToString().ToLowerInvariant()}; it can't be set to {value.Describe()}."
            );
        }

        host.SetVariable(name, value);
    }

    // The line's translation when its #line: id has one, else the script's text.
    private string Render(DialogueInstruction instruction)
    {
        if (instruction.LineId.Length > 0 && host.Localize(instruction.LineId) is { } translated)
        {
            if (!_translations.TryGetValue(translated, out var template))
            {
                try
                {
                    template = DialogueTextTemplate.Parse(translated);
                }
                catch (FormatException e)
                {
                    throw new DialogueException(
                        $"The translation of '{instruction.LineId}' is invalid: {e.Message}"
                    );
                }

                _translations[translated] = template;
            }

            return template.Render(host);
        }

        return instruction.Text?.Render(host) ?? "";
    }

    private void Enter(string node)
    {
        CurrentNode = node;
        _code = program.Nodes[node];
        _pc = 0;
        NodeStarted?.Invoke(node);
    }

    private DialogueStep End()
    {
        host.MarkVisited(CurrentNode);
        Clear();
        CurrentNode = "";
        _code = [];
        return Step = DialogueStep.Ended;
    }

    private void Clear()
    {
        CurrentLine = null;
        CurrentChoices = [];
        CurrentEvent = null;
        _options.Clear();
    }

    // Runs an action, ending the dialogue and adding the node and line to its errors.
    private T? Guard<T>(int line, string node, Func<T?> action)
    {
        try
        {
            return action();
        }
        catch (DialogueException e) when (e.Node is null)
        {
            Clear();
            CurrentNode = "";
            _code = [];
            Step = DialogueStep.Ended;
            throw new DialogueException(e.Message) { Node = node, Line = line };
        }
    }

    private void Guard(int line, string node, Action action)
    {
        Guard<object>(line, node, () =>
        {
            action();
            return null;
        });
    }
}
