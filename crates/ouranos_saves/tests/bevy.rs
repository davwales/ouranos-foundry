//! The types as resources, in an app that quits.
#![cfg(feature = "bevy")]
#![allow(clippy::unwrap_used)]

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use ouranos_saves::SaveData;

mod common;
use common::{Folder, SaveSlots, at, coins, coins_in};

#[test]
fn an_app_that_quits_right_after_saving_has_saved() {
    let folder = Folder::new("an_app_that_quits");
    App::new()
        .insert_resource(folder.slots())
        .init_resource::<SaveData>()
        .add_systems(
            Update,
            |mut data: ResMut<SaveData>, mut slots: ResMut<SaveSlots>| {
                for count in 0..20 {
                    *data = coins(count);
                    slots.save_in_background("autosave", &data, &at("cave"));
                }
            },
        )
        .run();

    assert_eq!(coins_in(&folder.slots(), "autosave"), 19);
}
