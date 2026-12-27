//! Saving walkers, also in the middle of a step.
#![cfg(feature = "serde")]
#![allow(clippy::unwrap_used)]

use glam::{ivec2, vec2};
use ouranos_grid::{Walker, advance};

#[test]
fn a_loaded_walker_goes_on_where_it_was() {
    let mut walker = Walker::new(ivec2(0, 0), 2.0);
    walker.walk([ivec2(1, 0), ivec2(1, 1)]);
    let _ = advance([&mut walker], 0.25, |_| true);

    let saved = serde_json::to_string(&walker).unwrap();
    let mut loaded: Walker = serde_json::from_str(&saved).unwrap();

    assert_eq!(loaded.cell(), ivec2(1, 0));
    assert_eq!(loaded.position(), vec2(0.5, 0.0));
    assert_eq!(loaded.position_between(0.0), vec2(0.5, 0.0));
    let (then, now) = (
        advance([&mut walker], 0.5, |_| true),
        advance([&mut loaded], 0.5, |_| true),
    );
    assert_eq!(then.len(), 2);
    assert_eq!((now, loaded), (then, walker));
}

#[test]
fn an_edited_save_does_no_harm() {
    let mut walker: Walker = serde_json::from_str(
        r#"{
            "cell": [1, 0],
            "step": { "from": [0, 0], "progress": 7.5 },
            "path": [[1, 0], [2, 0]],
            "speed": -3
        }"#,
    )
    .unwrap();
    assert_eq!((walker.position(), walker.speed()), (vec2(1.0, 0.0), 0.0));
    assert_eq!(walker.path().collect::<Vec<_>>(), [ivec2(2, 0)]);
    walker.set_speed(1.0);
    let _ = advance([&mut walker], 1.0, |_| true);
    assert_eq!(walker.position(), vec2(2.0, 0.0));
}
