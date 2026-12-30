use std::fs;
use std::path::Path;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    BiasCalibration, ConsoleTopology, DEFAULT_BIAS_TRIM_DB, DEFAULT_CROSSTALK_AMOUNT,
    DEFAULT_HEAD_GAP_UM, DEFAULT_STUDIO_DRIVE_DB, DEFAULT_STUDIO_OUTPUT_TRIM_DB,
    DEFAULT_WOW_FLUTTER_AMOUNT, GROUP_LINK_SLOT_COUNT, GroupLinkDelta, GroupLinkSlot,
    MAX_BIAS_TRIM_DB, MAX_GROUP_DRIVE_TRIM_DB, MAX_HEAD_GAP_UM, MAX_STUDIO_DRIVE_DB,
    MAX_STUDIO_OUTPUT_TRIM_DB, MIN_BIAS_TRIM_DB, MIN_GROUP_DRIVE_TRIM_DB, MIN_HEAD_GAP_UM,
    MIN_STUDIO_DRIVE_DB, MIN_STUDIO_OUTPUT_TRIM_DB, TAPE_CONSOLE_STUDIO_EXTENSION_KEY,
    TAPE_CONSOLE_STUDIO_SCHEMA_VERSION, TapeConsoleModelError, TapeConsoleStudioState,
    TapeEqStandard, TapeFormula, TapeSpeedIps, assign_track_to_group,
    load_tape_console_from_project, propagate_group_delta, remove_track_from_group,
    save_tape_console_to_project,
};

#[test]
fn formula_speed_topology_matrix_is_complete_and_finite() {
    let mut combos = 0usize;
    for formula in TapeFormula::ALL {
        let phys = formula.physics();
        assert!(phys.saturation_magnetization_ms.is_finite());
        assert!(phys.saturation_magnetization_ms > 0.0);
        assert!(phys.domain_density_a > 0.0);
        assert!(phys.pinning_k > 0.0);
        assert!((0.0..=1.0).contains(&phys.reversibility_c));
        assert!(phys.coupling_alpha > 0.0);
        assert!(phys.nominal_flux_nwb_m > 0.0);
        assert!(phys.high_freq_rolloff_hz > 10_000.0);
        assert!(phys.noise_floor_dbfs < 0.0);

        for speed in TapeSpeedIps::ALL {
            assert!(speed.ips_value() > 0.0);
            assert!(speed.head_bump_center_hz() > 20.0);
            assert!(speed.head_bump_gain_db() > 0.0);
            assert!(speed.head_bump_q() > 0.0);
            assert!(speed.gap_loss_cutoff_hz() > 10_000.0);

            for topology in ConsoleTopology::ALL {
                let profile = topology.profile();
                assert!(
                    (profile.even_harmonic_ratio + profile.odd_harmonic_ratio - 1.0).abs() < 1e-5
                );
                assert!((0.0..=1.0).contains(&profile.transformer_saturation));
                assert!(profile.default_crosstalk_db < 0.0);
                let state = TapeConsoleStudioState {
                    tape_formula: formula,
                    tape_speed: speed,
                    console_topology: topology,
                    ..TapeConsoleStudioState::default()
                };
                assert!(state.validate().is_ok());
                assert!(state.effective_high_freq_rolloff_hz().is_finite());
                assert!(state.effective_noise_floor_dbfs() < 0.0);
                combos += 1;
            }
        }
    }
    assert_eq!(combos, 4 * 3 * 3);
}

#[test]
fn speed_head_bump_and_noise_progression_are_monotonic() {
    assert!(TapeSpeedIps::Ips7_5.head_bump_center_hz() < TapeSpeedIps::Ips15.head_bump_center_hz());
    assert!(TapeSpeedIps::Ips15.head_bump_center_hz() < TapeSpeedIps::Ips30.head_bump_center_hz());
    assert!(TapeSpeedIps::Ips7_5.gap_loss_cutoff_hz() < TapeSpeedIps::Ips15.gap_loss_cutoff_hz());
    assert!(TapeSpeedIps::Ips15.gap_loss_cutoff_hz() < TapeSpeedIps::Ips30.gap_loss_cutoff_hz());
    assert!(
        TapeSpeedIps::Ips7_5.noise_floor_offset_db() > TapeSpeedIps::Ips15.noise_floor_offset_db()
    );
    assert!(
        TapeSpeedIps::Ips15.noise_floor_offset_db() > TapeSpeedIps::Ips30.noise_floor_offset_db()
    );
}

#[test]
fn eq_standards_have_distinct_time_constants() {
    let all = TapeEqStandard::ALL;
    assert_eq!(all.len(), 3);
    assert_ne!(all[0].time_constants_us(), all[1].time_constants_us());
    assert_ne!(all[1].time_constants_us(), all[2].time_constants_us());
}

#[test]
fn sanitize_recovers_from_nan_inf_and_out_of_range_values() {
    let bad = TapeConsoleStudioState {
        schema_version: 999,
        bias_calibration: BiasCalibration {
            bias_trim_db: f32::NAN,
            head_gap_um: f32::INFINITY,
            calibration_eq_curve: TapeEqStandard::Ccir,
        },
        drive_db: f32::NEG_INFINITY,
        output_trim_db: 999.0,
        crosstalk_amount: -5.0,
        wow_flutter_amount: 42.0,
        ..TapeConsoleStudioState::default()
    };
    assert!(bad.validate().is_err());

    let clean = bad.sanitized();
    assert!(clean.validate().is_ok());
    assert_eq!(clean.schema_version, TAPE_CONSOLE_STUDIO_SCHEMA_VERSION);
    assert_eq!(clean.bias_calibration.bias_trim_db, DEFAULT_BIAS_TRIM_DB);
    assert_eq!(clean.bias_calibration.head_gap_um, DEFAULT_HEAD_GAP_UM);
    assert_eq!(clean.drive_db, DEFAULT_STUDIO_DRIVE_DB);
    assert_eq!(clean.output_trim_db, MAX_STUDIO_OUTPUT_TRIM_DB);
    assert_eq!(clean.crosstalk_amount, 0.0);
    assert_eq!(clean.wow_flutter_amount, 1.0);

    let clamped_low = TapeConsoleStudioState {
        drive_db: -100.0,
        output_trim_db: -100.0,
        bias_calibration: BiasCalibration {
            bias_trim_db: -9.0,
            head_gap_um: 0.1,
            calibration_eq_curve: TapeEqStandard::Aes,
        },
        ..TapeConsoleStudioState::default()
    }
    .sanitized();
    assert_eq!(clamped_low.drive_db, MIN_STUDIO_DRIVE_DB);
    assert_eq!(clamped_low.output_trim_db, MIN_STUDIO_OUTPUT_TRIM_DB);
    assert_eq!(clamped_low.bias_calibration.bias_trim_db, MIN_BIAS_TRIM_DB);
    assert_eq!(clamped_low.bias_calibration.head_gap_um, MIN_HEAD_GAP_UM);

    let clamped_high = TapeConsoleStudioState {
        drive_db: 100.0,
        bias_calibration: BiasCalibration {
            bias_trim_db: 9.0,
            head_gap_um: 25.0,
            calibration_eq_curve: TapeEqStandard::Nab,
        },
        ..TapeConsoleStudioState::default()
    }
    .sanitized();
    assert_eq!(clamped_high.drive_db, MAX_STUDIO_DRIVE_DB);
    assert_eq!(clamped_high.bias_calibration.bias_trim_db, MAX_BIAS_TRIM_DB);
    assert_eq!(clamped_high.bias_calibration.head_gap_um, MAX_HEAD_GAP_UM);
    assert_eq!(DEFAULT_STUDIO_OUTPUT_TRIM_DB, 0.0);
    assert_eq!(DEFAULT_CROSSTALK_AMOUNT, 0.25);
    assert_eq!(DEFAULT_WOW_FLUTTER_AMOUNT, 0.15);
}

#[test]
fn group_link_slots_propagation_clamping_and_membership() {
    assert_eq!(GroupLinkSlot::ALL.len(), GROUP_LINK_SLOT_COUNT);
    assert!(GroupLinkSlot::new(GROUP_LINK_SLOT_COUNT).is_err());

    let mut state = TapeConsoleStudioState::default();
    assert!(assign_track_to_group(&mut state, 0, 10).unwrap());
    assert!(assign_track_to_group(&mut state, 0, 12).unwrap());
    assert!(assign_track_to_group(&mut state, 1, 12).unwrap());
    assert!(!state.groups[0].member_tracks.contains(&12));
    assert!(state.groups[1].member_tracks.contains(&12));

    let disabled_count = propagate_group_delta(
        &mut state,
        0,
        &GroupLinkDelta {
            drive_trim_delta_db: 4.5,
            crosstalk_delta: 0.2,
            linked_tape_formula: Some(TapeFormula::Formula900),
            linked_speed: Some(TapeSpeedIps::Ips30),
            linked_topology: Some(ConsoleTopology::TubeBus),
            noise_enabled: Some(true),
        },
    )
    .unwrap();
    assert_eq!(disabled_count, 0);
    assert!(state.track_overrides.is_empty());

    state.groups[0].enabled = true;
    let updated = propagate_group_delta(
        &mut state,
        0,
        &GroupLinkDelta {
            drive_trim_delta_db: 4.5,
            crosstalk_delta: 0.2,
            linked_tape_formula: Some(TapeFormula::Formula900),
            linked_speed: Some(TapeSpeedIps::Ips30),
            linked_topology: Some(ConsoleTopology::TubeBus),
            noise_enabled: Some(true),
        },
    )
    .unwrap();
    assert_eq!(updated, 1);
    let track10 = state.track_overrides.get(&10).unwrap();
    assert_eq!(track10.tape_formula, TapeFormula::Formula900);
    assert_eq!(track10.tape_speed, TapeSpeedIps::Ips30);
    assert_eq!(track10.console_topology, ConsoleTopology::TubeBus);
    assert!((track10.drive_trim_db - 4.5).abs() < 1e-6);
    assert!((track10.crosstalk_amount - 0.45).abs() < 1e-6);
    assert!(track10.noise_enabled);

    let clamped = propagate_group_delta(
        &mut state,
        0,
        &GroupLinkDelta {
            drive_trim_delta_db: 50.0,
            crosstalk_delta: f32::NAN,
            ..GroupLinkDelta::default()
        },
    )
    .unwrap();
    assert_eq!(clamped, 1);
    assert_eq!(state.groups[0].drive_trim_db, MAX_GROUP_DRIVE_TRIM_DB);
    assert_eq!(
        state.track_overrides.get(&10).unwrap().drive_trim_db,
        MAX_GROUP_DRIVE_TRIM_DB
    );
    assert!((state.groups[0].crosstalk_amount - 0.45).abs() < 1e-6);

    propagate_group_delta(
        &mut state,
        0,
        &GroupLinkDelta {
            drive_trim_delta_db: -100.0,
            crosstalk_delta: f32::NEG_INFINITY,
            ..GroupLinkDelta::default()
        },
    )
    .unwrap();
    assert_eq!(state.groups[0].drive_trim_db, MIN_GROUP_DRIVE_TRIM_DB);
    assert_eq!(
        state.track_overrides.get(&10).unwrap().drive_trim_db,
        MIN_GROUP_DRIVE_TRIM_DB
    );

    assert!(remove_track_from_group(&mut state, 0, 10).unwrap());
    assert!(!state.groups[0].member_tracks.contains(&10));
    assert!(matches!(
        propagate_group_delta(&mut state, 8, &GroupLinkDelta::default()),
        Err(TapeConsoleModelError::InvalidGroupSlot { index: 8, .. })
    ));
}

#[test]
fn persistence_roundtrip_and_fnv1a_digest_are_deterministic() {
    let mut state = TapeConsoleStudioState {
        tape_formula: TapeFormula::FormulaGp9,
        tape_speed: TapeSpeedIps::Ips30,
        bias_calibration: BiasCalibration {
            bias_trim_db: -0.75,
            head_gap_um: 2.2,
            calibration_eq_curve: TapeEqStandard::Aes,
        },
        console_topology: ConsoleTopology::AmericanDiscrete,
        drive_db: 3.5,
        output_trim_db: -1.25,
        crosstalk_amount: 0.35,
        noise_enabled: true,
        wow_flutter_amount: 0.22,
        bypass: false,
        ..TapeConsoleStudioState::default()
    };
    state.groups[2].enabled = true;
    state.groups[2].label_zh = "鼓组母线".to_owned();
    assert!(assign_track_to_group(&mut state, 2, 1).unwrap());
    assert!(assign_track_to_group(&mut state, 2, 2).unwrap());
    propagate_group_delta(
        &mut state,
        2,
        &GroupLinkDelta {
            drive_trim_delta_db: 2.0,
            crosstalk_delta: 0.1,
            linked_tape_formula: Some(TapeFormula::Formula250),
            linked_speed: Some(TapeSpeedIps::Ips7_5),
            linked_topology: Some(ConsoleTopology::TubeBus),
            noise_enabled: Some(true),
        },
    )
    .unwrap();

    let digest_before = state.compute_deterministic_digest();
    let value = state.to_extra_field_value().unwrap();
    let restored = TapeConsoleStudioState::from_extra_field_value(&value).unwrap();
    assert_eq!(state, restored);
    assert_eq!(digest_before, restored.compute_deterministic_digest());

    let project_name = NonEmptyString::new("tape-console-test").unwrap();
    let bpm = BpmMilli::new(120_000).unwrap();
    let sig = TimeSignature::new(4, BeatUnit::Quarter).unwrap();
    let mut project = Project::new(project_name, Timebase::new(bpm, sig));
    save_tape_console_to_project(&mut project, &state).unwrap();
    assert!(
        project
            .extra_fields
            .contains_key(TAPE_CONSOLE_STUDIO_EXTENSION_KEY)
    );
    let loaded = load_tape_console_from_project(&project).unwrap().unwrap();
    assert_eq!(loaded, state);
    assert_eq!(loaded.compute_deterministic_digest(), digest_before);

    let zero_pos = TapeConsoleStudioState {
        drive_db: 0.0_f32,
        ..TapeConsoleStudioState::default()
    };
    let zero_neg = TapeConsoleStudioState {
        drive_db: -0.0_f32,
        ..TapeConsoleStudioState::default()
    };
    assert_eq!(
        zero_pos.compute_deterministic_digest(),
        zero_neg.compute_deterministic_digest()
    );
}

#[test]
fn persistence_rejects_invalid_schema_versions() {
    let missing = serde_json::json!({});
    assert!(matches!(
        TapeConsoleStudioState::from_extra_field_value(&missing),
        Err(TapeConsoleModelError::MissingSchemaVersion)
    ));

    let mut v0 = TapeConsoleStudioState::default()
        .to_extra_field_value()
        .unwrap();
    v0["schema_version"] = serde_json::json!(0);
    assert!(matches!(
        TapeConsoleStudioState::from_extra_field_value(&v0),
        Err(TapeConsoleModelError::UnsupportedSchemaVersion { found: 0, .. })
    ));

    let mut v99 = TapeConsoleStudioState::default()
        .to_extra_field_value()
        .unwrap();
    v99["schema_version"] = serde_json::json!(99);
    assert!(matches!(
        TapeConsoleStudioState::from_extra_field_value(&v99),
        Err(TapeConsoleModelError::UnsupportedSchemaVersion { found: 99, .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tape_console_model");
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

    assert_eq!(checked_files, 5);
}
