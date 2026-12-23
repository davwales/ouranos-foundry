#nullable enable

using System.Collections.Generic;
using Godot;
using Ouranos.Foundry.Features.Dialogue.Types;
using Ouranos.Foundry.Features.Dialogue.Utils;
using FileAccess = Godot.FileAccess;

namespace Ouranos.Foundry.Features.Dialogue.Resources;

/// <summary>
/// A dialogue script in a Yarn Spinner–style syntax: typed into <c>Source</c>, or read from
/// <c>SourceFile</c> (a <c>.yarn</c> or <c>.txt</c> file). It's compiled the first time it's
/// used; compile errors are pushed to the debugger with their line numbers.
/// </summary>
[GlobalClass]
public partial class DialogueGraph : Resource
{
    private DialogueProgram? _program;

    [Export(PropertyHint.MultilineText)]
    public string Source
    {
        get;
        set
        {
            field = value;
            _program = null;
        }
    } = "";

    /// <summary>
    /// A script file, used instead of <c>Source</c> when set. Exported games only include
    /// non-resource files that match the export preset's filter, e.g. <c>*.yarn</c>.
    /// </summary>
    [Export(PropertyHint.File, "*.yarn,*.txt")]
    public string SourceFile
    {
        get;
        set
        {
            field = value;
            _program = null;
        }
    } = "";

    /// <summary>The node <c>DialogueRunner.Start</c> begins at. Empty: <c>Start</c>, or the first node.</summary>
    [Export]
    public string StartNode { get; set; } = "";

    /// <summary>The compiled script. Compiles on first use, then after <c>Reload</c>.</summary>
    public DialogueProgram Program => _program ??= Compile();

    public IReadOnlyList<string> Errors => Program.Errors;

    public static DialogueGraph FromSource(string source, string startNode = "")
    {
        return new DialogueGraph { Source = source, StartNode = startNode };
    }

    public static DialogueGraph FromFile(string path, string startNode = "")
    {
        return new DialogueGraph { SourceFile = path, StartNode = startNode };
    }

    /// <summary>Compiles the script again, e.g. after its file changed.</summary>
    public void Reload()
    {
        _program = null;
    }

    /// <summary><c>StartNode</c>, else <c>Start</c>, else the first node.</summary>
    public string ResolveStartNode()
    {
        if (StartNode.Length > 0)
        {
            return StartNode;
        }

        var names = Program.NodeNames;
        return Program.HasNode(DialogueCompiler.DefaultNodeName) || names.Count == 0
            ? DialogueCompiler.DefaultNodeName
            : names[0];
    }

    private DialogueProgram Compile()
    {
        var name =
            SourceFile.Length > 0 ? SourceFile
            : ResourcePath is { Length: > 0 } path ? path
            : "dialogue";
        var source = Source;
        if (SourceFile.Length > 0)
        {
            source = FileAccess.FileExists(SourceFile)
                ? FileAccess.GetFileAsString(SourceFile)
                : "";
            if (source.Length == 0)
            {
                GD.PushError(
                    $"DialogueGraph: can't read '{SourceFile}' ({FileAccess.GetOpenError()})."
                );
            }
        }

        var program = DialogueCompiler.Compile(source, name);
        foreach (var error in program.Errors)
        {
            GD.PushError($"DialogueGraph: {error}");
        }

        return program;
    }
}
