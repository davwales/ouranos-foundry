#nullable enable

namespace Ouranos.Foundry.Core.Types;

/// <summary>
/// The outcome of a debug command line. <c>Output</c> is the text to show: empty when the
/// command printed nothing, or the error message when <c>Success</c> is false.
/// </summary>
public sealed record DebugCommandResult(bool Success, string Output)
{
    public static DebugCommandResult Ok(string output = "")
    {
        return new DebugCommandResult(true, output);
    }

    public static DebugCommandResult Error(string message)
    {
        return new DebugCommandResult(false, message);
    }
}
