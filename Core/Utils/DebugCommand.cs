#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>One entry in <see cref="DebugCommands"/>: a name, and how to run and complete it.</summary>
internal abstract class DebugCommand(string name, string description)
{
    public string Name { get; } = ValidateName(name);

    public string Description { get; set; } = description;

    public OwnedRegistration Registration { get; } = new();

    public virtual bool IsLive => Registration.IsLive;

    public virtual GodotObject? Target => null;

    public abstract string Usage { get; }

    public abstract DebugCommandResult Invoke(IReadOnlyList<string> args);

    public virtual IEnumerable<string> Candidates(int argumentIndex)
    {
        return [];
    }

    /// <summary>Returns <paramref name="name"/>, or throws when it isn't one word.</summary>
    public static string ValidateName(string name)
    {
        if (string.IsNullOrWhiteSpace(name) || name.Any(char.IsWhiteSpace))
        {
            throw new ArgumentException(
                $"'{name}' is not a valid command name: use one word.",
                nameof(name)
            );
        }

        return name;
    }
}
