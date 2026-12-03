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

    private readonly DialogueHost _store = new();
    private DialogueSession? _session;
    private bool _active;
    private bool _waiting;

    // Bumped on every Start, Stop and step, so a handler that moves the dialogue on stops the
    // outer loop from acting on a stale step.
    private int _generation;

    public DialogueRunner()
    {
        _store.Localizer = lineId => Localize(lineId);
    }

    public bool IsRunning => _active;

    /// <summary>True while an event handler holds the dialogue with <c>Wait</c>.</summary>
    public bool IsWaiting => _waiting;

    public DialogueGraph? CurrentGraph { get; private set; }

    public string CurrentNode => _session?.CurrentNode ?? "";

    /// <summary>The line being shown, or null.</summary>
    public DialogueLine? CurrentLine => _session?.CurrentLine;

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
        if (graph is null)
        {
            GD.PushError($"DialogueRunner '{Name}': no graph to start; set Graph or pass one.");
            return false;
        }

        if (!graph.Program.IsValid)
        {
            GD.PushError($"DialogueRunner '{Name}': the graph has errors, see above.");
            return false;
        }

        node = node.Length > 0 ? node : graph.ResolveStartNode();
        if (!graph.Program.HasNode(node))
        {
            GD.PushError($"DialogueRunner '{Name}': the graph has no node '{node}'.");
            return false;
        }

        CurrentGraph = graph;
        _session = new DialogueSession(graph.Program, new RunnerHost(this));
        _session.NodeStarted += OnNodeStarted;
        _active = true;
        _generation++;
        EmitSignal(SignalName.DialogueStarted, node);
        Pump(Step(() => _session.Start(node)));
        return true;
    }

    /// <summary>Moves past the current line. Returns false when no line is showing.</summary>
    public bool Advance()
    {
        if (!_active || _waiting || _session?.Step != DialogueStep.Line)
        {
            return false;
        }

        Pump(Step(_session.Continue));
        return true;
    }

    /// <summary>Picks one of <c>CurrentChoices</c> by its position in that list.</summary>
    public bool Choose(int index)
    {
        if (!_active || _session?.Step != DialogueStep.Choices)
        {
            return false;
        }

        if (index < 0 || index >= CurrentChoices.Count || !CurrentChoices[index].IsAvailable)
        {
            GD.PushError($"DialogueRunner '{Name}': choice {index} isn't available.");
            return false;
        }

        var choice = CurrentChoices[index].Index;
        Pump(Step(() => _session.Choose(choice)));
        return true;
    }

    /// <summary>Ends the dialogue now. Emits <c>DialogueEnded</c> if one was running.</summary>
    public void Stop()
    {
        if (!_active)
        {
            return;
        }

        _session?.Stop();
        Finish();
    }

    /// <summary>
    /// From an <c>EventTriggered</c> handler: holds the dialogue until <c>Resume</c>, e.g.
    /// while a cutscene plays. <c>Advance</c> does nothing meanwhile.
    /// </summary>
    public void Wait()
    {
        if (_active && _session?.Step == DialogueStep.Event)
        {
            _waiting = true;
        }
        else
        {
            GD.PushWarning(
                $"DialogueRunner '{Name}': Wait() only works from an EventTriggered handler."
            );
        }
    }

    /// <summary>Continues a dialogue held by <c>Wait</c>.</summary>
    public void Resume()
    {
        if (!_waiting || _session is null)
        {
            return;
        }

        _waiting = false;
        Pump(Step(_session.Continue));
    }

    /// <summary>The character whose <c>Name</c> is <paramref name="speaker"/>, or null.</summary>
    public DialogueCharacter? GetCharacter(string speaker)
    {
        return Characters.FirstOrDefault(character => character?.Name == speaker);
    }

    /// <summary>A variable's value (name with or without <c>$</c>), or null when unset.</summary>
    public Variant GetVariable(string name)
    {
        return TryReadVariable(Normalize(name), out var value) ? ToVariant(value) : default;
    }

    /// <summary>Sets a variable to a bool, number or string. Emits <c>VariableChanged</c>.</summary>
    public void SetVariable(string name, Variant value)
    {
        if (!TryFromVariant(value, out var converted))
        {
            GD.PushError(
                $"DialogueRunner '{Name}': ${Normalize(name)} can't hold a {value.VariantType}; use a bool, number or string."
            );
            return;
        }

        StoreVariable(Normalize(name), converted);
    }

    /// <summary>How many times the dialogue has left <paramref name="node"/>.</summary>
    public int GetVisitCount(string node)
    {
        return _store.GetVisitCount(node);
    }

    /// <summary>Forgets every variable and visit count, e.g. for a new game.</summary>
    public void ClearState()
    {
        _store.Clear();
    }

    /// <summary>
    /// Adds a function scripts can call, e.g.
    /// <c>RegisterFunction("has_item", (string id) =&gt; inventory.Has(id))</c>. Parameters
    /// and the result may be <c>double</c>, <c>float</c>, <c>int</c>, <c>long</c>,
    /// <c>bool</c> or <c>string</c>.
    /// </summary>
    public void RegisterFunction(string name, Delegate function)
    {
        _store.RegisterFunction(name, function);
    }

    /// <summary>
    /// The GDScript form of <c>RegisterFunction</c>: the callable receives the arguments as
    /// Variants and returns a bool, number or string.
    /// </summary>
    public void RegisterCallable(string name, Callable callable)
    {
        _store.RegisterFunction(name, args =>
        {
            var result = callable.Call([.. args.Select(ToVariant)]);
            return TryFromVariant(result, out var value)
                ? value
                : throw new DialogueException(
                    $"{name}() returned a {result.VariantType}; return a bool, number or string."
                );
        });
    }

    public void UnregisterFunction(string name)
    {
        _store.UnregisterFunction(name);
    }

    /// <summary>
    /// Saves the variables the runner stores (see <c>TryReadVariable</c>) and visit counts.
    /// </summary>
    public virtual Godot.Collections.Dictionary<string, Variant> Save()
    {
        var variables = new Godot.Collections.Dictionary<string, Variant>();
        foreach (var (name, value) in _store.Variables)
        {
            variables[name] = ToVariant(value);
        }

        var visits = new Godot.Collections.Dictionary<string, Variant>();
        foreach (var (node, count) in _store.VisitCounts)
        {
            visits[node] = count;
        }

        return new() { [VariablesKey] = variables, [VisitsKey] = visits };
    }

    /// <summary>Replaces the variables and visit counts with saved ones.</summary>
    public virtual void Load(Godot.Collections.Dictionary<string, Variant> data)
    {
        _store.Clear();
        if (data.TryGetValue(VariablesKey, out var variables))
        {
            foreach (var (name, value) in variables.AsGodotDictionary())
            {
                if (TryFromVariant(value, out var converted))
                {
                    _store.SetVariable(name.AsString(), converted);
                }
            }
        }

        if (data.TryGetValue(VisitsKey, out var visits))
        {
            foreach (var (node, count) in visits.AsGodotDictionary())
            {
                _store.SetVisitCount(node.AsString(), count.AsInt32());
            }
        }
    }

    /// <summary>
    /// Reads a variable for the script and <c>GetVariable</c>. Override to back some
    /// variables with game state, e.g. <c>$gold</c> with the inventory, and call the base
    /// method for the rest.
    /// </summary>
    protected virtual bool TryReadVariable(string name, out DialogueValue value)
    {
        return _store.TryGetVariable(name, out value);
    }

    /// <summary>Writes a variable for <c>&lt;&lt;set&gt;&gt;</c> and <c>SetVariable</c>.</summary>
    protected virtual void WriteVariable(string name, DialogueValue value)
    {
        _store.SetVariable(name, value);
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
        if (dialogueEvent.Name == "wait" && IsInsideTree())
        {
            if (
                dialogueEvent.Args.Count != 1
                || !double.TryParse(
                    dialogueEvent.Args[0],
                    NumberStyles.Float,
                    CultureInfo.InvariantCulture,
                    out var seconds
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
            return;
        }

        EmitSignal(SignalName.EventTriggered, dialogueEvent.Name, dialogueEvent.Args.ToArray());
    }

    private void Pump(DialogueStep step)
    {
        var generation = ++_generation;
        while (true)
        {
            switch (step)
            {
                case DialogueStep.Line:
                    var line = _session!.CurrentLine!;
                    EmitSignal(
                        SignalName.LineStarted,
                        line.Speaker,
                        line.Text,
                        line.Tags.ToArray()
                    );
                    return;

                case DialogueStep.Choices:
                    CurrentChoices =
                    [
                        .. _session!.CurrentChoices.Where(choice =>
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
                    return;

                case DialogueStep.Event:
                    HandleEvent(_session!.CurrentEvent!);
                    if (generation != _generation || _waiting || !_active)
                    {
                        return;
                    }

                    step = Step(_session.Continue);
                    continue;

                default:
                    Finish();
                    return;
            }
        }
    }

    // Runs a session call; a script error ends the dialogue.
    private DialogueStep Step(Func<DialogueStep> action)
    {
        CurrentChoices = [];
        try
        {
            return action();
        }
        catch (DialogueException e)
        {
            var source =
                CurrentGraph?.SourceFile is { Length: > 0 } file ? file
                : CurrentGraph?.ResourcePath is { Length: > 0 } path ? path
                : "dialogue";
            GD.PushError($"DialogueRunner '{Name}': {source}: {e}");
            return DialogueStep.Ended;
        }
    }

    private void Finish()
    {
        if (!_active)
        {
            return;
        }

        _generation++;
        _active = false;
        _waiting = false;
        CurrentChoices = [];
        if (_session is not null)
        {
            _session.NodeStarted -= OnNodeStarted;
        }

        EmitSignal(SignalName.DialogueEnded);
    }

    private void StoreVariable(string name, DialogueValue value)
    {
        WriteVariable(name, value);
        EmitSignal(SignalName.VariableChanged, name, ToVariant(value));
    }

    private void OnNodeStarted(string node)
    {
        EmitSignal(SignalName.NodeStarted, node);
    }

    private static string Normalize(string name)
    {
        return name.TrimStart('$');
    }

    private static Variant ToVariant(DialogueValue value)
    {
        switch (value.Type)
        {
            case DialogueValueType.Bool:
                return value.AsBool();
            case DialogueValueType.String:
                return value.ToString();
            default:
                var number = value.AsNumber();
                return number == Math.Floor(number) && Math.Abs(number) < 1e15
                    ? Variant.From((long)number)
                    : Variant.From(number);
        }
    }

    private static bool TryFromVariant(Variant variant, out DialogueValue value)
    {
        switch (variant.VariantType)
        {
            case Variant.Type.Bool:
                value = variant.AsBool();
                return true;
            case Variant.Type.Int:
                value = (double)variant.AsInt64();
                return true;
            case Variant.Type.Float:
                value = variant.AsDouble();
                return true;
            case Variant.Type.String:
            case Variant.Type.StringName:
                value = variant.AsString();
                return true;
            default:
                value = default;
                return false;
        }
    }

    // Routes the session's reads and writes through the runner's virtual methods.
    private sealed class RunnerHost(DialogueRunner runner) : IDialogueHost
    {
        public bool TryGetVariable(string name, out DialogueValue value)
        {
            return runner.TryReadVariable(name, out value);
        }

        public void SetVariable(string name, DialogueValue value)
        {
            runner.StoreVariable(name, value);
        }

        public int GetVisitCount(string node)
        {
            return runner._store.GetVisitCount(node);
        }

        public void MarkVisited(string node)
        {
            runner._store.MarkVisited(node);
        }

        public bool TryCallFunction(
            string name,
            IReadOnlyList<DialogueValue> args,
            out DialogueValue result
        )
        {
            return runner._store.TryCallFunction(name, args, out result);
        }

        public string? Localize(string lineId)
        {
            return runner._store.Localize(lineId);
        }
    }
}
