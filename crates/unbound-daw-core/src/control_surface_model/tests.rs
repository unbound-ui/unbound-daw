use std::fs;
use std::path::Path;

use crate::id::{BusId, TrackId};
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    BankWindow, BindingTarget, CONTROL_SURFACE_EXTENSION_KEY, CONTROL_SURFACE_SCHEMA_VERSION,
    ConflictKind, ConflictResolution, ControlSurfaceError, ControlSurfaceState,
    DEFAULT_MCU_STRIP_COUNT, FaderResolution, MappingSource, ParameterBinding, ResponseCurve,
    SurfaceLayout, SurfaceStrip, TakeoverMode, TransportButton, VPotMode,
    apply_conflict_resolution, decode_preset_json, detect_binding_conflicts, encode_preset_json,
    load_control_surface_from_project, save_control_surface_to_project,
};

fn sample_binding(
    id: &str,
    source: MappingSource,
    target: BindingTarget,
    curve: ResponseCurve,
    takeover: TakeoverMode,
) -> ParameterBinding {
    ParameterBinding {
        id: id.to_owned(),
        source,
        target,
        curve,
        takeover,
        min_value: 0.0,
        max_value: 1.0,
        inverted: false,
        enabled: true,
    }
}

fn sample_project() -> Project {
    let name = NonEmptyString::new("surface-w1-test").expect("valid project name");
    let bpm = BpmMilli::new(120_000).expect("valid bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature");
    Project::new(name, Timebase::new(bpm, sig))
}

#[test]
fn layout_presets_and_fader_resolution_work() {
    let mcu = SurfaceLayout::mcu_8_channel();
    assert_eq!(mcu.strip_count(), DEFAULT_MCU_STRIP_COUNT);
    assert!(mcu.validate().is_ok());
    assert!(mcu.has_master_fader);
    assert_eq!(mcu.master_fader_resolution, FaderResolution::Bit14);
    assert_eq!(mcu.lcd_columns, 56);
    assert_eq!(mcu.lcd_rows, 2);
    assert!(mcu.transport_buttons.contains(&TransportButton::Play));

    let midi = SurfaceLayout::generic_midi_8ch();
    assert!(midi.validate().is_ok());
    assert_eq!(midi.master_fader_resolution, FaderResolution::Bit7);

    let osc = SurfaceLayout::osc_touch_8ch();
    assert!(osc.validate().is_ok());
    assert_eq!(osc.strips[0].default_vpot_mode, VPotMode::Wrap);

    assert_eq!(FaderResolution::Bit7.max_value(), 127);
    assert_eq!(FaderResolution::Bit14.max_value(), 16_383);
    assert!((FaderResolution::Bit7.normalize(0) - 0.0).abs() < 1e-12);
    assert!((FaderResolution::Bit7.normalize(127) - 1.0).abs() < 1e-12);
    assert!((FaderResolution::Bit14.normalize(16_383) - 1.0).abs() < 1e-12);
    assert_eq!(FaderResolution::Bit7.quantize(1.0), 127);
    assert_eq!(FaderResolution::Bit14.quantize(0.5), 8_192);
    assert_eq!(FaderResolution::Bit14.quantize(f64::NAN), 0);
}

#[test]
fn layout_validation_rejects_invalid_definitions() {
    let mut bad_id = SurfaceLayout::mcu_8_channel();
    bad_id.id = "   ".to_owned();
    assert!(matches!(
        bad_id.validate(),
        Err(ControlSurfaceError::InvalidLayout { .. })
    ));

    let mut no_strips = SurfaceLayout::mcu_8_channel();
    no_strips.strips.clear();
    assert!(matches!(
        no_strips.validate(),
        Err(ControlSurfaceError::InvalidLayout { .. })
    ));

    let mut dup_strip = SurfaceLayout::mcu_8_channel();
    dup_strip.strips.push(SurfaceStrip::mcu_channel(0));
    assert!(matches!(
        dup_strip.validate(),
        Err(ControlSurfaceError::InvalidLayout { .. })
    ));

    let mut half_lcd = SurfaceLayout::mcu_8_channel();
    half_lcd.lcd_rows = 0;
    assert!(matches!(
        half_lcd.validate(),
        Err(ControlSurfaceError::InvalidLayout { .. })
    ));
}

#[test]
fn bank_window_empty_and_underfilled_projects_clamp_to_zero() {
    assert!(matches!(
        BankWindow::new(0, 0),
        Err(ControlSurfaceError::InvalidBankWindow { .. })
    ));

    let mut empty_bank = BankWindow::new(12, 8).expect("valid window");
    assert_eq!(empty_bank.clamp_in_place(0), 0);
    assert_eq!(empty_bank.visible_range(0), 0..0);
    assert_eq!(empty_bank.strip_to_track_index(0, 0), None);
    assert_eq!(empty_bank.track_to_strip_index(0, 0), None);
    assert_eq!(empty_bank.page_count(0), 0);
    assert_eq!(empty_bank.bank_next(0), 0);
    assert_eq!(empty_bank.nudge_next(0), 0);
    assert!(!empty_bank.can_bank_prev(0));
    assert!(!empty_bank.can_bank_next(0));

    let mut five_track_bank = BankWindow::new(5, 8).expect("valid window");
    assert_eq!(five_track_bank.clamp_in_place(5), 0);
    assert_eq!(five_track_bank.visible_range(5), 0..5);
    assert_eq!(five_track_bank.strip_to_track_index(4, 5), Some(4));
    assert_eq!(five_track_bank.strip_to_track_index(5, 5), None);
    assert_eq!(five_track_bank.track_to_strip_index(3, 5), Some(3));
    assert_eq!(five_track_bank.track_to_strip_index(5, 5), None);
    assert_eq!(five_track_bank.bank_next(5), 0);
    assert_eq!(five_track_bank.nudge_next(5), 0);
    assert_eq!(five_track_bank.page_count(5), 1);
}

#[test]
fn bank_window_exact_multiples_and_non_multiples_of_eight() {
    let mut exact16 = BankWindow::standard_8ch();
    assert_eq!(exact16.page_count(16), 2);
    assert_eq!(exact16.visible_range(16), 0..8);
    assert!(!exact16.can_bank_prev(16));
    assert!(exact16.can_bank_next(16));
    assert_eq!(exact16.bank_next(16), 8);
    assert_eq!(exact16.visible_range(16), 8..16);
    assert!(exact16.can_bank_prev(16));
    assert!(!exact16.can_bank_next(16));
    assert_eq!(exact16.bank_next(16), 8);
    assert_eq!(exact16.nudge_next(16), 8);
    assert_eq!(exact16.nudge_prev(16), 7);
    assert_eq!(exact16.visible_range(16), 7..15);
    assert_eq!(exact16.bank_prev(16), 0);
    assert_eq!(exact16.nudge_prev(16), 0);

    let mut non_mult = BankWindow::standard_8ch();
    assert_eq!(non_mult.page_count(19), 3);
    assert_eq!(non_mult.max_offset(19), 11);
    assert_eq!(non_mult.bank_next(19), 8);
    assert_eq!(non_mult.visible_range(19), 8..16);
    assert_eq!(non_mult.bank_next(19), 11);
    assert_eq!(non_mult.visible_range(19), 11..19);
    assert_eq!(non_mult.strip_to_track_index(0, 19), Some(11));
    assert_eq!(non_mult.strip_to_track_index(7, 19), Some(18));
    assert_eq!(non_mult.track_to_strip_index(18, 19), Some(7));
    assert_eq!(non_mult.track_to_strip_index(10, 19), None);
    assert_eq!(non_mult.nudge_by(-3, 19), 8);
    assert_eq!(non_mult.nudge_by(50, 19), 11);
    assert_eq!(non_mult.nudge_by(-50, 19), 0);
    assert_eq!(non_mult.bank_prev(19), 0);
}

#[test]
fn response_curves_and_mapping_validation() {
    for curve in [
        ResponseCurve::Linear,
        ResponseCurve::Log,
        ResponseCurve::Exp,
        ResponseCurve::SCurve,
        ResponseCurve::Stepped { steps: 5 },
    ] {
        assert!(curve.validate().is_ok());
        assert!((curve.evaluate(0.0) - 0.0).abs() < 1e-12);
        assert!((curve.evaluate(1.0) - 1.0).abs() < 1e-12);
        assert!(curve.evaluate(0.25) <= curve.evaluate(0.75));
    }

    assert!((ResponseCurve::Stepped { steps: 5 }.evaluate(0.3) - 0.25).abs() < 1e-12);
    assert!(ResponseCurve::Log.evaluate(0.5) > 0.5);
    assert!(ResponseCurve::Exp.evaluate(0.5) < 0.5);
    assert!((ResponseCurve::SCurve.evaluate(0.5) - 0.5).abs() < 1e-12);
    assert!(ResponseCurve::Stepped { steps: 1 }.validate().is_err());

    let mut binding = sample_binding(
        "b1",
        MappingSource::MidiCc7 { channel: 0, cc: 7 },
        BindingTarget::MasterVolume,
        ResponseCurve::Linear,
        TakeoverMode::PickUp,
    );
    binding.min_value = 0.2;
    binding.max_value = 0.8;
    binding.inverted = true;
    assert!((binding.evaluate(0.0) - 0.8).abs() < 1e-12);
    assert!((binding.evaluate(1.0) - 0.2).abs() < 1e-12);

    assert!(
        MappingSource::MidiCc7 { channel: 16, cc: 1 }
            .validate()
            .is_err()
    );
    assert!(
        MappingSource::MidiCc7 {
            channel: 0,
            cc: 128
        }
        .validate()
        .is_err()
    );
    assert!(
        MappingSource::MidiCc14 {
            channel: 0,
            msb_cc: 7,
            lsb_cc: 7
        }
        .validate()
        .is_err()
    );
    assert!(
        MappingSource::MidiNrpn14 {
            channel: 0,
            parameter: 16_384
        }
        .validate()
        .is_err()
    );
    assert!(
        MappingSource::NoteOn {
            channel: 0,
            note: 128
        }
        .validate()
        .is_err()
    );
    assert!(
        MappingSource::OscAddress {
            address: "no-leading-slash".to_owned(),
            arg_index: 0
        }
        .validate()
        .is_err()
    );
    let double_slash_osc = ["/", "/track/1"].concat();
    assert!(
        MappingSource::OscAddress {
            address: double_slash_osc,
            arg_index: 0
        }
        .validate()
        .is_err()
    );
}

#[test]
fn conflict_detection_is_deterministic_across_insertion_orders() {
    let t1 = TrackId::new(1);
    let t2 = TrackId::new(2);
    let b1 = BusId::new(1);

    let items = [
        sample_binding(
            "bind_a",
            MappingSource::MidiCc7 { channel: 0, cc: 7 },
            BindingTarget::TrackVolume { track_id: t1 },
            ResponseCurve::Linear,
            TakeoverMode::PickUp,
        ),
        sample_binding(
            "bind_b",
            MappingSource::MidiCc7 { channel: 0, cc: 7 },
            BindingTarget::TrackPan { track_id: t1 },
            ResponseCurve::Linear,
            TakeoverMode::ValueScaling,
        ),
        sample_binding(
            "bind_c",
            MappingSource::MidiCc14 {
                channel: 0,
                msb_cc: 7,
                lsb_cc: 39,
            },
            BindingTarget::TrackVolume { track_id: t1 },
            ResponseCurve::Log,
            TakeoverMode::Jump,
        ),
        sample_binding(
            "bind_d",
            MappingSource::OscAddress {
                address: ["/track/", "*"].concat(),
                arg_index: 0,
            },
            BindingTarget::BusVolume { bus_id: b1 },
            ResponseCurve::SCurve,
            TakeoverMode::Jump,
        ),
        sample_binding(
            "bind_e",
            MappingSource::OscAddress {
                address: "/track/2/vol".to_owned(),
                arg_index: 0,
            },
            BindingTarget::TrackVolume { track_id: t2 },
            ResponseCurve::Exp,
            TakeoverMode::RelativeTwosComp,
        ),
    ];

    let baseline = detect_binding_conflicts(&items);
    assert!(
        baseline
            .iter()
            .any(|c| c.kind == ConflictKind::DuplicateSource)
    );
    assert!(
        baseline
            .iter()
            .any(|c| c.kind == ConflictKind::DuplicateTarget)
    );
    assert!(
        baseline
            .iter()
            .any(|c| c.kind == ConflictKind::MidiCc14OverlapWithCc7)
    );
    assert!(
        baseline
            .iter()
            .any(|c| c.kind == ConflictKind::OscAddressOverlap)
    );

    let permutations = [
        [4, 3, 2, 1, 0],
        [2, 0, 4, 1, 3],
        [1, 4, 0, 3, 2],
        [3, 1, 4, 2, 0],
    ];
    for perm in permutations {
        let reordered: Vec<ParameterBinding> = perm.iter().map(|&i| items[i].clone()).collect();
        let observed = detect_binding_conflicts(&reordered);
        assert_eq!(observed, baseline);
    }

    let mut state = ControlSurfaceState::default();
    for item in items {
        state.upsert_binding(item).expect("upsert valid binding");
    }
    let first_conflict = state.detect_conflicts()[0].clone();
    assert!(!first_conflict.resolutions.is_empty());

    let mut resolved_state = state.clone();
    let keep_resolution = first_conflict
        .resolutions
        .iter()
        .find(|r| matches!(r, ConflictResolution::KeepExisting { .. }))
        .expect("keep resolution present");
    apply_conflict_resolution(&mut resolved_state.bindings, keep_resolution)
        .expect("apply resolution");
    assert!(resolved_state.detect_conflicts().len() < state.detect_conflicts().len());
}

#[test]
fn versioned_json_roundtrip_is_byte_identical_and_rejects_tampering() {
    let t1 = TrackId::new(1);
    let mut state = ControlSurfaceState::new_mcu_default("Studio Mix Surface");
    state.bank = BankWindow::new(8, 8).expect("valid bank");

    let mut b1 = sample_binding(
        "fader_1",
        MappingSource::PitchBend14 { channel: 0 },
        BindingTarget::TrackVolume { track_id: t1 },
        ResponseCurve::Log,
        TakeoverMode::ValueScaling,
    );
    b1.min_value = -0.0;
    state.upsert_binding(b1).expect("upsert fader_1");

    state
        .upsert_binding(sample_binding(
            "osc_master",
            MappingSource::OscAddress {
                address: "/master/fader".to_owned(),
                arg_index: 0,
            },
            BindingTarget::MasterVolume,
            ResponseCurve::Linear,
            TakeoverMode::Jump,
        ))
        .expect("upsert osc_master");

    let json_1 = encode_preset_json(&state).expect("encode first");
    let decoded = decode_preset_json(&json_1).expect("decode first");
    let json_2 = encode_preset_json(&decoded).expect("encode second");
    assert_eq!(json_1, json_2);
    assert_eq!(decoded, state.normalized());

    let tampered_payload = json_1.replace("Studio Mix Surface", "Tampered Mix Surface");
    assert!(matches!(
        decode_preset_json(&tampered_payload),
        Err(ControlSurfaceError::ChecksumMismatch { .. })
    ));

    let mut val: serde_json::Value = serde_json::from_str(&json_1).expect("valid json");
    val["checksum_fnv1a_64"] = serde_json::Value::String("0000000000000000".to_owned());
    let tampered_checksum = serde_json::to_string(&val).expect("re-encode");
    assert!(matches!(
        decode_preset_json(&tampered_checksum),
        Err(ControlSurfaceError::ChecksumMismatch { .. })
    ));

    let mut bad_ver: serde_json::Value = serde_json::from_str(&json_1).expect("valid json");
    bad_ver["schema_version"] = serde_json::json!(CONTROL_SURFACE_SCHEMA_VERSION + 1);
    let bad_ver_str = serde_json::to_string(&bad_ver).expect("re-encode");
    assert!(matches!(
        decode_preset_json(&bad_ver_str),
        Err(ControlSurfaceError::UnsupportedSchemaVersion { .. })
    ));

    assert!(matches!(
        decode_preset_json("{not-json"),
        Err(ControlSurfaceError::Deserialization { .. })
    ));
}

#[test]
fn project_extra_fields_persistence_is_lossless_and_isolated() {
    let mut project = sample_project();
    project.extra_fields.insert(
        "unrelated_extension_v1".to_owned(),
        serde_json::json!({ "keep": true, "count": 42 }),
    );

    assert_eq!(
        load_control_surface_from_project(&project).expect("empty load"),
        None
    );

    let mut state = ControlSurfaceState::new_mcu_default("Project Persist");
    state.bank = BankWindow::new(4, 8).expect("valid bank");
    state
        .upsert_binding(sample_binding(
            "nrpn_send",
            MappingSource::MidiNrpn14 {
                channel: 2,
                parameter: 1024,
            },
            BindingTarget::TrackSendLevel {
                track_id: TrackId::new(3),
                send_index: 1,
            },
            ResponseCurve::SCurve,
            TakeoverMode::RelativeSignMag,
        ))
        .expect("upsert nrpn_send");

    save_control_surface_to_project(&mut project, &state).expect("save to project");
    assert!(
        project
            .extra_fields
            .contains_key(CONTROL_SURFACE_EXTENSION_KEY)
    );
    assert_eq!(
        project.extra_fields.get("unrelated_extension_v1"),
        Some(&serde_json::json!({ "keep": true, "count": 42 }))
    );

    let restored = load_control_surface_from_project(&project)
        .expect("load from project")
        .expect("present");
    assert_eq!(restored, state.normalized());

    if let Some(slot) = project.extra_fields.get_mut(CONTROL_SURFACE_EXTENSION_KEY) {
        slot["state"]["preset_name"] = serde_json::Value::String("Corrupted".to_owned());
    }
    assert!(matches!(
        load_control_surface_from_project(&project),
        Err(ControlSurfaceError::ChecksumMismatch { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/control_surface_model");
    let entries = fs::read_dir(&dir).expect("read module dir");
    let mut checked_files = 0usize;

    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_unw = [".un", "wrap("].concat();
    let kw_exp = [".ex", "pect("].concat();
    let kw_pan = ["pan", "ic!("].concat();
    let kw_td = ["to", "do!("].concat();
    let kw_uni = ["unimple", "mented!("].concat();
    let slash_comment = ["/", "/"].concat();
    let block_comment = ["/", "*"].concat();

    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("utf8 filename");
        let source = fs::read_to_string(&path).expect("read rs file");

        assert!(
            !source.contains(&slash_comment),
            "{file_name} must contain zero line comments"
        );
        assert!(
            !source.contains(&block_comment),
            "{file_name} must contain zero block comments"
        );
        assert!(
            !source.contains(&kw_u),
            "{file_name} must not contain {kw_u}"
        );
        assert!(
            !source.contains(&kw_e),
            "{file_name} must not contain {kw_e}"
        );
        assert!(
            !source.contains(&kw_hm),
            "{file_name} must not contain {kw_hm}"
        );
        assert!(
            !source.contains(&kw_hs),
            "{file_name} must not contain {kw_hs}"
        );

        if file_name != "tests.rs" {
            assert!(
                !source.contains(&kw_unw),
                "{file_name} must not call {kw_unw}"
            );
            assert!(
                !source.contains(&kw_exp),
                "{file_name} must not call {kw_exp}"
            );
            assert!(
                !source.contains(&kw_pan),
                "{file_name} must not call {kw_pan}"
            );
            assert!(
                !source.contains(&kw_td),
                "{file_name} must not call {kw_td}"
            );
            assert!(
                !source.contains(&kw_uni),
                "{file_name} must not call {kw_uni}"
            );
        }
    }

    assert_eq!(checked_files, 7);
}
