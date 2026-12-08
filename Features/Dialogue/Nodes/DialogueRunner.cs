#nullable enable

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Dialogue.Resources;
using Ouranos.Foundry.Features.Dialogue.Types;
using Ouranos.Foundry.Features.Dialogue.Utils;

namespace Ouranos.Foundry.Features.Dialogue.Nodes;

/// <summary>
/// Runs a <c>DialogueGraph</c>: emits each line, choice and event as a signal and waits for
/// <c>Advance</c> or <c>Choose</c>. Holds the dialogue variables and visit counts, which it
/// saves as an <c>ISaveable</c>. A <c>DialogueBox</c> displays it, or connect the signals to
/// your own UI.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class DialogueRunner : Node, ISaveable
{
    private const string VariablesKey = "variables";
    private const string VisitsKey = "visits";

    /// <summary>The graph <c>Start</c> runs when it isn't given one.</summary>
    [Export]
    public DialogueGraph? Graph { get; private set; }

    /// <summary>Speakers' display names, portraits and colours, matched by name.</summary>
    [Export]
    public Godot.Collections.Array<DialogueCharacter> Characters { get; private set; } = [];

    /// <summary>
    /// Present options whose <c>&lt;&lt;if&gt;&gt;</c> failed, so the UI can show them
    /// disabled. Off: they're left out.
    /// </summary>
    [Export]
    public bool ShowUnavailableChoices { get; private set; }

    /// <summary>The key a <c>SaveManager</c> stores the variables under. Empty: the node path.</summary>
    [Export]
    public string SaveKey { get; private set; } = "";

    [Signal]
    public delegate void DialogueStartedEventHandler(string node);

    /// <summary>A node started, by <c>Start</c> or by a <c>&lt;&lt;jump&gt;&gt;</c>.</summary>
    [Signal]
    public delegate void NodeStartedEventHandler(string node);

    /// <summary>A line to show. Call <c>Advance</c> when the player is done with it.</summary>
    [Signal]
    public delegate void LineStartedEventHandler(string speaker, string text, string[] tags);

    /// <summary>Options to show. Call <c>Choose</c> with the index of the one picked.</summary>
    [Signal]
    public delegate void ChoicesPresentedEventHandler(
        string[] choices,
        Godot.Collections.Array<bool> available
    );

    /// <summary>
    /// A custom <c>&lt;&lt;command&gt;&gt;</c>. The dialogue continues right after the
    /// handlers return, unless one calls <c>Wait</c>, then <c>Resume</c> later.
    /// </summary>
    [Signal]
    public delegate void EventTriggeredEventHandler(string name, string[] args);

    [Signal]
    public delegate void VariableChangedEventHandler(string name, Variant value);

    /// <summary>The dialogue finished, was stopped, or failed with an error.</summary>
    [Signal]
    public delegate void DialogueEndedEventHandler();

    private readonly DialogueSession _session = new();

    // Bumped on every Start, Stop and step, so a handler that moves the dialogue on stops the
    // outer loop from acting on a stale step.
    private int _generation;

    public DialogueRunner()
    {
        _session.ReadVariable = name =>
            TryReadVariable(name, out var value) ? FromVariant(value) : null;
        _session.WriteVariable = (name, value) => StoreVariable(name, ToVariant(value));
        _session.Localize = lineId => Localize(lineId);
        _session.NodeStarted = node => EmitSignal(SignalName.NodeStarted, node);
    }

    public bool IsRunning { get; private set; }

    /// <summary>True while an event handler holds the dialogue with <c>Wait</c>.</summary>
    public bool IsWaiting { get; private set; }

    public DialogueGraph? CurrentGraph { get; private set; }

    public string CurrentNode => _session.CurrentNode;

    /// <summary>The line being shown, or null.</summary>
    public DialogueLine? CurrentLine => _session.CurrentLine;

    /// <summary>The options presented, in the order <c>Choose</c> indexes them.</summary>
    public IReadOnlyList<DialogueChoice> CurrentChoices { get; private set; } = [];

    /// <summary>
    /// Starts <paramref name="graph"/> (default: <c>Graph</c>) at <paramref name="node"/>
    /// (default: the graph's start node), stopping any running dialogue first. Returns false
    /// and pushes an error when the graph is missing, has errors or lacks the node.
    /// </summary>
    public bool Start(DialogueGraph? graph = null, string node = "")
    {
        Stop();
        graph ??= Graph;
        node = node.Length > 0 ? node : graph?.ResolveStartNode() ?? "";
        var problem =
            graph is null ? "no graph to start; set Graph or pass one"
            : !graph.Program.IsValid ? "the graph has errors, see above"
            : !graph.Program.HasNode(node) ? $"the graph has no node '{node}'"
            : null;
        if (graph is null || problem is not null)
        {
            GD.PushError($"DialogueRunner '{Name}': {problem}.");
            return false;
        }

        CurrentGraph = graph;
        IsRunning = true;
        var generation = _generation;
        EmitSignal(SignalName.DialogueStarted, node);
        if (generation == _generation) // Unless a handler stopped or restarted it.
        {
            var program = graph.Program;
            Pump(() => _session.Start(program, node));
        }

        return true;
    }

    /// <summary>Moves past the current line. Returns false when no line is showing.</summary>
    public bool Advance()
    {
        if (CurrentLine is null)
        {
            return false;
        }

        Pump(_session.Continue);
        return true;
    }

    /// <summary>Picks one of <c>CurrentChoices</c> by its position in that list.</summary>
    public bool Choose(int index)
    {
        if (CurrentChoices.Count == 0)
        {
            return false;
        }

        if (index < 0 || index >= CurrentChoices.Count || !CurrentChoices[index].IsAvailable)
        {
            GD.PushError($"DialogueRunner '{Name}': choice {index} isn't available.");
            return false;
        }

        var choice = CurrentChoices[index].Index;
        Pump(() => _session.Choose(choice));
        return true;
    }

    /// <summary>Ends the dialogue now. Emits <c>DialogueEnded</c> if one was running.</summary>
    public void Stop()
    {
        if (IsRunning)
        {
            _session.Stop();
            Finish();
        }
    }

    /// <summary>
    /// From an <c>EventTriggered</c> handler: holds the dialogue until <c>Resume</c>, e.g.
    /// while a cutscene plays. <c>Advance</c> does nothing meanwhile.
    /// </summary>
    public void Wait()
    {
        IsWaiting = _session.CurrentEvent is not null;
        if (!IsWaiting)
        {
            GD.PushWarning(
                $"DialogueRunner '{Name}': Wait() only works from an EventTriggered handler."
            );
        }
    }

    /// <summary>Continues a dialogue held by <c>Wait</c>.</summary>
    public void Resume()
    {
        if (IsWaiting)
        {
            IsWaiting = false;
            Pump(_session.Continue);
        }
    }

    /// <summary>The character whose <c>Name</c> is <paramref name="speaker"/>, or null.</summary>
    public DialogueCharacter? GetCharacter(string speaker)
    {
        return Characters.FirstOrDefault(character => character?.Name == speaker);
    }

    /// <summary>A variable's value (name with or without <c>$</c>), or null when unset.</summary>
    public Variant GetVariable(string name)
    {
        return TryReadVariable(name.TrimStart('$'), out var value) ? value : default;
    }

    /// <summary>Sets a variable to a bool, number or string. Emits <c>VariableChanged</c>.</summary>
    public void SetVariable(string name, Variant value)
    {
        name = name.TrimStart('$');
        if (FromVariant(value) is { } converted)
        {
            StoreVariable(name, ToVariant(converted));
        }
        else
        {
            GD.PushError(
                $"DialogueRunner '{Name}': ${name} can't hold a {value.VariantType}; use a bool, number or string."
            );
        }
    }

    /// <summary>How many times the dialogue has left <paramref name="node"/>.</summary>
    public int GetVisitCount(string node)
    {
        return _session.Visits.GetValueOrDefault(node);
    }

    /// <summary>Forgets every variable and visit count, e.g. for a new game.</summary>
    public void ClearState()
    {
        _session.Variables.Clear();
        _session.Visits.Clear();
    }

    /// <summary>
    /// Adds a function scripts can call, e.g.
    /// <c>RegisterFunction("has_item", (string id) =&gt; inventory.Has(id))</c>. Parameters
    /// and the result may be <c>double</c>, <c>float</c>, <c>int</c>, <c>long</c>,
    /// <c>bool</c> or <c>string</c>.
    /// </summary>
    public void RegisterFunction(string name, Delegate function)
    {
        _session.RegisterFunction(name, function);
    }

    /// <summary>
    /// The GDScript form of <c>RegisterFunction</c>: the callable receives the arguments as
    /// Variants and returns a bool, number or string.
    /// </summary>
    public void RegisterCallable(string name, Callable callable)
    {
        _session.Functions[name] = args =>
        {
            var result = callable.Call([.. args.Select(ToVariant)]);
            return FromVariant(result)
                ?? throw new DialogueException(
                    $"{name}() returned a {result.VariantType}; return a bool, number or string."
                );
        };
    }

    public void UnregisterFunction(string name)
    {
        _session.Functions.Remove(name);
    }

    /// <summary>
    /// Saves the variables the runner stores (see <c>TryReadVariable</c>) and visit counts.
    /// </summary>
    public virtual Godot.Collections.Dictionary<string, Variant> Save()
    {
        var variables = new Godot.Collections.Dictionary<string, Variant>();
        foreach (var (name, value) in _session.Variables)
        {
            variables[name] = ToVariant(value);
        }

        return new()
        {
            [VariablesKey] = variables,
            [VisitsKey] = new Godot.Collections.Dictionary<string, int>(_session.Visits),
        };
    }

    /// <summary>Replaces the variables and visit counts with saved ones.</summary>
    public virtual void Load(Godot.Collections.Dictionary<string, Variant> data)
    {
        ClearState();
        if (data.TryGetValue(VariablesKey, out var variables))
        {
            foreach (var (name, value) in variables.AsGodotDictionary())
            {
                if (FromVariant(value) is { } converted)
                {
                    _session.Variables[name.AsString()] = converted;
                }
            }
        }

        if (data.TryGetValue(VisitsKey, out var visits))
        {
            foreach (var (node, count) in visits.AsGodotDictionary())
            {
                _session.Visits[node.AsString()] = count.AsInt32();
            }
        }
    }

    /// <summary>
    /// Reads a variable for the script and <c>GetVariable</c>. Override to back some
    /// variables with game state, e.g. <c>$gold</c> with the inventory, and call the base
    /// method for the rest.
    /// </summary>
    protected virtual bool TryReadVariable(string name, out Variant value)
    {
        if (_session.Variables.TryGetValue(name, out var stored))
        {
            value = ToVariant(stored);
            return true;
        }

        value = default;
        return false;
    }

    /// <summary>Writes a variable for <c>&lt;&lt;set&gt;&gt;</c> and <c>SetVariable</c>.</summary>
    protected virtual void WriteVariable(string name, Variant value)
    {
        if (FromVariant(value) is { } converted)
        {
            _session.Variables[name] = converted;
        }
    }

    /// <summary>
    /// The translation of a <c>#line:</c> id, or null to keep the script's text. Defaults to
    /// the <c>TranslationServer</c>, where the id is the message key.
    /// </summary>
    protected virtual string? Localize(string lineId)
    {
        var translated = TranslationServer.Translate(lineId).ToString();
        return translated == lineId ? null : translated;
    }

    /// <summary>
    /// Handles a <c>&lt;&lt;command&gt;&gt;</c>. The default handles <c>&lt;&lt;wait
    /// seconds&gt;&gt;</c> and emits <c>EventTriggered</c> for the rest.
    /// </summary>
    protected virtual void HandleEvent(DialogueEvent dialogueEvent)
    {
        if (dialogueEvent.Name != "wait" || !IsInsideTree())
        {
            EmitSignal(SignalName.EventTriggered, dialogueEvent.Name, dialogueEvent.Args.ToArray());
            return;
        }

        var seconds = 0.0;
        if (
            dialogueEvent.Args.Count != 1
            || !double.TryParse(
                dialogueEvent.Args[0],
                NumberStyles.Float,
                CultureInfo.InvariantCulture,
                out seconds
            )
        )
        {
            GD.PushError($"DialogueRunner '{Name}': use <<wait seconds>>, e.g. <<wait 1.5>>.");
            return;
        }

        Wait();
        var generation = _generation;
        GetTree()
            .CreateTimer(seconds)
            .Connect(
                SceneTreeTimer.SignalName.Timeout,
                Callable.From(() =>
                {
                    // Ignore the timer when the dialogue was stopped or restarted meanwhile.
                    if (generation == _generation)
                    {
                        Resume();
                    }
                }),
                (uint)ConnectFlags.OneShot
            );
    }

    // Runs a session call and emits what it stopped at. Events run straight on to the next
    // stop unless a handler waits. A script error ends the dialogue.
    private void Pump(Action step)
    {
        var generation = ++_generation;
        CurrentChoices = [];
        while (generation == _generation)
        {
            try
            {
                step();
            }
            catch (DialogueException e)
            {
                GD.PushError($"DialogueRunner '{Name}': {e.Message}");
            }

            if (_session.CurrentEvent is { } dialogueEvent)
            {
                HandleEvent(dialogueEvent);
                if (IsWaiting)
                {
                    return;
                }

                step = _session.Continue;
                continue;
            }

            if (_session.CurrentLine is { } line)
            {
                EmitSignal(SignalName.LineStarted, line.Speaker, line.Text, line.Tags.ToArray());
            }
            else if (_session.CurrentChoices.Count > 0)
            {
                CurrentChoices =
                [
                    .. _session.CurrentChoices.Where(choice =>
                        ShowUnavailableChoices || choice.IsAvailable
                    ),
                ];
                EmitSignal(
                    SignalName.ChoicesPresented,
                    CurrentChoices.Select(choice => choice.Text).ToArray(),
                    new Godot.Collections.Array<bool>(
                        CurrentChoices.Select(choice => choice.IsAvailable)
                    )
                );
            }
            else
            {
                Finish();
            }

            return;
        }
    }

    private void Finish()
    {
        _generation++;
        IsRunning = false;
        IsWaiting = false;
        CurrentChoices = [];
        EmitSignal(SignalName.DialogueEnded);
    }

    private void StoreVariable(string name, Variant value)
    {
        WriteVariable(name, value);
        EmitSignal(SignalName.VariableChanged, name, value);
    }

    private static Variant ToVariant(object value)
    {
        return value switch
        {
            bool flag => flag,
            double number when number == Math.Floor(number) && Math.Abs(number) < 1e15 =>
                (long)number,
            double number => number,
            _ => value.ToString() ?? "",
        };
    }

    // A dialogue value (a bool, double or string), or null for a Variant that isn't one.
    private static object? FromVariant(Variant variant)
    {
        return variant.VariantType switch
        {
            Variant.Type.Bool => variant.AsBool(),
            Variant.Type.Int or Variant.Type.Float => variant.AsDouble(),
            Variant.Type.String or Variant.Type.StringName => variant.AsString(),
            _ => null,
        };
    }
}
