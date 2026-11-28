use rs7_domain::{
    DomainError, MacroBank, MacroDefinition, MacroEvent, MacroEventKind, MacroRepeatMode,
    MAX_MACROS,
};

fn sample_macro(id: &str) -> MacroDefinition {
    MacroDefinition {
        id: id.to_string(),
        name: format!("Macro {id}"),
        repeat_mode: MacroRepeatMode::Once,
        events: vec![
            MacroEvent {
                kind: MacroEventKind::KeyDown("KeyA".to_string()),
                delay_ms: 15,
            },
            MacroEvent {
                kind: MacroEventKind::KeyUp("KeyA".to_string()),
                delay_ms: 10,
            },
        ],
    }
}

#[test]
fn macro_bank_allows_up_to_32_macros_and_rejects_33rd() {
    let mut bank = MacroBank::new();
    for i in 1..=MAX_MACROS {
        bank.upsert(sample_macro(&format!("m{i}")))
            .expect("within 32 macro limit");
    }
    assert_eq!(bank.list().len(), 32);

    // Updating an existing macro ID remains valid at capacity.
    let mut updated = sample_macro("m1");
    updated.name = "Updated Macro 1".to_string();
    bank.upsert(updated).expect("update existing macro at cap");

    // Adding a 33rd unique macro must fail.
    let err = bank
        .upsert(sample_macro("m33"))
        .expect_err("33rd macro must be rejected");
    assert_eq!(err, DomainError::MacroLimitExceeded { max: 32 });
}

#[test]
fn macro_bank_rejects_empty_name_empty_events_and_missing_delete() {
    let mut bank = MacroBank::new();

    let mut bad = sample_macro("bad");
    bad.name = "   ".to_string();
    assert!(bank.upsert(bad).is_err());

    let mut no_events = sample_macro("empty");
    no_events.events.clear();
    assert!(bank.upsert(no_events).is_err());

    assert_eq!(
        bank.delete("missing"),
        Err(DomainError::MacroNotFound {
            macro_id: "missing".to_string()
        })
    );
}
