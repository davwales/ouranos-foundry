use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemParam;
use bevy_math::{FloatOrd, Vec3};

use crate::components::runs_out;
use crate::{CombatRoot, Hitbox, Hurtbox, Payload, Projectile, Team};

/// Something happened in a fight. Every entity in it may be gone by the time this is read.
#[derive(Message, Clone, Debug, PartialEq)]
pub enum CombatMessage<P: Payload> {
    /// A hit landed. This is the one that hurts.
    Hit(Hit<P>),
    /// Something solid stopped a projectile, which is despawned.
    Blocked {
        /// What was stopped.
        projectile: Entity,
        /// What it ran into.
        by: Entity,
        /// Who is credited for the projectile.
        source: Entity,
        /// What it carried.
        payload: P,
        /// Where it touched the wall.
        at: Vec3,
    },
    /// A projectile came to the end of its range or its lifetime, and is despawned.
    Expired {
        /// What ended.
        projectile: Entity,
        /// Who is credited for the projectile.
        source: Entity,
        /// What it carried.
        payload: P,
        /// Where it ended.
        at: Vec3,
    },
    /// A hurtbox refuses every hit from now on.
    InvulnerabilityStarted {
        /// Which one.
        hurtbox: Entity,
    },
    /// A hurtbox can be hit again.
    InvulnerabilityEnded {
        /// Which one.
        hurtbox: Entity,
    },
}

/// A hit that landed.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit<P> {
    /// What hit: the sword, the arrow.
    pub hitbox: Entity,
    /// Who is credited: the character with the sword or the bow.
    pub source: Entity,
    /// What was hit.
    pub hurtbox: Entity,
    /// Whose hurtbox it is: the character who should lose life.
    pub target: Entity,
    /// What the hitbox carried.
    pub payload: P,
    /// Where it hit.
    pub at: Vec3,
}

/// Something in the way of a projectile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    /// What is in the way.
    pub entity: Entity,
    /// How far the projectile gets before it touches it. 0 when it does already.
    pub distance: f32,
    /// Where they touch.
    pub at: Vec3,
    /// Whether it stops a projectile that can't hit it.
    pub solid: bool,
}

/// Swings, hits and protects, for any system.
#[derive(SystemParam)]
pub struct CombatMut<'w, 's, P: Payload, T: Team = ()> {
    hitboxes: Query<'w, 's, &'static mut Hitbox<P, T>>,
    hurtboxes: Query<'w, 's, (Entity, &'static mut Hurtbox<T>)>,
    projectiles: Query<'w, 's, &'static mut Projectile>,
    parents: Query<'w, 's, &'static ChildOf>,
    roots: Query<'w, 's, (), With<CombatRoot>>,
    warned: Local<'s, bool>,
    messages: MessageWriter<'w, CombatMessage<P>>,
    commands: Commands<'w, 's>,
}

impl<P: Payload, T: Team> CombatMut<'_, '_, P, T> {
    /// Switches a hitbox on for this long, as a fresh swing that has hit nobody yet. 0 is a single
    /// step, and `f64::INFINITY` lasts until [`stop`](Self::stop). False if there is no such
    /// hitbox.
    pub fn swing(&mut self, hitbox: Entity, seconds: f64) -> bool {
        self.hitboxes
            .get_mut(hitbox)
            .map(|mut hitbox| hitbox.swing(seconds))
            .is_ok()
    }

    /// Switches a hitbox off. False if there is no such hitbox.
    pub fn stop(&mut self, hitbox: Entity) -> bool {
        self.hitboxes
            .get_mut(hitbox)
            .map(|mut hitbox| hitbox.stop())
            .is_ok()
    }

    /// Hits without physics: a ray, a spell, a script. Returns whether the hit landed.
    ///
    /// Teams and invulnerability decide as always. But it doesn't matter whether the hitbox is
    /// switched on or whom it hit before, so call it once for every shot.
    pub fn hit(&mut self, hitbox: Entity, hurtbox: Entity, at: Vec3) -> bool {
        let (Ok(from), Ok((_, to))) = (self.hitboxes.get(hitbox), self.hurtboxes.get(hurtbox))
        else {
            return false;
        };
        let source = from.source.unwrap_or_else(|| self.whose(hitbox));
        let target = to.owner.unwrap_or_else(|| self.whose(hurtbox));
        let has_teams = from.team.is_some() && to.team.is_some();
        let allies = has_teams && from.team == to.team;
        if source == target {
            // Nobody is on two teams, so these are two characters. Without a word, they would only
            // never hit each other.
            if has_teams && !allies && !*self.warned {
                *self.warned = true;
                log::warn!(
                    "{hitbox} never hits {hurtbox}, because both belong to {source}. \
                     If that is a level, put a CombatRoot on every character in it"
                );
            }
            return false;
        }
        if allies || to.is_invulnerable() {
            return false;
        }

        let window = to.invulnerable_after_hit;
        self.messages.write(CombatMessage::Hit(Hit {
            hitbox,
            source,
            hurtbox,
            target,
            payload: from.payload.clone(),
            at,
        }));
        self.make_invulnerable(hurtbox, window);
        true
    }

    /// Makes a hurtbox refuse every hit for this long, or until
    /// [`end_invulnerability`](Self::end_invulnerability) with `f64::INFINITY`. Never shortens
    /// what is left of an earlier one. Returns whether it was vulnerable before.
    pub fn make_invulnerable(&mut self, hurtbox: Entity, seconds: f64) -> bool {
        let started = self
            .hurtboxes
            .get_mut(hurtbox)
            .is_ok_and(|(_, mut hurtbox)| hurtbox.protect(seconds));
        if started {
            self.messages
                .write(CombatMessage::InvulnerabilityStarted { hurtbox });
        }
        started
    }

    /// Makes a hurtbox vulnerable again. Returns whether it was invulnerable.
    pub fn end_invulnerability(&mut self, hurtbox: Entity) -> bool {
        let ended = self
            .hurtboxes
            .get_mut(hurtbox)
            .is_ok_and(|(_, mut hurtbox)| hurtbox.expose());
        if ended {
            self.messages
                .write(CombatMessage::InvulnerabilityEnded { hurtbox });
        }
        ended
    }

    /// A hitbox, to change what its next swing carries.
    #[must_use]
    pub fn hitbox_mut(&mut self, entity: Entity) -> Option<Mut<'_, Hitbox<P, T>>> {
        self.hitboxes.get_mut(entity).ok()
    }

    /// A hurtbox, to see whether it is invulnerable.
    #[must_use]
    pub fn hurtbox(&self, entity: Entity) -> Option<&Hurtbox<T>> {
        self.hurtboxes.get(entity).ok().map(|(_, hurtbox)| hurtbox)
    }

    /// Tells that a hitbox touches a hurtbox in this step. The hit lands if the hitbox is on and
    /// it is that one's turn. The plugin calls this for all that overlaps: only a game without
    /// Avian needs it.
    pub fn touch(&mut self, hitbox: Entity, hurtbox: Entity, at: Vec3) -> bool {
        let ready = self
            .hitboxes
            .get(hitbox)
            .is_ok_and(|hitbox| hitbox.can_strike(hurtbox));
        let lands = ready && self.hit(hitbox, hurtbox, at);
        if lands && let Ok(mut hitbox) = self.hitboxes.get_mut(hitbox) {
            hitbox.record(hurtbox);
        }
        lands
    }

    /// Flies a projectile for one step, and returns how far it got. `sweep` is given the way ahead
    /// and finds what is in it, in any order. The plugin calls this for every projectile, and
    /// moves it: only a game without Avian needs it.
    pub fn fly(
        &mut self,
        projectile: Entity,
        from: Vec3,
        seconds: f64,
        sweep: impl FnOnce(Vec3) -> Vec<Contact>,
    ) -> Vec3 {
        let (Ok(flight), Ok(hitbox)) = (
            self.projectiles.get(projectile),
            self.hitboxes.get(projectile),
        ) else {
            return Vec3::ZERO;
        };
        // Only one that is named or marked has its walls spared: the topmost parent may be the
        // whole level.
        let shooter = hitbox.source.or_else(|| self.marked(projectile));
        let source = shooter.unwrap_or_else(|| self.whose(projectile));
        // A velocity that is not finite comes back as no speed at all.
        let (direction, speed) = flight.velocity.normalize_and_length();
        let length = (speed * seconds as f32).min(flight.range).max(0.0);

        let mut contacts = sweep(direction * length);
        // Where a wall begins together with a hurtbox, the hurtbox comes first.
        contacts.sort_by_key(|contact| {
            let is_wall = !self.hurtboxes.contains(contact.entity);
            (FloatOrd(contact.distance), is_wall, contact.entity)
        });
        for contact in contacts {
            let way = direction * contact.distance;
            if self.hurtboxes.contains(contact.entity) {
                if self.touch(projectile, contact.entity, contact.at) && self.use_up(projectile) {
                    self.commands.entity(projectile).try_despawn();
                    return way;
                }
            } else if contact.solid
                && !shooter.is_some_and(|shooter| self.belongs_to(contact.entity, shooter))
            {
                self.end(projectile, |payload| CombatMessage::Blocked {
                    projectile,
                    by: contact.entity,
                    source,
                    payload,
                    at: contact.at,
                });
                return way;
            }
        }

        let way = direction * length;
        if self.tire(projectile, length, seconds) {
            self.end(projectile, |payload| CombatMessage::Expired {
                projectile,
                source,
                payload,
                at: from + way,
            });
        }
        way
    }

    /// Counts a hit of a projectile. Whether it was the last.
    fn use_up(&mut self, projectile: Entity) -> bool {
        self.projectiles
            .get_mut(projectile)
            .is_ok_and(|mut flight| {
                flight.pierce = flight.pierce.saturating_sub(1);
                flight.pierce == 0
            })
    }

    /// Counts a step of a projectile. Whether it was the last.
    fn tire(&mut self, projectile: Entity, length: f32, seconds: f64) -> bool {
        self.projectiles
            .get_mut(projectile)
            .is_ok_and(|mut flight| {
                // Counting down is no change, or `Changed<Projectile>` would be true all the time.
                let flight = flight.bypass_change_detection();
                flight.range -= length;
                let arrived = flight.range <= 0.0 || flight.range.is_nan();
                runs_out(&mut flight.lifetime, seconds) || arrived
            })
    }

    fn end(&mut self, projectile: Entity, message: impl FnOnce(P) -> CombatMessage<P>) {
        if let Ok(hitbox) = self.hitboxes.get(projectile) {
            self.messages.write(message(hitbox.payload.clone()));
        }
        self.commands.entity(projectile).try_despawn();
    }

    /// Lets time pass for every hitbox and hurtbox.
    pub(crate) fn advance(&mut self, dt: f64) {
        for mut hitbox in &mut self.hitboxes {
            if hitbox.bypass_change_detection().advance(dt) {
                hitbox.set_changed();
            }
        }
        for (hurtbox, mut state) in self.hurtboxes.iter_mut().sort::<Entity>() {
            if state.bypass_change_detection().advance(dt) {
                state.set_changed();
                self.messages
                    .write(CombatMessage::InvulnerabilityEnded { hurtbox });
            }
        }
    }

    fn whose(&self, entity: Entity) -> Entity {
        self.marked(entity)
            .unwrap_or_else(|| self.parents.root_ancestor(entity))
    }

    /// The nearest [`CombatRoot`], which may be the entity itself.
    fn marked(&self, entity: Entity) -> Option<Entity> {
        core::iter::once(entity)
            .chain(self.parents.iter_ancestors(entity))
            .find(|above| self.roots.contains(*above))
    }

    fn belongs_to(&self, entity: Entity, owner: Entity) -> bool {
        entity == owner
            || self
                .parents
                .iter_ancestors(entity)
                .any(|above| above == owner)
    }
}
