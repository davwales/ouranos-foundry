//! Saving effects, and reading their rules from a file.
#![cfg(feature = "serde")]

use ouranos_effects::{Apply, EffectDef, EffectDefs, EffectReportKind, Effects, Stacking};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Effect {
    Poison,
    Aura,
}

#[test]
fn loading_restores_stacks_time_source_and_the_next_tick() {
    let defs = EffectDefs::new([
        (Effect::Poison, EffectDef::timed(5.0).tick_every(1.0)),
        (Effect::Aura, EffectDef::lasting()),
    ])
    .unwrap();
    let mut effects = Effects::<Effect, u32>::default();
    let _ = effects.apply(&defs, Apply::new(Effect::Poison).by(3).stacks(2));
    let _ = effects.apply(&defs, Effect::Aura);
    let _ = effects.advance(&defs, 1.75);

    let saved = serde_json::to_string(&effects).unwrap();
    let mut loaded: Effects<Effect, u32> = serde_json::from_str(&saved).unwrap();

    assert_eq!(loaded, effects);
    let next = loaded.advance(&defs, 0.25);
    assert_eq!(next.len(), 1);
    assert_eq!(next[0].kind, EffectReportKind::Ticked);
    assert_eq!((next[0].stacks, next[0].source), (2, Some(3)));
}

#[test]
fn rules_can_be_read_from_a_file_and_are_checked() {
    let read = serde_json::from_str::<EffectDefs<Effect>>;

    let defs = read(
        r#"{
            "Poison": { "lasts": { "For": 8 }, "tick_every": 1, "stacking": "AddStack" },
            "Aura": {}
        }"#,
    )
    .unwrap();
    let poison = EffectDef::timed(8.0)
        .tick_every(1.0)
        .stacking(Stacking::AddStack);
    assert_eq!(defs.get(&Effect::Poison), Some(&poison));
    assert_eq!(defs.get(&Effect::Aura), Some(&EffectDef::lasting()));

    let error = read(r#"{ "Poison": { "lasts": { "For": -1 } } }"#).unwrap_err();
    assert!(error.to_string().contains("effect Poison can't last -1"));
    assert!(read(r#"{ "Poison": { "tick_evry": 1 } }"#).is_err());
}
