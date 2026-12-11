#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using Godot;
using Ouranos.Foundry.Core.Attributes;
using Ouranos.Foundry.Core.Utils;

namespace Ouranos.Foundry.Core.Types;

/// <summary>
/// The global registry of debug commands and toggles. Any code registers here, including
/// Core and features, without a reference to the console that runs them (the
/// <c>DebugConsole</c> feature, or your own UI). Commands are plain delegates whose
/// parameters are converted from the typed text:
/// <code>DebugCommands.Register(this, "give", "Give an item", (string item, int count = 1) =&gt; ...);</code>
/// <para>
/// Names are matched ignoring case. Registering a name that is already taken shadows the
/// earlier command until the newer one is removed. Run commands on the main thread when they
/// touch the scene tree.
/// </para>
/// </summary>
public static class DebugCommands
{
    private static readonly object Gate = new();
    private static readonly List<DebugCommand> Registered = [];
    private static readonly Dictionary<string, Toggle> Toggles = new(
        StringComparer.OrdinalIgnoreCase
    );

    /// <summary>The live commands, sorted by name, one per name.</summary>
    public static IReadOnlyList<DebugCommandInfo> Commands
    {
        get
        {
            return
            [
                .. Snapshot()
                    .GroupBy(command => command.Name, StringComparer.OrdinalIgnoreCase)
                    .Select(group => group.Last())
                    .OrderBy(command => command.Name, StringComparer.OrdinalIgnoreCase)
                    .Select(command => new DebugCommandInfo(
                        command.Name,
                        command.Description,
                        command.Usage
                    )),
            ];
        }
    }

    /// <summary>
    /// Adds a command until the returned registration is disposed. <paramref name="handler"/>
    /// can be any delegate; its parameters may be strings, numbers, bools, enums and vectors,
    /// with defaults and a trailing <c>params</c> array. A non-null return value is printed.
    /// If the handler is a method of a Godot object that is freed, the command goes with it.
    /// </summary>
    public static IDisposable Register(string name, string description, Delegate handler)
    {
        ArgumentNullException.ThrowIfNull(handler);
        return Add(new MethodDebugCommand(name, description, handler.Method, handler.Target), null);
    }

    /// <summary>
    /// Like <see cref="Register(string, string, Delegate)"/>, but the command is also removed
    /// when <paramref name="owner"/> exits the scene tree. Register in <c>_EnterTree</c> for
    /// nodes that can leave and re-enter the tree.
    /// </summary>
    public static IDisposable Register(
        Node owner,
        string name,
        string description,
        Delegate handler
    )
    {
        ArgumentNullException.ThrowIfNull(owner);
        ArgumentNullException.ThrowIfNull(handler);
        return Add(
            new MethodDebugCommand(name, description, handler.Method, handler.Target),
            owner
        );
    }

    /// <summary>
    /// Adds a command that calls a Godot <see cref="Callable"/>, e.g. a GDScript function.
    /// Arguments are passed as ints, floats or bools when they parse as one, and strings
    /// otherwise. The command is removed when the callable's object is freed or, if it is a
    /// node, exits the tree.
    /// </summary>
    public static IDisposable Register(string name, string description, Callable handler)
    {
        return Add(new CallableDebugCommand(name, description, handler), handler.Target as Node);
    }

    /// <summary>
    /// Adds <paramref name="apply"/> to the on/off toggle <paramref name="name"/>, which any
    /// number of owners can share: every label of a kind, every overlay layer. The command
    /// flips the toggle (<c>state_labels</c>) or sets it (<c>state_labels off</c>) for all of
    /// them. The first registration sets the toggle to <paramref name="initial"/>; the
    /// toggle then remembers its value, and every registration, including later ones in a
    /// new scene, has <paramref name="apply"/> called with it straight away.
    /// </summary>
    public static IDisposable RegisterToggle(
        Node? owner,
        string name,
        string description,
        Action<bool> apply,
        bool initial = true
    )
    {
        ArgumentNullException.ThrowIfNull(apply);
        DebugCommand.ValidateName(name);

        Toggle? toggle;
        var member = new ToggleMember(apply);
        lock (Gate)
        {
            if (!Toggles.TryGetValue(name, out toggle))
            {
                toggle = new Toggle(name, initial);
                Toggles[name] = toggle;
            }

            toggle.Members.RemoveAll(other => !other.IsLive);
            if (toggle.Members.Count == 0)
            {
                toggle.Command.Description = description;
                Registered.Remove(toggle.Command);
                Registered.Add(toggle.Command);
            }

            toggle.Members.Add(member);
        }

        member.Watch(owner, apply.Target as GodotObject, () => RemoveMember(toggle, member));
        apply(toggle.Value);
        return member;
    }

    /// <summary>
    /// Registers every static method in <paramref name="assembly"/> marked with
    /// <see cref="DebugCommandAttribute"/>. Dispose the result to remove them all.
    /// </summary>
    public static IDisposable RegisterAttributed(Assembly assembly)
    {
        var registrations = new List<IDisposable>();
        foreach (var type in LoadableTypes(assembly))
        {
            const BindingFlags flags =
                BindingFlags.Static
                | BindingFlags.Public
                | BindingFlags.NonPublic
                | BindingFlags.DeclaredOnly;
            foreach (var method in type.GetMethods(flags))
            {
                if (method.GetCustomAttribute<DebugCommandAttribute>() is { } attribute)
                {
                    var command = new MethodDebugCommand(
                        attribute.Name,
                        attribute.Description,
                        method,
                        null
                    );
                    registrations.Add(Add(command, null));
                }
            }
        }

        return new Group(registrations);
    }

    /// <summary>Whether a live command has this name.</summary>
    public static bool Has(string name)
    {
        return Find(name) is not null;
    }

    /// <summary>
    /// Runs one command line, e.g. <c>give "iron sword" 2</c>. Never throws: an unknown
    /// command, bad arguments or a handler that throws come back as an error result.
    /// </summary>
    public static DebugCommandResult Execute(string line)
    {
        var parts = DebugArguments.Split(line);
        if (parts.Count == 0)
        {
            return DebugCommandResult.Ok();
        }

        var name = parts[0];
        if (Find(name) is not { } command)
        {
            var suggestion = NameSuggestion.Closest(name, Commands.Select(command => command.Name));
            return DebugCommandResult.Error(
                suggestion is null
                    ? $"Unknown command '{name}'. Type 'help' for a list."
                    : $"Unknown command '{name}'. Did you mean '{suggestion}'?"
            );
        }

        try
        {
            return command.Invoke(parts.Skip(1).ToList());
        }
        catch (Exception e)
        {
            var inner = e is TargetInvocationException { InnerException: { } cause } ? cause : e;
            return DebugCommandResult.Error($"{command.Name} failed: {inner.Message}");
        }
    }

    /// <summary>
    /// Completes the last word of <paramref name="input"/>. Returns whole lines, sorted: the
    /// command names that start with the first word, or the values the current argument
    /// accepts (<c>on</c>/<c>off</c>, enum names). Empty when nothing matches.
    /// </summary>
    public static IReadOnlyList<string> Complete(string input)
    {
        var parts = DebugArguments.Split(input);
        var endsWithSpace = input.Length > 0 && char.IsWhiteSpace(input[^1]);
        if (parts.Count == 0 || (parts.Count == 1 && !endsWithSpace))
        {
            var prefix = parts.Count == 0 ? "" : parts[0];
            return
            [
                .. Commands
                    .Select(command => command.Name)
                    .Where(name => name.StartsWith(prefix, StringComparison.OrdinalIgnoreCase)),
            ];
        }

        if (Find(parts[0]) is not { } command)
        {
            return [];
        }

        var index = endsWithSpace ? parts.Count - 1 : parts.Count - 2;
        var partial = endsWithSpace ? "" : parts[^1];
        var head = string.Join(' ', parts.Take(index + 1).Select(Quote));
        return
        [
            .. command
                .Candidates(index)
                .Where(value => value.StartsWith(partial, StringComparison.OrdinalIgnoreCase))
                .Order(StringComparer.OrdinalIgnoreCase)
                .Select(value => $"{head} {value}"),
        ];
    }

    private static string Quote(string part)
    {
        return part.Any(char.IsWhiteSpace) || part.Length == 0 ? $"\"{part}\"" : part;
    }

    private static OwnedRegistration Add(DebugCommand command, Node? owner)
    {
        lock (Gate)
        {
            Registered.RemoveAll(other => !other.IsLive);
            Registered.Add(command);
        }

        command.Registration.Watch(owner, command.Target, () => Remove(command));
        return command.Registration;
    }

    private static void Remove(DebugCommand command)
    {
        lock (Gate)
        {
            Registered.Remove(command);
        }
    }

    private static void RemoveMember(Toggle toggle, ToggleMember member)
    {
        lock (Gate)
        {
            toggle.Members.Remove(member);
            if (toggle.Members.Count(other => other.IsLive) == 0)
            {
                Registered.Remove(toggle.Command);
            }
        }
    }

    private static List<DebugCommand> Snapshot()
    {
        lock (Gate)
        {
            return [.. Registered.Where(command => command.IsLive)];
        }
    }

    private static DebugCommand? Find(string name)
    {
        return Snapshot()
            .LastOrDefault(command =>
                string.Equals(command.Name, name, StringComparison.OrdinalIgnoreCase)
            );
    }

    private static IEnumerable<Type> LoadableTypes(Assembly assembly)
    {
        try
        {
            return assembly.GetTypes();
        }
        catch (ReflectionTypeLoadException e)
        {
            return e.Types.OfType<Type>();
        }
    }

    private sealed class Group(List<IDisposable> registrations) : IDisposable
    {
        public void Dispose()
        {
            foreach (var registration in registrations)
            {
                registration.Dispose();
            }
        }
    }

    private sealed class ToggleMember(Action<bool> apply) : OwnedRegistration
    {
        public Action<bool> Apply { get; } = apply;
    }

    private sealed class Toggle
    {
        public Toggle(string name, bool value)
        {
            Name = name;
            Value = value;
            Command = new ToggleCommand(this);
        }

        public string Name { get; }

        public bool Value { get; set; }

        public List<ToggleMember> Members { get; } = [];

        public ToggleCommand Command { get; }
    }

    private sealed class ToggleCommand(Toggle toggle) : DebugCommand(toggle.Name, "")
    {
        public override bool IsLive
        {
            get
            {
                lock (Gate)
                {
                    return toggle.Members.Any(member => member.IsLive);
                }
            }
        }

        public override string Usage => $"{Name} [on|off]";

        public override DebugCommandResult Invoke(IReadOnlyList<string> args)
        {
            bool value;
            if (args.Count == 0)
            {
                value = !toggle.Value;
            }
            else if (args.Count == 1 && DebugArguments.ParseBool(args[0]) is { } parsed)
            {
                value = parsed;
            }
            else
            {
                return DebugCommandResult.Error($"Usage: {Usage}");
            }

            List<ToggleMember> members;
            lock (Gate)
            {
                toggle.Value = value;
                members = [.. toggle.Members.Where(member => member.IsLive)];
            }

            foreach (var member in members)
            {
                member.Apply(value);
            }

            return DebugCommandResult.Ok($"{Name}: {(value ? "on" : "off")}");
        }

        public override IEnumerable<string> Candidates(int argumentIndex)
        {
            return argumentIndex == 0 ? ["off", "on"] : [];
        }
    }
}
