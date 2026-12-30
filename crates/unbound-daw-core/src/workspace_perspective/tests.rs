use std::collections::BTreeSet;

use crate::NonEmptyString;
use crate::model::Project;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn test_project() -> Project {
    let bpm = BpmMilli::new(120_000).expect("bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("sig");
    Project::new(
        NonEmptyString::new("导航测试工程").expect("project name"),
        Timebase::new(bpm, sig),
    )
}

use super::{
    ActiveStudioSlotId, CommercialPerspectiveId, DefaultPerspectiveRegistry, DrawerDomainId,
    PerspectiveError, PerspectiveRegistryPort, WORKSPACE_PERSPECTIVE_EXTENSION_KEY,
    WORKSPACE_PERSPECTIVE_SCHEMA_VERSION, WorkspacePerspectiveState,
    compute_workspace_perspective_checksum_hex, decode_workspace_perspective_json,
    encode_workspace_perspective_json, load_workspace_perspective_from_project,
    load_workspace_perspective_or_default, save_workspace_perspective_to_project,
};

#[test]
fn all_five_perspectives_have_specs_and_shortcuts() {
    let reg = DefaultPerspectiveRegistry;
    let mut shortcuts = BTreeSet::new();
    for perspective in CommercialPerspectiveId::ALL {
        let spec = reg.perspective_spec(perspective);
        assert_eq!(spec.id, perspective);
        assert!(!spec.title_zh.is_empty());
        assert!(!spec.short_label_zh.is_empty());
        assert!(!spec.domains.is_empty());
        assert!(!spec.slots.is_empty());
        assert!(spec.slots.contains(&spec.default_slot));
        assert!(shortcuts.insert(spec.shortcut_hint));
    }
    assert_eq!(shortcuts.len(), 5);
}

#[test]
fn all_seven_domains_are_non_empty() {
    let reg = DefaultPerspectiveRegistry;
    for domain in DrawerDomainId::ALL {
        let studios = reg.domain_studios(domain);
        assert!(!studios.is_empty());
        assert!(!domain.display_name_zh().is_empty());
        assert!(!domain.short_label_zh().is_empty());
    }
}

#[test]
fn zero_orphan_studio_slots_across_domains_and_perspectives() {
    let reg = DefaultPerspectiveRegistry;
    let mut domain_covered = BTreeSet::new();
    for domain in DrawerDomainId::ALL {
        for &slot in reg.domain_studios(domain) {
            domain_covered.insert(slot);
        }
    }
    for slot in ActiveStudioSlotId::ALL {
        assert!(domain_covered.contains(&slot));
        let desc = reg.studio_descriptor(slot);
        assert_eq!(desc.slot, slot);
        assert!(reg.domain_studios(desc.primary_domain).contains(&slot));
        assert!(!desc.title_zh.is_empty());
        assert!(!desc.pinyin_initials.is_empty());
    }
}

#[test]
fn all_studio_slots_have_unique_codes_and_reasonable_budgets() {
    let reg = DefaultPerspectiveRegistry;
    let mut codes = BTreeSet::new();
    for slot in ActiveStudioSlotId::ALL {
        assert!(codes.insert(slot.code()));
        let desc = reg.studio_descriptor(slot);
        assert!(desc.suggested_budget_primitives >= 800);
        assert!(desc.suggested_budget_primitives <= 1600);
    }
    assert_eq!(codes.len(), ActiveStudioSlotId::ALL.len());
}

#[test]
fn default_state_starts_in_arrangement_piano_roll() {
    let state = WorkspacePerspectiveState::default();
    assert_eq!(
        state.active_perspective,
        CommercialPerspectiveId::Arrangement
    );
    assert_eq!(state.active_domain, DrawerDomainId::Arrangement);
    assert_eq!(state.active_slot, ActiveStudioSlotId::PianoRoll);
    assert!(state.left_sidebar_open);
    assert!(state.right_sidebar_open);
    assert!(state.bottom_drawer_expanded);
}

#[test]
fn switching_perspectives_updates_sidebar_policy_and_restores_memory() {
    let reg = DefaultPerspectiveRegistry;
    let mut state = WorkspacePerspectiveState::default();
    state.activate_slot(ActiveStudioSlotId::GuitarTab, &reg);
    assert_eq!(state.active_slot, ActiveStudioSlotId::GuitarTab);

    state.switch_perspective(CommercialPerspectiveId::Mixing, &reg);
    assert_eq!(state.active_perspective, CommercialPerspectiveId::Mixing);
    assert_eq!(state.active_slot, ActiveStudioSlotId::Mixer);
    assert!(!state.left_sidebar_open);
    assert!(state.right_sidebar_open);

    state.activate_slot(ActiveStudioSlotId::VocalPitchHarmony, &reg);
    state.switch_perspective(CommercialPerspectiveId::LivePerformance, &reg);
    assert!(!state.left_sidebar_open);
    assert!(!state.right_sidebar_open);
    assert_eq!(state.active_slot, ActiveStudioSlotId::SessionLauncher);

    state.switch_perspective(CommercialPerspectiveId::Arrangement, &reg);
    assert_eq!(state.active_slot, ActiveStudioSlotId::GuitarTab);

    state.switch_perspective(CommercialPerspectiveId::Mixing, &reg);
    assert_eq!(state.active_slot, ActiveStudioSlotId::VocalPitchHarmony);
}

#[test]
fn selecting_domain_remembers_last_slot_per_domain() {
    let reg = DefaultPerspectiveRegistry;
    let mut state = WorkspacePerspectiveState::default();

    state.select_domain(DrawerDomainId::SoundDesign, &reg);
    assert_eq!(state.active_domain, DrawerDomainId::SoundDesign);
    assert_eq!(state.active_slot, ActiveStudioSlotId::ElectricPiano);

    state.activate_slot(ActiveStudioSlotId::ModularRack, &reg);
    state.select_domain(DrawerDomainId::Mastering, &reg);
    assert_eq!(state.active_domain, DrawerDomainId::Mastering);
    assert_eq!(state.active_slot, ActiveStudioSlotId::MasteringSuite);

    state.select_domain(DrawerDomainId::SoundDesign, &reg);
    assert_eq!(state.active_slot, ActiveStudioSlotId::ModularRack);
}

#[test]
fn shared_control_room_is_accessible_across_multiple_perspectives() {
    let reg = DefaultPerspectiveRegistry;
    let desc = reg.studio_descriptor(ActiveStudioSlotId::ControlRoom);
    assert!(desc.shared_across_perspectives);
    assert!(
        reg.perspective_spec(CommercialPerspectiveId::Mixing)
            .slots
            .contains(&ActiveStudioSlotId::ControlRoom)
    );
    assert!(
        reg.perspective_spec(CommercialPerspectiveId::Mastering)
            .slots
            .contains(&ActiveStudioSlotId::ControlRoom)
    );
    assert!(
        reg.perspective_spec(CommercialPerspectiveId::Scoring)
            .slots
            .contains(&ActiveStudioSlotId::ControlRoom)
    );
}

#[test]
fn legacy_drawer_keys_map_all_historical_buttons() {
    let reg = DefaultPerspectiveRegistry;
    let keys = [
        0xD2A0_0009_u64,
        0xD2A0_000E,
        0xD2A0_000F,
        0xD2A0_0010,
        0xD2A0_0011,
        0xD2A0_0012,
        0xD2A0_0013,
        0xD2A0_0014,
        0xD2A0_0015,
        0xD2A0_0016,
        0xD2A0_0017,
        0xD2A0_0018,
        0xD2A0_0019,
        0xD2A0_001A,
        0xD2A0_001B,
        0xD2A0_001C,
        0xD2A0_001D,
        0xD2A0_001E,
        0xD2A0_001F,
        0xD2A0_0020,
        0xD2A0_0021,
        0xD2A0_0022,
        0xD2A0_0023,
        0xD2A0_0024,
        0xD2A0_0025,
        0xD2A0_0026,
        0xD2A0_0027,
        0xD2A0_0028,
        0xD2A0_0029,
        0xD2A0_002A,
        0xD2A0_002B,
        0xD2A0_002C,
        0xD2A0_002D,
        0xD2A0_002E,
        0xD2A0_002F,
        0xD2A0_0030,
        0xD2A0_0031,
    ];
    for key in keys {
        assert!(reg.resolve_legacy_drawer_key(key).is_some());
    }
    assert_eq!(
        reg.resolve_legacy_drawer_key(0xD2A0_002C),
        Some(ActiveStudioSlotId::ControlRoom)
    );
    assert_eq!(
        reg.resolve_legacy_drawer_key(0xD2A0_002F),
        Some(ActiveStudioSlotId::FilmScoring)
    );
    assert_eq!(reg.resolve_legacy_drawer_key(0xDEAD_BEEF), None);
}

#[test]
fn activate_legacy_key_updates_state_atomically() {
    let reg = DefaultPerspectiveRegistry;
    let mut state = WorkspacePerspectiveState::default();
    let slot = state.activate_legacy_key(0xD2A0_0029, &reg);
    assert_eq!(slot, Some(ActiveStudioSlotId::BroadcastLoudness));
    assert_eq!(state.active_slot, ActiveStudioSlotId::BroadcastLoudness);
    assert_eq!(state.active_domain, DrawerDomainId::Mastering);
    assert!(state.bottom_drawer_expanded);
}

#[test]
fn json_roundtrip_is_byte_deterministic() {
    let reg = DefaultPerspectiveRegistry;
    let mut state = WorkspacePerspectiveState::for_perspective(CommercialPerspectiveId::Scoring);
    state.activate_slot(ActiveStudioSlotId::ExpressionMap, &reg);

    let json_a = encode_workspace_perspective_json(&state).expect("encode a");
    let json_b = encode_workspace_perspective_json(&state).expect("encode b");
    assert_eq!(json_a, json_b);

    let decoded = decode_workspace_perspective_json(&json_a).expect("decode");
    assert_eq!(decoded, state.normalized());
}

#[test]
fn checksum_detects_tampering() {
    let state = WorkspacePerspectiveState::for_perspective(CommercialPerspectiveId::Mastering);
    let raw = encode_workspace_perspective_json(&state).expect("encode");
    let tampered = raw.replace("\"Mastering\"", "\"Mixing\"");
    let err = decode_workspace_perspective_json(&tampered).expect_err("checksum mismatch");
    assert!(matches!(err, PerspectiveError::ChecksumMismatch { .. }));
}

#[test]
fn unsupported_schema_version_is_rejected() {
    let state = WorkspacePerspectiveState::default();
    let raw = encode_workspace_perspective_json(&state).expect("encode");
    let future = raw.replace("\"schema_version\":1", "\"schema_version\":99");
    let err = decode_workspace_perspective_json(&future).expect_err("unsupported schema");
    assert!(matches!(
        err,
        PerspectiveError::UnsupportedSchemaVersion {
            found: 99,
            expected: WORKSPACE_PERSPECTIVE_SCHEMA_VERSION
        }
    ));
}

#[test]
fn project_extra_fields_roundtrip_uses_exact_extension_key() {
    let reg = DefaultPerspectiveRegistry;
    let mut project = test_project();
    let mut state = WorkspacePerspectiveState::for_perspective(CommercialPerspectiveId::Mixing);
    state.activate_slot(ActiveStudioSlotId::TapeConsole, &reg);

    let checksum = save_workspace_perspective_to_project(&mut project, &state).expect("save");
    assert_eq!(checksum.len(), 16);
    assert!(
        project
            .extra_fields
            .contains_key(WORKSPACE_PERSPECTIVE_EXTENSION_KEY)
    );

    let loaded = load_workspace_perspective_from_project(&project)
        .expect("load")
        .expect("present");
    assert_eq!(loaded, state.normalized());
}

#[test]
fn corrupted_project_extra_field_falls_back_to_default_without_panic() {
    let mut project = test_project();
    project.extra_fields.insert(
        WORKSPACE_PERSPECTIVE_EXTENSION_KEY.to_owned(),
        serde_json::json!({"schema_version": 1, "checksum_fnv1a_64": "0000000000000000", "state": "corrupt"}),
    );
    let recovered = load_workspace_perspective_or_default(&project);
    assert_eq!(recovered, WorkspacePerspectiveState::default());
}

#[test]
fn empty_project_returns_none_and_fallback_default() {
    let project = test_project();
    assert_eq!(
        load_workspace_perspective_from_project(&project).expect("empty"),
        None
    );
    assert_eq!(
        load_workspace_perspective_or_default(&project),
        WorkspacePerspectiveState::default()
    );
}

#[test]
fn fnv1a_checksum_is_stable_across_calls() {
    let state =
        WorkspacePerspectiveState::for_perspective(CommercialPerspectiveId::LivePerformance);
    let h1 =
        compute_workspace_perspective_checksum_hex(WORKSPACE_PERSPECTIVE_SCHEMA_VERSION, &state)
            .expect("h1");
    let h2 =
        compute_workspace_perspective_checksum_hex(WORKSPACE_PERSPECTIVE_SCHEMA_VERSION, &state)
            .expect("h2");
    assert_eq!(h1, h2);
    assert_eq!(h1.len(), 16);
}

#[test]
fn normalized_repairs_inconsistent_domain_for_active_slot() {
    let state = WorkspacePerspectiveState {
        active_slot: ActiveStudioSlotId::MasteringSuite,
        active_domain: DrawerDomainId::LivePerformance,
        ..WorkspacePerspectiveState::default()
    };
    let fixed = state.normalized();
    assert_eq!(fixed.active_domain, DrawerDomainId::Mastering);
}

#[test]
fn for_perspective_initializes_all_five_modes_consistently() {
    let reg = DefaultPerspectiveRegistry;
    for perspective in CommercialPerspectiveId::ALL {
        let state = WorkspacePerspectiveState::for_perspective(perspective);
        let spec = reg.perspective_spec(perspective);
        assert_eq!(state.active_perspective, perspective);
        assert_eq!(state.active_slot, spec.default_slot);
        assert_eq!(state.left_sidebar_open, spec.default_sidebar.left_open);
        assert_eq!(state.right_sidebar_open, spec.default_sidebar.right_open);
    }
}
