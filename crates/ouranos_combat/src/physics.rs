//! Finds what hitboxes overlap and what is in the way of projectiles. Compiled once for each
//! dimension; `super` says what differs.

use bevy_app::App;
use bevy_ecs::prelude::*;
use bevy_math::Vec3;
use bevy_time::Time;

use super::avian::collider_tree::ColliderTreeSystems;
use super::avian::physics_transform::ApplyPosToTransform;
use super::avian::prelude::*;
use super::{split, to_3d, to_avian};
use crate::plugin::advance;
use crate::{CombatMut, CombatSystems, Contact, Hitbox, Payload, Projectile, Team};

pub(crate) fn build<P: Payload, T: Team>(app: &mut App) {
    // Or a second projectile would be a wall to the first.
    let _ = app.try_register_required_components::<Projectile, Sensor>();
    // Avian does this for bodies only, and a projectile needs none.
    let _ = app.try_register_required_components::<Projectile, ApplyPosToTransform>();
    app.add_systems(
        PhysicsSchedule,
        (
            warn_of_what_has_no_shape,
            strike::<P, T>,
            fly::<P, T>.pipe(arrive),
            advance::<P, T>,
        )
            .chain()
            .in_set(CombatSystems),
    )
    // Every collider is where this step begins, a child as well as its body, and can be found
    // there. Later in the step, bodies have moved on and their children have not.
    .configure_sets(
        PhysicsSchedule,
        CombatSystems
            .in_set(PhysicsStepSystems::BroadPhase)
            .after(ColliderTreeSystems::UpdateAabbs)
            .before(BroadPhaseSystems::CollectCollisions),
    );
}

type Shape = (
    &'static Collider,
    &'static Position,
    &'static Rotation,
    &'static CollisionLayers,
);

fn warn_of_what_has_no_shape(projectiles: Query<Entity, (Added<Projectile>, Without<Collider>)>) {
    for projectile in projectiles {
        log::warn!("projectile {projectile} has no Collider, so it stays where it is");
    }
}

fn strike<P: Payload, T: Team>(
    hitboxes: Query<
        (Entity, Shape),
        (
            With<Hitbox<P, T>>,
            Without<Projectile>,
            Without<ColliderDisabled>,
        ),
    >,
    shapes: Query<Shape>,
    space: SpatialQuery,
    mut combat: CombatMut<P, T>,
) {
    for (hitbox, (shape, position, rotation, layers)) in hitboxes.iter().sort::<Entity>() {
        if !combat.hitbox_mut(hitbox).is_some_and(|it| it.is_active()) {
            continue;
        }
        let filter = SpatialQueryFilter::from_mask(layers.filters);
        let mut touched = space.shape_intersections(shape, position.0, *rotation, &filter);
        touched.sort();
        for hurtbox in touched {
            combat.touch(hitbox, hurtbox, nearest(&shapes, hurtbox, position));
        }
    }
}

fn fly<P: Payload, T: Team>(
    time: Res<Time>,
    projectiles: Query<(Entity, Shape), (With<Hitbox<P, T>>, With<Projectile>)>,
    shapes: Query<Shape>,
    sensors: Query<(), With<Sensor>>,
    space: SpatialQuery,
    mut combat: CombatMut<P, T>,
) -> Vec<(Entity, Vec3)> {
    let mut ways = Vec::new();
    for (projectile, (shape, position, rotation, layers)) in projectiles.iter().sort::<Entity>() {
        let filter =
            SpatialQueryFilter::from_mask(layers.filters).with_excluded_entities([projectile]);
        let sweep = |way| {
            // A cast can miss what it starts in the middle of, so that is looked up first.
            let mut contacts: Vec<_> = space
                .shape_intersections(shape, position.0, *rotation, &filter)
                .into_iter()
                .map(|entity| Contact {
                    entity,
                    distance: 0.0,
                    at: nearest(&shapes, entity, position),
                    solid: !sensors.contains(entity),
                })
                .collect();
            let (direction, length) = split(way);
            space.shape_hits_callback(
                shape,
                position.0,
                *rotation,
                direction,
                &ShapeCastConfig::from_max_distance(length),
                &filter,
                |hit| {
                    if contacts.iter().all(|contact| contact.entity != hit.entity) {
                        contacts.push(Contact {
                            entity: hit.entity,
                            distance: hit.distance,
                            at: to_3d(hit.point1),
                            solid: !sensors.contains(hit.entity),
                        });
                    }
                    true
                },
            );
            contacts
        };
        let from = to_3d(position.0);
        let way = combat.fly(projectile, from, time.delta_secs_f64(), sweep);
        ways.push((projectile, way));
    }
    ways
}

/// On its own, because every query of the physics reads `Position`.
fn arrive(In(ways): In<Vec<(Entity, Vec3)>>, mut positions: Query<&mut Position>) {
    for (projectile, way) in ways {
        if let Ok(mut position) = positions.get_mut(projectile) {
            position.0 += to_avian(way);
        }
    }
}

/// The point of a collider that is nearest to a place.
fn nearest(shapes: &Query<Shape>, entity: Entity, place: &Position) -> Vec3 {
    let point = shapes
        .get(entity)
        .map_or(place.0, |(shape, position, rotation, _)| {
            shape.project_point(position.0, *rotation, place.0, true).0
        });
    to_3d(point)
}
