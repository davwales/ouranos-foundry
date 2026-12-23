//! The rules of health: damage, healing, death, revival, the maximum, and what is reported.

use ouranos_health::Health;
use ouranos_health::HealthReport::{self, Damaged, Died, Healed, MaxChanged, Revived};

fn at(current: f32) -> Health {
    let mut health = Health::new(100.0);
    health.set(current);
    health
}

fn dead() -> Health {
    at(0.0)
}

fn reports(health: &mut Health, change: impl FnOnce(&mut Health)) -> Vec<HealthReport> {
    let before = health.clone();
    change(health);
    health.reports_since(&before).collect()
}

#[test]
fn new_health_is_full() {
    let health = Health::new(80.0);
    assert_eq!((health.current(), health.max()), (80.0, 80.0));
    assert_eq!(health.fraction(), 1.0);
    assert!(!health.is_dead());
    assert!(!health.is_invulnerable());
}

#[test]
fn the_fraction_is_what_is_left_of_the_maximum() {
    assert_eq!(at(30.0).fraction(), 0.3);
    assert_eq!(dead().fraction(), 0.0);
}

#[test]
fn damage_returns_what_really_came_off() {
    let mut health = at(40.0);
    assert_eq!(health.damage(30.0), 30.0);
    assert_eq!(health.current(), 10.0);
    assert_eq!(health.damage(30.0), 10.0);
    assert_eq!(health.current(), 0.0);
    assert!(health.is_dead());
}

#[test]
fn damage_does_nothing_to_the_dead_or_the_invulnerable() {
    assert_eq!(dead().damage(10.0), 0.0);

    let mut health = at(40.0);
    assert!(health.set_invulnerable(true));
    assert!(!health.set_invulnerable(true));
    assert_eq!(health.damage(10.0), 0.0);
    assert_eq!(health.current(), 40.0);

    assert!(health.set_invulnerable(false));
    assert_eq!(health.damage(10.0), 10.0);
}

#[test]
fn healing_stops_at_the_maximum_and_returns_what_was_gained() {
    let mut health = at(70.0);
    assert_eq!(health.heal(20.0), 20.0);
    assert_eq!(health.heal(20.0), 10.0);
    assert_eq!(health.heal(20.0), 0.0);
    assert_eq!(health.current(), 100.0);
}

#[test]
fn healing_does_nothing_to_the_dead() {
    let mut health = dead();
    assert_eq!(health.heal(50.0), 0.0);
    assert!(health.is_dead());
}

#[test]
fn killing_ignores_invulnerability_and_works_once() {
    let mut health = at(60.0);
    health.set_invulnerable(true);
    assert!(health.kill());
    assert!(health.is_dead());
    assert!(!health.kill());
}

#[test]
fn only_the_dead_are_revived_and_not_above_the_maximum() {
    let mut health = at(40.0);
    assert!(!health.revive(90.0));
    assert_eq!(health.current(), 40.0);

    health.kill();
    assert!(!health.revive(0.0));
    assert!(health.is_dead());
    assert!(health.revive(30.0));
    assert_eq!(health.current(), 30.0);

    health.kill();
    assert!(health.revive(500.0));
    assert_eq!(health.current(), 100.0);
}

#[test]
fn setting_works_on_anyone_and_stays_within_the_maximum() {
    let mut health = at(40.0);
    health.set_invulnerable(true);
    assert!(health.set(25.0));
    assert!(!health.set(25.0));
    assert_eq!(health.current(), 25.0);
    assert!(health.set(500.0));
    assert_eq!(health.current(), 100.0);
    assert!(health.set(-5.0));
    assert!(health.is_dead());
    assert!(health.set(10.0));
    assert_eq!(health.current(), 10.0);
}

#[test]
fn resetting_to_full_brings_back_the_dead() {
    let mut health = dead();
    assert!(health.reset_to_full());
    assert_eq!(health.current(), 100.0);
    assert!(!health.reset_to_full());
}

#[test]
fn a_higher_maximum_doesnt_heal_and_a_lower_one_takes_only_what_is_above_it() {
    let mut health = at(80.0);
    assert!(health.set_max(150.0));
    assert_eq!((health.current(), health.max()), (80.0, 150.0));
    assert!(health.set_max(90.0));
    assert_eq!((health.current(), health.max()), (80.0, 90.0));
    assert!(health.set_max(50.0));
    assert_eq!((health.current(), health.max()), (50.0, 50.0));
    assert!(!health.set_max(50.0));
}

#[test]
fn a_maximum_is_at_least_1_so_changing_it_never_kills_or_revives() {
    for max in [0.0, -10.0, f32::NEG_INFINITY] {
        assert_eq!(Health::new(max), Health::new(1.0));

        let mut health = at(40.0);
        health.set_max(max);
        assert_eq!((health.current(), health.max()), (1.0, 1.0));
    }

    let mut health = dead();
    health.set_max(200.0);
    assert!(health.is_dead());
}

#[test]
fn a_number_that_makes_no_sense_breaks_nothing() {
    let untouched = at(40.0);
    let mut health = untouched.clone();

    for amount in [f32::NAN, 0.0, -5.0, f32::NEG_INFINITY] {
        assert_eq!(health.damage(amount), 0.0);
        assert_eq!(health.heal(amount), 0.0);
    }
    assert!(!health.set(f32::NAN));
    assert!(!health.set_max(f32::NAN));
    assert_eq!(health, untouched);
    assert!(!dead().revive(f32::NAN));
    assert_eq!(Health::new(f32::NAN), Health::new(1.0));

    assert_eq!(health.heal(f32::INFINITY), 60.0);
    assert_eq!(health.damage(f32::INFINITY), 100.0);
    assert!(health.revive(f32::INFINITY));
    assert_eq!(health.current(), 100.0);

    health.set_max(f32::INFINITY);
    assert!(health.max().is_finite());
    assert!(Health::new(f32::INFINITY).fraction() == 1.0);
}

#[test]
fn a_change_reports_what_it_did_and_then_death_or_revival() {
    let mut health = at(50.0);
    assert_eq!(
        reports(&mut health, |h| _ = h.damage(20.0)),
        [Damaged(20.0)]
    );
    assert_eq!(reports(&mut health, |h| _ = h.heal(10.0)), [Healed(10.0)]);
    assert_eq!(
        reports(&mut health, |h| _ = h.damage(99.0)),
        [Damaged(40.0), Died]
    );
    assert_eq!(
        reports(&mut health, |h| _ = h.revive(30.0)),
        [Healed(30.0), Revived]
    );
    assert_eq!(
        reports(&mut health, |h| _ = h.kill()),
        [Damaged(30.0), Died]
    );
    assert_eq!(
        reports(&mut health, |h| _ = h.reset_to_full()),
        [Healed(100.0), Revived]
    );
}

#[test]
fn a_change_that_does_nothing_reports_nothing() {
    let mut health = dead();
    let none = reports(&mut health, |health| {
        health.damage(10.0);
        health.heal(10.0);
        health.kill();
        health.set(0.0);
        health.set_max(100.0);
        health.set_invulnerable(true);
    });
    assert_eq!(none, []);
}

#[test]
fn what_a_new_maximum_does_to_the_health_is_not_damage_or_healing() {
    let mut health = at(100.0);
    assert_eq!(reports(&mut health, |h| _ = h.set_max(60.0)), [MaxChanged]);

    let level_up = reports(&mut health, |health| {
        health.set_max(120.0);
        health.reset_to_full();
    });
    assert_eq!(level_up, [MaxChanged]);
    assert_eq!(health.current(), 120.0);

    health.kill();
    let respawn = reports(&mut health, |health| {
        health.set_max(100.0);
        health.reset_to_full();
    });
    assert_eq!(respawn, [MaxChanged, Revived]);
}

#[test]
fn several_steps_in_one_change_report_what_they_come_to() {
    let mut health = at(50.0);
    let reported = reports(&mut health, |health| {
        health.damage(30.0);
        health.heal(10.0);
    });
    assert_eq!(reported, [Damaged(20.0)]);

    let back_from_the_dead = reports(&mut health, |health| {
        health.kill();
        health.revive(30.0);
    });
    assert_eq!(back_from_the_dead, []);
}

#[test]
fn a_loss_too_small_to_change_the_health_is_none() {
    let mut health = Health::new(1e8);
    assert_eq!(health.damage(1.0), 0.0);
    assert_eq!(health.current(), 1e8);
}
