#nullable enable

using System;
using System.Collections.Generic;
using Godot;

namespace Ouranos.Foundry.Features.Interaction.Types;

/// <summary>
/// The logic behind an interactor, shared by both dimensions: which candidate is focused,
/// and the press or hold that uses it. Time only moves through <see cref="Advance"/>.
/// </summary>
public sealed class InteractionTracker(Node interactor)
{
    private IInteractable? _focused;
    private double _held;

    public event Action<IInteractable?>? FocusChanged;

    public event Action<float>? HoldProgressChanged;

    public event Action<IInteractable>? Interacted;

    /// <summary>The focused candidate. Null once it has been freed (a pickup that was used).</summary>
    public IInteractable? Focused =>
        _focused is GodotObject node && !GodotObject.IsInstanceValid(node) ? null : _focused;

    public bool IsHolding { get; private set; }

    public float HoldProgress =>
        IsHolding && Focused is not null ? (float)Math.Min(_held / Focused.HoldDuration, 1.0) : 0f;

    /// <summary>
    /// The candidate to focus: enabled and willing, with the highest priority, then the
    /// smallest distance. Null when there is none.
    /// </summary>
    public static IInteractable? Pick(
        IEnumerable<(IInteractable Candidate, float Distance)> candidates,
        Node interactor
    )
    {
        IInteractable? best = null;
        var bestDistance = 0f;
        foreach (var (candidate, distance) in candidates)
        {
            if (!candidate.Enabled || !candidate.CanInteract(interactor))
            {
                continue;
            }

            if (
                best is null
                || candidate.FocusPriority > best.FocusPriority
                || (candidate.FocusPriority == best.FocusPriority && distance < bestDistance)
            )
            {
                best = candidate;
                bestDistance = distance;
            }
        }

        return best;
    }

    /// <summary>Focuses the best of <paramref name="candidates"/>, or nothing.</summary>
    public void Update(IEnumerable<(IInteractable Candidate, float Distance)> candidates)
    {
        SetFocus(Pick(candidates, interactor));
    }

    /// <summary>
    /// The interact input was pressed: uses the focus, or starts holding when it has a
    /// <c>HoldDuration</c>. Returns false without a focus.
    /// </summary>
    public bool Begin()
    {
        if (Focused is null)
        {
            return false;
        }

        if (Focused.HoldDuration <= 0)
        {
            return Interact();
        }

        IsHolding = true;
        _held = 0;
        return true;
    }

    /// <summary>The interact input was released: abandons a hold.</summary>
    public void Cancel()
    {
        if (IsHolding)
        {
            IsHolding = false;
            HoldProgressChanged?.Invoke(0f);
        }
    }

    public void Advance(double delta)
    {
        if (!IsHolding || Focused is null)
        {
            return;
        }

        _held += delta;
        HoldProgressChanged?.Invoke(HoldProgress);
        if (_held >= Focused.HoldDuration)
        {
            Cancel();
            Interact();
        }
    }

    /// <summary>Uses the focus now, skipping any hold. Returns false if it refused.</summary>
    public bool Interact()
    {
        var target = Focused;
        if (target is null || !target.Interact(interactor))
        {
            return false;
        }

        Interacted?.Invoke(target);
        return true;
    }

    private void SetFocus(IInteractable? focus)
    {
        if (ReferenceEquals(focus, _focused))
        {
            return;
        }

        Cancel();
        Focused?.ExitFocus(interactor);
        _focused = focus;
        focus?.EnterFocus(interactor);
        FocusChanged?.Invoke(focus);
    }
}
