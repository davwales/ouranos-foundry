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
    private static readonly List<Command> Registered = [];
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
        return Add(new MethodCommand(name, description, handler.Method, handler.Target), null);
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
        return Add(new MethodCommand(name, description, handler.Method, handler.Target), owner);
    }

    /// <summary>
    /// Adds a command that calls a Godot <see cref="Callable"/>, e.g. a GDScript function.
    /// Arguments are passed as ints, floats or bools when they parse as one, and strings
    /// otherwise. The command is removed when the callable's object is freed or, if it is a
    /// node, exits the tree.
    /// </summary>
    public static IDisposable Register(string name, string description, Callable handler)
    {
        return Add(new CallableCommand(name, description, handler), handler.Target as Node);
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
        ValidateName(name);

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
                    var command = new MethodCommand(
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
            var suggestion = Suggest(name);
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

    private static Registration Add(Command command, Node? owner)
    {
        lock (Gate)
        {
            Registered.RemoveAll(other => !other.IsLive);
            Registered.Add(command);
        }

        command.Registration.Watch(owner, command.Target, () => Remove(command));
        return command.Registration;
    }

    private static void Remove(Command command)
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

    private static List<Command> Snapshot()
    {
        lock (Gate)
        {
            return [.. Registered.Where(command => command.IsLive)];
        }
    }

    private static Command? Find(string name)
    {
        return Snapshot()
            .LastOrDefault(command =>
                string.Equals(command.Name, name, StringComparison.OrdinalIgnoreCase)
            );
    }

    // The closest name by edit distance, counting a prefix (spa → spawn) or an abbreviation
    // (dmg → damage) as close.
    private static string? Suggest(string name)
    {
        string? best = null;
        var bestDistance = int.MaxValue;
        foreach (var candidate in Commands.Select(command => command.Name))
        {
            var distance = Distance(name.ToLowerInvariant(), candidate.ToLowerInvariant());
            if (candidate.StartsWith(name, StringComparison.OrdinalIgnoreCase))
            {
                distance = Math.Min(distance, 1);
            }
            else if (name.Length > 1 && IsAbbreviation(name, candidate))
            {
                distance = Math.Min(distance, 2);
            }

            if (distance < bestDistance)
            {
                best = candidate;
                bestDistance = distance;
            }
        }

        return bestDistance <= Math.Max(2, name.Length / 3) ? best : null;
    }

    // Whether every character of name appears in candidate, in order, starting with the first.
    private static bool IsAbbreviation(string name, string candidate)
    {
        if (char.ToLowerInvariant(name[0]) != char.ToLowerInvariant(candidate[0]))
        {
            return false;
        }

        var next = 0;
        foreach (var c in candidate)
        {
            if (next < name.Length && char.ToLowerInvariant(c) == char.ToLowerInvariant(name[next]))
            {
                next++;
            }
        }

        return next == name.Length;
    }

    private static int Distance(string a, string b)
    {
        var previous = new int[b.Length + 1];
        var current = new int[b.Length + 1];
        for (var j = 0; j <= b.Length; j++)
        {
            previous[j] = j;
        }

        for (var i = 1; i <= a.Length; i++)
        {
            current[0] = i;
            for (var j = 1; j <= b.Length; j++)
            {
                var cost = a[i - 1] == b[j - 1] ? 0 : 1;
                current[j] = Math.Min(
                    Math.Min(current[j - 1] + 1, previous[j] + 1),
                    previous[j - 1] + cost
                );
            }

            (previous, current) = (current, previous);
        }

        return previous[b.Length];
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

    private static void ValidateName(string name)
    {
        if (string.IsNullOrWhiteSpace(name) || name.Any(char.IsWhiteSpace))
        {
            throw new ArgumentException(
                $"'{name}' is not a valid command name: use one word.",
                nameof(name)
            );
        }
    }

    // Disposal plus the two automatic ends: the owner exiting the tree, and the owner or the
    // handler's Godot object being freed.
    private class Registration : IDisposable
    {
        private Node? _owner;
        private GodotObject? _target;
        private Callable _onOwnerExiting;
        private Action? _remove;
        private bool _disposed;

        public bool IsLive =>
            !_disposed
            && (_owner is null || GodotObject.IsInstanceValid(_owner))
            && (_target is null || GodotObject.IsInstanceValid(_target));

        public void Watch(Node? owner, GodotObject? target, Action remove)
        {
            _owner = owner;
            _target = target;
            _remove = remove;
            if (owner is not null)
            {
                _onOwnerExiting = Callable.From(Dispose);
                owner.Connect(
                    Node.SignalName.TreeExiting,
                    _onOwnerExiting,
                    (uint)GodotObject.ConnectFlags.OneShot
                );
            }
        }

        public void Dispose()
        {
            if (_disposed)
            {
                return;
            }

            _disposed = true;
            _remove?.Invoke();
            if (
                _owner is not null
                && GodotObject.IsInstanceValid(_owner)
                && _owner.IsConnected(Node.SignalName.TreeExiting, _onOwnerExiting)
            )
            {
                _owner.Disconnect(Node.SignalName.TreeExiting, _onOwnerExiting);
            }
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

    private abstract class Command(string name, string description)
    {
        public string Name { get; } = ValidName(name);

        public string Description { get; set; } = description;

        public Registration Registration { get; } = new();

        public virtual bool IsLive => Registration.IsLive;

        public virtual GodotObject? Target => null;

        public abstract string Usage { get; }

        public abstract DebugCommandResult Invoke(IReadOnlyList<string> args);

        public virtual IEnumerable<string> Candidates(int argumentIndex)
        {
            return [];
        }

        private static string ValidName(string name)
        {
            ValidateName(name);
            return name;
        }
    }

    private sealed class MethodCommand : Command
    {
        private readonly MethodInfo _method;
        private readonly object? _target;
        private readonly ParameterInfo[] _parameters;
        private readonly bool _hasParams;

        public MethodCommand(string name, string description, MethodInfo method, object? target)
            : base(name, description)
        {
            _method = method;
            _target = target;
            _parameters = method.GetParameters();
            _hasParams =
                _parameters.Length > 0 && _parameters[^1].IsDefined(typeof(ParamArrayAttribute));
            Usage = string.Join(' ', [Name, .. _parameters.Select(DescribeParameter)]);
        }

        public override GodotObject? Target => _target as GodotObject;

        public override string Usage { get; }

        public override DebugCommandResult Invoke(IReadOnlyList<string> args)
        {
            var fixedCount = _hasParams ? _parameters.Length - 1 : _parameters.Length;
            var required = _parameters.Take(fixedCount).Count(p => !p.IsOptional);
            if (args.Count < required || (!_hasParams && args.Count > fixedCount))
            {
                return DebugCommandResult.Error($"Usage: {Usage}");
            }

            var values = new object?[_parameters.Length];
            for (var i = 0; i < fixedCount; i++)
            {
                var parameter = _parameters[i];
                if (i >= args.Count)
                {
                    values[i] = parameter.HasDefaultValue
                        ? parameter.DefaultValue
                        : Missing(parameter);
                }
                else if (
                    !TryConvert(
                        args[i],
                        parameter,
                        parameter.ParameterType,
                        out values[i],
                        out var error
                    )
                )
                {
                    return error;
                }
            }

            if (_hasParams)
            {
                var parameter = _parameters[^1];
                var elementType = parameter.ParameterType.GetElementType() ?? typeof(object);
                var rest = args.Skip(fixedCount).ToList();
                var array = Array.CreateInstance(elementType, rest.Count);
                for (var i = 0; i < rest.Count; i++)
                {
                    if (!TryConvert(rest[i], parameter, elementType, out var value, out var error))
                    {
                        return error;
                    }

                    array.SetValue(value, i);
                }

                values[^1] = array;
            }

            var result = _method.Invoke(_target, values);
            return DebugCommandResult.Ok(
                _method.ReturnType == typeof(void) ? "" : DebugArguments.Format(result)
            );
        }

        public override IEnumerable<string> Candidates(int argumentIndex)
        {
            var parameter =
                argumentIndex < _parameters.Length ? _parameters[argumentIndex]
                : _hasParams ? _parameters[^1]
                : null;
            var type = parameter?.ParameterType;
            if (type is not null && type.IsArray && _hasParams && parameter == _parameters[^1])
            {
                type = type.GetElementType();
            }

            type = type is null ? null : Nullable.GetUnderlyingType(type) ?? type;
            if (type == typeof(bool))
            {
                return ["off", "on"];
            }

            return type is { IsEnum: true }
                ? Enum.GetNames(type).Select(n => n.ToLowerInvariant())
                : [];
        }

        private bool TryConvert(
            string text,
            ParameterInfo parameter,
            Type type,
            out object? value,
            out DebugCommandResult error
        )
        {
            error = DebugCommandResult.Ok();
            if (DebugArguments.TryConvert(text, type, out value))
            {
                return true;
            }

            error = DebugCommandResult.Error(
                $"'{text}' is not valid for {parameter.Name} ({DebugArguments.DescribeType(type)}). Usage: {Usage}"
            );
            return false;
        }

        private static object? Missing(ParameterInfo parameter)
        {
            return parameter.ParameterType.IsValueType
                ? Activator.CreateInstance(parameter.ParameterType)
                : null;
        }

        private string DescribeParameter(ParameterInfo parameter)
        {
            var name = parameter.Name ?? "arg";
            if (_hasParams && parameter == _parameters[^1])
            {
                return $"[{name}...]";
            }

            return parameter.IsOptional ? $"[{name}]" : $"<{name}>";
        }
    }

    private sealed class CallableCommand(string name, string description, Callable callable)
        : Command(name, description)
    {
        public override GodotObject? Target => callable.Target;

        public override string Usage => $"{Name} [args...]";

        public override DebugCommandResult Invoke(IReadOnlyList<string> args)
        {
            var result = callable.Call([.. args.Select(ToVariant)]);
            return DebugCommandResult.Ok(
                result.VariantType == Variant.Type.Nil ? "" : result.ToString()
            );
        }

        private static Variant ToVariant(string text)
        {
            if (
                DebugArguments.TryConvert(text, typeof(long), out var value)
                && value is long integer
            )
            {
                return integer;
            }

            if (DebugArguments.TryConvert(text, typeof(double), out value) && value is double real)
            {
                return real;
            }

            return text.ToLowerInvariant() switch
            {
                "true" => true,
                "false" => false,
                _ => text,
            };
        }
    }

    private sealed class ToggleMember(Action<bool> apply) : Registration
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

    private sealed class ToggleCommand(Toggle toggle) : Command(toggle.Name, "")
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
