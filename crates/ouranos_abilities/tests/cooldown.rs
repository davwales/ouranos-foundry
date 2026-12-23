//! A cooldown on its own: charges, carrying over, and time that makes no sense. The numbers with
//! many digits are recorded, so that a change in how time adds up is noticed.

use ouranos_abilities::Cooldown;

fn used(mut cooldown: Cooldown, times: u32) -> Cooldown {
    for _ in 0..times {
        assert!(cooldown.try_use());
    }
    cooldown
}

#[test]
fn it_starts_ready_and_waits_after_each_use() {
    let mut cooldown = Cooldown::new(4.0);
    assert_eq!((cooldown.remaining(), cooldown.fraction_left()), (0.0, 0.0));

    assert!(cooldown.try_use());
    assert!(!cooldown.is_ready());
    assert_eq!(cooldown.fraction_left(), 1.0);

    assert_eq!(cooldown.advance(1.0), 0);
    assert!(!cooldown.try_use());
    assert_eq!(cooldown.remaining(), 3.0);
    assert_eq!(cooldown.fraction_left(), 0.75);

    assert_eq!(cooldown.advance(3.0), 1);
    assert_eq!(cooldown, Cooldown::new(4.0));
}

#[test]
fn using_another_charge_does_not_restart_the_recharge() {
    let mut cooldown = used(Cooldown::with_charges(4.0, 2), 1);
    cooldown.advance(3.0);

    assert!(cooldown.try_use());

    assert_eq!((cooldown.charges(), cooldown.remaining()), (0, 1.0));
}

#[test]
fn charges_come_back_one_at_a_time_and_a_long_step_carries_over() {
    let mut cooldown = used(Cooldown::with_charges(4.0, 4), 3);
    assert_eq!(cooldown.advance(9.0), 2);
    assert_eq!((cooldown.charges(), cooldown.remaining()), (3, 3.0));

    let mut cooldown = used(Cooldown::with_charges(1.7, 3), 2);
    let mut step = |dt, uses| {
        let restored = cooldown.advance(dt);
        let state = (restored, cooldown.charges(), cooldown.remaining());
        cooldown = used(cooldown, uses);
        state
    };
    assert_eq!(step(0.3, 0), (0, 1, 1.4));
    assert_eq!(step(0.45, 0), (0, 1, 0.95));
    assert_eq!(step(1.1, 1), (1, 2, 1.549_999_999_999_999_8));
    assert_eq!(step(0.9, 0), (0, 1, 0.649_999_999_999_999_8));
    assert_eq!(step(2.05, 0), (1, 2, 0.300_000_000_000_000_04));
    assert_eq!(step(0.7, 0), (1, 3, 0.0));
    assert_eq!(step(5.0, 0), (0, 3, 0.0));
}

#[test]
fn a_gun_that_fires_whenever_it_can_fires_every_seventh_step() {
    let mut fire_rate = Cooldown::new(0.1);
    let mut shots = Vec::new();
    for step in 0..40 {
        if fire_rate.try_use() {
            shots.push(step);
        }
        fire_rate.advance(1.0 / 64.0);
    }
    assert_eq!(shots, [0, 7, 14, 21, 28, 35]);
}

#[test]
fn without_a_time_it_is_always_ready() {
    for nothing in [0.0, -1.0, f64::NAN] {
        let mut cooldown = used(Cooldown::with_charges(nothing, 2), 5);
        assert_eq!(cooldown.charges(), 2);
        assert_eq!(cooldown.advance(1.0), 0);
    }
    assert!(Cooldown::with_charges(1.0, 0).is_ready());
}

#[test]
fn time_that_makes_no_sense_changes_nothing() {
    let mut cooldown = used(Cooldown::new(4.0), 1);
    let before = cooldown;
    for dt in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(cooldown.advance(dt), 0);
    }
    assert_eq!(cooldown, before);
}
