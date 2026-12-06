#nullable enable

using System;

namespace Ouranos.Foundry.Core.Attributes;

/// <summary>
/// Makes a static method a debug command when its assembly is scanned with
/// <c>DebugCommands.RegisterAttributed</c>. The <c>DebugConsole</c> scans the game's assembly
/// when it starts. Arguments are converted to the parameter types as for any other command.
/// </summary>
[AttributeUsage(AttributeTargets.Method, AllowMultiple = false, Inherited = false)]
public sealed class DebugCommandAttribute(string name, string description = "") : Attribute
{
    public string Name { get; } = name;

    public string Description { get; } = description;
}
