using Ouranos.Foundry.Features.Dialogue.Nodes;
using Ouranos.Foundry.Features.Dialogue.Types;

namespace Ouranos.Foundry.Tests.Features.Dialogue;

/// <summary>A runner that backs <c>$gold</c> with game state, as a game would.</summary>
public partial class InventoryDialogueRunner : DialogueRunner
{
    public int Gold { get; private set; } = 100;

    protected override bool TryReadVariable(string name, out DialogueValue value)
    {
        if (name == "gold")
        {
            value = Gold;
            return true;
        }

        return base.TryReadVariable(name, out value);
    }

    protected override void WriteVariable(string name, DialogueValue value)
    {
        if (name == "gold")
        {
            Gold = (int)value.AsNumber();
            return;
        }

        base.WriteVariable(name, value);
    }
}
