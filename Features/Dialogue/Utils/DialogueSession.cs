#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using Ouranos.Foundry.Features.Dialogue.Types;
using Kind = Ouranos.Foundry.Features.Dialogue.Types.DialogueStatement.Kind;

namespace Ouranos.Foundry.Features.Dialogue.Utils;

/// <summary>
/// Runs <c>DialogueProgram</c>s without the engine, and holds what outlives a dialogue: the
/// variables, visit counts and functions. <c>Start</c>, <c>Continue</c> and <c>Choose</c> run
/// until the dialogue shows <c>CurrentLine</c>, presents <c>CurrentChoices</c>, raises
/// <c>CurrentEvent</c> or ends. <c>DialogueRunner</c> wraps it for the scene tree.
/// <para>
/// Values are <c>double</c>, <c>bool</c> or <c>string</c>. A mistake at run time (a type
/// mismatch, an unset variable) ends the dialogue and throws a <c>DialogueException</c> that
/// starts with <c>source:line:</c>, like a compile error.
/// </para>
/// </summary>
public sealed class DialogueSession
{
    // A node that loops without showing anything would otherwise hang the game.
    private const int MaxStepsWithoutOutput = 100_000;

    private static readonly Type[] FunctionTypes =
    [
        typeof(double),
        typeof(float),
        typeof(int),
        typeof(long),
        typeof(bool),
        typeof(string),
    ];

    private readonly Stack<IEnumerator<DialogueStatement>> _blocks = new();
    private DialogueProgram _program = new();
    private IReadOnlyList<DialogueStatement> _options = [];
    private int _line;

    public DialogueSession()
    {
        ReadVariable = name => Variables.GetValueOrDefault(name);
        WriteVariable = (name, value) => Variables[name] = value;
        RegisterFunction("visited", (string node) => Visits.GetValueOrDefault(node) > 0);
        RegisterFunction("visited_count", (string node) => Visits.GetValueOrDefault(node));
    }

    /// <summary>The variables, named without the <c>$</c>: numbers, bools and strings.</summary>
    public Dictionary<string, object> Variables { get; } = [];

    /// <summary>How many times the dialogue has left each node.</summary>
    public Dictionary<string, int> Visits { get; } = [];

    /// <summary>The functions scripts can call, taking and returning values.</summary>
    public Dictionary<string, Func<object[], object>> Functions { get; } = [];

    /// <summary>How scripts read a variable; null means unset. Defaults to <c>Variables</c>.</summary>
    public Func<string, object?> ReadVariable { get; set; }

    /// <summary>How scripts write a variable. Defaults to <c>Variables</c>.</summary>
    public Action<string, object> WriteVariable { get; set; }

    /// <summary>
    /// The translation of a <c>#line:</c> id, or null to use the script's text. A translation
    /// may use <c>{…}</c> interpolation like the script.
    /// </summary>
    public Func<string, string?> Localize { get; set; } = _ => null;

    /// <summary>Called whenever a node starts, including the first one.</summary>
    public Action<string>? NodeStarted { get; set; }

    public bool IsRunning => CurrentNode.Length > 0;

    /// <summary>The node being run, or empty when not running.</summary>
    public string CurrentNode { get; private set; } = "";

    /// <summary>The line being shown, if any; call <c>Continue</c>.</summary>
    public DialogueLine? CurrentLine { get; private set; }

    /// <summary>Every option of the choice being presented, if any; call <c>Choose</c>.</summary>
    public IReadOnlyList<DialogueChoice> CurrentChoices { get; private set; } = [];

    /// <summary>The event raised, if any; call <c>Continue</c> once it's handled.</summary>
    public DialogueEvent? CurrentEvent { get; private set; }

    /// <summary>
    /// Adds or replaces a function scripts can call, e.g. <c>has_item("key")</c>. Its
    /// parameters and result may be <c>double</c>, <c>float</c>, <c>int</c>, <c>long</c>,
    /// <c>bool</c> or <c>string</c>; parameters with default values are optional.
    /// </summary>
    public void RegisterFunction(string name, Delegate function)
    {
        var parameters = function.Method.GetParameters();
        if (
            !parameters
                .Select(parameter => parameter.ParameterType)
                .Append(function.Method.ReturnType)
                .All(FunctionTypes.Contains)
        )
        {
            throw new ArgumentException(
                $"Dialogue function '{name}' must take and return double, float, int, long, bool or string.",
                nameof(function)
            );
        }

        var required = parameters.Count(parameter => !parameter.HasDefaultValue);
        Functions[name] = args =>
        {
            if (args.Length < required || args.Length > parameters.Length)
            {
                throw new DialogueException(
                    $"{name}() takes {(required < parameters.Length ? $"{required} to " : "")}{parameters.Length} arguments, not {args.Length}."
                );
            }

            var values = parameters.Select(
                (parameter, i) =>
                    i < args.Length
                        ? ToParameter(args[i], parameter.ParameterType, name)
                        : parameter.DefaultValue
            );
            try
            {
                return ToValue(
                    function.DynamicInvoke([.. values])
                        ?? throw new DialogueException($"{name}() returned nothing.")
                );
            }
            catch (TargetInvocationException e) when (e.InnerException is { } inner)
            {
                throw new DialogueException($"{name}() failed: {inner.Message}");
            }
        };
    }

    /// <summary>
    /// Starts at <paramref name="node"/>, after giving every <c>&lt;&lt;declare&gt;&gt;</c>d
    /// variable that has no value yet its declared value. Throws an
    /// <c>ArgumentException</c> for a program with errors or an unknown node.
    /// </summary>
    public void Start(DialogueProgram program, string node)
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

        Stop();
        _program = program;
        Enter(node);
        _blocks.Push(program.Declarations.GetEnumerator());
        Run();
    }

    /// <summary>Continues after a line or an event.</summary>
    public void Continue()
    {
        if (CurrentLine is null && CurrentEvent is null)
        {
            throw new InvalidOperationException("There's no line or event to continue from.");
        }

        Run();
    }

    /// <summary>Picks the choice with this <c>DialogueChoice.Index</c>; it must be available.</summary>
    public void Choose(int index)
    {
        if (index < 0 || index >= CurrentChoices.Count || !CurrentChoices[index].IsAvailable)
        {
            throw new ArgumentOutOfRangeException(
                nameof(index),
                $"Choice {index} isn't available."
            );
        }

        _blocks.Push(_options[index].Body.GetEnumerator());
        Run();
    }

    /// <summary>Ends the dialogue. The current node counts as visited.</summary>
    public void Stop()
    {
        if (IsRunning)
        {
            Visits[CurrentNode] = Visits.GetValueOrDefault(CurrentNode) + 1;
            Reset();
        }
    }

    internal object GetVariable(string name)
    {
        return ToValue(
            ReadVariable(name)
                ?? throw new DialogueException(
                    $"${name} has no value. Declare it with <<declare ${name} = …>> or set it from the game."
                )
        );
    }

    internal object Call(string name, object[] args)
    {
        return Functions.TryGetValue(name, out var function)
            ? function(args)
            : throw new DialogueException(
                $"Unknown function '{name}'. Register it with DialogueRunner.RegisterFunction."
            );
    }

    // Numbers of any type become doubles.
    private static object ToValue(object value)
    {
        return value is bool or string ? value : Convert.ToDouble(value);
    }

    private static object? ToParameter(object value, Type type, string function)
    {
        if (type == typeof(string))
        {
            return DialogueExpressionParser.Text(value);
        }

        if (type == typeof(bool))
        {
            return DialogueExpressionParser.Bool(value);
        }

        var number = DialogueExpressionParser.Number(value);
        return type == typeof(double) || type == typeof(float) || number == Math.Floor(number)
            ? Convert.ChangeType(number, type)
            : throw new DialogueException($"{function}() needs a whole number, not {number}.");
    }

    private void Run()
    {
        CurrentLine = null;
        CurrentChoices = [];
        CurrentEvent = null;
        try
        {
            for (var steps = 0; IsRunning && !HasOutput(); steps++)
            {
                if (steps == MaxStepsWithoutOutput)
                {
                    throw new DialogueException(
                        $"Ran {steps} steps without showing anything; is there an endless <<jump>> loop?"
                    );
                }

                if (_blocks.Count == 0)
                {
                    Stop();
                }
                else if (_blocks.Peek().MoveNext())
                {
                    Execute(_blocks.Peek().Current);
                }
                else
                {
                    _blocks.Pop();
                }
            }
        }
        catch (DialogueException e)
        {
            Reset();
            throw new DialogueException($"{_program.Source}:{_line}: {e.Message}");
        }
    }

    private bool HasOutput()
    {
        return CurrentLine is not null || CurrentChoices.Count > 0 || CurrentEvent is not null;
    }

    private void Execute(DialogueStatement statement)
    {
        _line = statement.Line;
        switch (statement.Type)
        {
            case Kind.Line:
                CurrentLine = new DialogueLine(
                    statement.Name,
                    Render(statement),
                    statement.Tags,
                    statement.LineId
                );
                break;

            case Kind.Choice:
                var choices = statement.Body.Select(
                    (option, i) =>
                        new DialogueChoice(
                            i,
                            Render(option),
                            IsTrue(option),
                            option.Tags,
                            option.LineId
                        )
                );
                _options = statement.Body;
                CurrentChoices = [.. choices];
                if (!CurrentChoices.Any(choice => choice.IsAvailable))
                {
                    CurrentChoices = [];
                }

                break;

            case Kind.If:
                if (statement.Body.FirstOrDefault(IsTrue) is { } branch)
                {
                    _blocks.Push(branch.Body.GetEnumerator());
                }

                break;

            case Kind.Set:
            case Kind.Declare:
                var value = statement.Value!(this);
                var current = ReadVariable(statement.Name);
                if (current is not null && statement.Type == Kind.Declare)
                {
                    break;
                }

                if (current is not null && ToValue(current).GetType() != value.GetType())
                {
                    throw new DialogueException(
                        $"${statement.Name} holds {DialogueExpressionParser.Describe(current)}; it can't be set to {DialogueExpressionParser.Describe(value)}."
                    );
                }

                WriteVariable(statement.Name, value);
                break;

            case Kind.Event:
                CurrentEvent = new DialogueEvent(
                    statement.Name,
                    [.. statement.Args.Select(arg => arg(this))]
                );
                break;

            case Kind.Jump:
                Stop();
                Enter(statement.Name);
                break;

            default:
                Stop();
                break;
        }
    }

    // An option or branch without a condition always holds.
    private bool IsTrue(DialogueStatement statement)
    {
        _line = statement.Line;
        return statement.Value is null || DialogueExpressionParser.Bool(statement.Value(this));
    }

    // The translation when the line's #line: id has one, else the script's text.
    private string Render(DialogueStatement statement)
    {
        _line = statement.Line;
        if (statement.LineId.Length == 0 || Localize(statement.LineId) is not { } translation)
        {
            return statement.Text!(this);
        }

        try
        {
            return DialogueExpressionParser.ParseText(translation)(this);
        }
        catch (DialogueException e)
        {
            throw new DialogueException(
                $"The translation of '{statement.LineId}' is invalid: {e.Message}"
            );
        }
    }

    private void Enter(string node)
    {
        CurrentNode = node;
        _blocks.Clear();
        _blocks.Push(_program.Nodes[node].GetEnumerator());
        NodeStarted?.Invoke(node);
    }

    private void Reset()
    {
        CurrentNode = "";
        CurrentLine = null;
        CurrentChoices = [];
        CurrentEvent = null;
        _blocks.Clear();
    }
}
