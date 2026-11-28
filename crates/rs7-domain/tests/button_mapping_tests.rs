use rs7_domain::{ButtonAction, ButtonMapping, ButtonSlot, DomainError};

fn baseline_eight_buttons() -> [ButtonSlot; 8] {
    [
        ButtonSlot {
            physical_id: 1,
            action: ButtonAction::PrimaryClick,
        },
        ButtonSlot {
            physical_id: 2,
            action: ButtonAction::SecondaryClick,
        },
        ButtonSlot {
            physical_id: 3,
            action: ButtonAction::MiddleClick,
        },
        ButtonSlot {
            physical_id: 4,
            action: ButtonAction::Forward,
        },
        ButtonSlot {
            physical_id: 5,
            action: ButtonAction::Back,
        },
        ButtonSlot {
            physical_id: 6,
            action: ButtonAction::DpiCycle,
        },
        ButtonSlot {
            physical_id: 7,
            action: ButtonAction::Disabled,
        },
        ButtonSlot {
            physical_id: 8,
            action: ButtonAction::Disabled,
        },
    ]
}

#[test]
fn button_mapping_blocks_removing_last_primary_click() {
    let mut mapping = ButtonMapping::new(baseline_eight_buttons()).expect("valid 8 slots");

    let err = mapping
        .assign(1, ButtonAction::Disabled)
        .expect_err("cannot remove last PrimaryClick");
    assert_eq!(err, DomainError::PrimaryButtonProtected);
    assert_eq!(mapping.slots[0].action, ButtonAction::PrimaryClick);
}

#[test]
fn button_mapping_allows_remapping_primary_after_assigning_backup_primary() {
    let mut mapping = ButtonMapping::new(baseline_eight_buttons()).expect("valid 8 slots");

    mapping
        .assign(2, ButtonAction::PrimaryClick)
        .expect("second button can also hold PrimaryClick");
    mapping
        .assign(1, ButtonAction::SecondaryClick)
        .expect("slot 1 can be reassigned once slot 2 has PrimaryClick");
}
