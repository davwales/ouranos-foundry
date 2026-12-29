use core::cell::LazyCell;
use core::cmp::Reverse;

use bevy_app::{App, FixedUpdate, Plugin};
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{InternedScheduleLabel, ScheduleLabel};
use bevy_ecs::system::SystemParam;
use bevy_math::FloatOrd;
use bevy_time::Time;
use bevy_transform::helper::TransformHelper;

use crate::components::Hold;
use crate::{Interactable, Interactor, LooksAt};

/// Keeps every [`Interactor`] focused on what it means, and counts how long it holds.
pub struct InteractionPlugin {
    schedule: InternedScheduleLabel,
}

impl Default for InteractionPlugin {
    fn default() -> Self {
        Self::in_schedule(FixedUpdate)
    }
}

impl InteractionPlugin {
    /// Runs in another schedule than `FixedUpdate`.
    #[must_use]
    pub fn in_schedule(schedule: impl ScheduleLabel) -> Self {
        Self {
            schedule: schedule.intern(),
        }
    }
}

impl Plugin for InteractionPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Interactable>()
            .register_type::<Interactor>()
            .register_type::<LooksAt>()
            .add_message::<InteractionMessage>()
            .add_systems(
                self.schedule,
                (focus, hold).chain().in_set(InteractionSystems),
            );
    }
}

/// Where focus and holds move on.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InteractionSystems;

/// Something happened between an interactor and an interactable. Either may be gone by the time
/// this is read.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InteractionMessage {
    /// Who.
    pub interactor: Entity,
    /// With what.
    pub interactable: Entity,
    /// What happened.
    pub kind: InteractionKind,
}

/// What can happen between an interactor and an interactable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InteractionKind {
    /// A press would use it from now on.
    Focused,
    /// It is out of reach, turned off, gone, or something else is meant.
    Unfocused,
    /// The button went down, and has to stay down.
    HoldStarted,
    /// The button was let go too early, or the focus was lost.
    HoldAbandoned,
    /// It was used. This is the one to react to.
    Used,
}

/// Presses the button for an [`Interactor`], whether a player or a computer decides it.
#[derive(SystemParam)]
pub struct InteractorMut<'w, 's> {
    interactors: Query<'w, 's, &'static mut Interactor>,
    interactables: Query<'w, 's, &'static Interactable>,
    messages: MessageWriter<'w, InteractionMessage>,
}

impl InteractorMut<'_, '_> {
    /// The button goes down: uses the focus, or starts to hold it. False when there is nothing to
    /// use, so the press can mean something else.
    pub fn press(&mut self, interactor: Entity) -> bool {
        self.begin(interactor, false)
    }

    /// Uses the focus at once, even one that has to be held. False when there is nothing to use.
    pub fn use_now(&mut self, interactor: Entity) -> bool {
        self.begin(interactor, true)
    }

    /// The button comes up, which abandons a hold.
    pub fn release(&mut self, entity: Entity) {
        if let Ok(mut interactor) = self.interactors.get_mut(entity)
            && interactor.hold.is_some()
        {
            abandon(entity, &mut interactor, &mut self.messages);
        }
    }

    fn begin(&mut self, entity: Entity, at_once: bool) -> bool {
        let Ok(mut interactor) = self.interactors.get_mut(entity) else {
            return false;
        };
        // It may have gone, or been turned off, since it was focused.
        let Some((focused, interactable)) = interactor
            .focused
            .and_then(|focused| Some((focused, self.interactables.get(focused).ok()?)))
            .filter(|(_, interactable)| interactable.enabled)
        else {
            return false;
        };

        let starts_hold = interactable.hold > 0.0 && !at_once;
        let is_holding = interactor.hold.is_some();
        if starts_hold && is_holding {
            return true;
        }
        let hold = starts_hold.then_some(Hold {
            held: 0.0,
            needed: interactable.hold,
        });
        let kind = if starts_hold {
            InteractionKind::HoldStarted
        } else {
            InteractionKind::Used
        };
        // Only then, or a press alone would count as a change of the interactor.
        if starts_hold || is_holding {
            interactor.hold = hold;
        }
        self.messages.write(InteractionMessage {
            interactor: entity,
            interactable: focused,
            kind,
        });
        true
    }
}

fn focus(
    mut interactors: Query<(Entity, &mut Interactor, Option<&LooksAt>)>,
    interactables: Query<(Entity, &Interactable)>,
    transforms: TransformHelper,
    mut messages: MessageWriter<InteractionMessage>,
) {
    // Not from its GlobalTransform, which something spawned just now doesn't have yet.
    let place = |entity| {
        let at = transforms.compute_global_transform(entity).ok()?;
        Some(at.translation())
    };
    // Worked out once for everyone, and not at all when all of them have a `LooksAt`.
    let places = LazyCell::new(|| {
        let enabled = interactables.iter().filter(|(_, it)| it.enabled);
        let placed = enabled.filter_map(|(target, it)| Some((target, it, place(target)?)));
        placed.collect::<Vec<_>>()
    });
    for (entity, mut interactor, looks_at) in &mut interactors {
        let best = match looks_at {
            Some(LooksAt(target)) => target
                .filter(|target| *target != entity)
                .and_then(|target| interactables.get(target).ok())
                .filter(|(_, interactable)| interactable.enabled)
                .map(|(target, _)| target),
            None => place(entity).and_then(|from| {
                let others = places.iter().filter(|(target, ..)| *target != entity);
                let in_reach = others.filter_map(|(target, interactable, at)| {
                    let distance = interactor.distance_to(from, interactable, *at)?;
                    // The entity decides a tie, so that the focus never flickers.
                    Some((Reverse(interactable.priority), FloatOrd(distance), *target))
                });
                in_reach.min().map(|(.., target)| target)
            }),
        };
        if best == interactor.focused {
            continue;
        }

        if interactor.hold.is_some() {
            abandon(entity, &mut interactor, &mut messages);
        }
        let changes = [
            (interactor.focused, InteractionKind::Unfocused),
            (best, InteractionKind::Focused),
        ];
        interactor.focused = best;
        for (interactable, kind) in changes {
            messages.write_batch(interactable.map(|interactable| InteractionMessage {
                interactor: entity,
                interactable,
                kind,
            }));
        }
    }
}

fn hold(
    time: Res<Time>,
    mut interactors: Query<(Entity, &mut Interactor)>,
    mut messages: MessageWriter<InteractionMessage>,
) {
    for (entity, mut interactor) in &mut interactors {
        // Looked at before it is changed, or every interactor would count as changed every step.
        let (Some(focused), Some(mut hold)) = (interactor.focused, interactor.hold) else {
            continue;
        };
        hold.held += time.delta_secs_f64();
        if hold.held < hold.needed {
            interactor.hold = Some(hold);
        } else {
            interactor.hold = None;
            messages.write(InteractionMessage {
                interactor: entity,
                interactable: focused,
                kind: InteractionKind::Used,
            });
        }
    }
}

fn abandon(
    entity: Entity,
    interactor: &mut Interactor,
    messages: &mut MessageWriter<InteractionMessage>,
) {
    interactor.hold = None;
    messages.write_batch(interactor.focused.map(|interactable| InteractionMessage {
        interactor: entity,
        interactable,
        kind: InteractionKind::HoldAbandoned,
    }));
}
