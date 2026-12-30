use unbound_daw_core::NonEmptyString;
use unbound_daw_core::analog_calibration_planner::VuReferenceLevel;
use unbound_daw_core::model::Project;
use unbound_daw_core::tape_console_model::{
    ConsoleTopology, TapeConsoleStudioState, TapeFormula, TapeSpeedIps,
    load_tape_console_from_project,
};
use unbound_daw_core::tape_console_studio_bridge::{
    DEFAULT_CALIBRATION_SAMPLE_RATE_HZ, apply_calibration_gain_staging,
    capture_studio_calibration_snapshot, compare_studio_calibration_snapshots,
    derive_default_track_levels, load_or_default_tape_console_project,
    plan_tape_console_calibration, save_and_verify_tape_console_project,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("TapeConsoleW2").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn project_extra_fields_persistence_roundtrip_and_fnv1a_integrity() {
    let mut project = make_test_project();
    let default_loaded =
        load_or_default_tape_console_project(&project).expect("load default studio state");
    assert_eq!(default_loaded, TapeConsoleStudioState::default());

    let mut studio = TapeConsoleStudioState {
        tape_formula: TapeFormula::FormulaGp9,
        tape_speed: TapeSpeedIps::Ips30,
        drive_db: 4.5,
        console_topology: ConsoleTopology::BritishVca,
        output_trim_db: -1.5,
        crosstalk_amount: 0.42,
        ..TapeConsoleStudioState::default()
    };
    studio.bias_calibration.bias_trim_db = 0.25;

    let digest_before = save_and_verify_tape_console_project(&mut project, &studio)
        .expect("save and verify tape console state");
    assert_ne!(digest_before, 0);
    assert!(project.extra_fields.contains_key("tape_console_studio_v1"));

    let reloaded = load_tape_console_from_project(&project)
        .expect("load tape console state")
        .expect("state must exist in project extra_fields");
    assert_eq!(reloaded.tape_formula, TapeFormula::FormulaGp9);
    assert_eq!(reloaded.tape_speed, TapeSpeedIps::Ips30);
    assert!((reloaded.drive_db - 4.5).abs() < 1e-6);
    assert_eq!(reloaded.console_topology, ConsoleTopology::BritishVca);
    assert_eq!(reloaded.compute_deterministic_digest(), digest_before);
}

#[test]
fn analog_calibration_planner_linkage_and_snapshot_diff() {
    let mut project = make_test_project();
    let studio_a = TapeConsoleStudioState {
        tape_formula: TapeFormula::Formula456,
        tape_speed: TapeSpeedIps::Ips15,
        console_topology: ConsoleTopology::BritishVca,
        ..TapeConsoleStudioState::default()
    };

    let levels = derive_default_track_levels(&project, &studio_a, VuReferenceLevel::Minus18Dbfs);
    let plan_a = plan_tape_console_calibration(
        &project,
        &studio_a,
        Some(&levels),
        VuReferenceLevel::Minus18Dbfs,
        DEFAULT_CALIBRATION_SAMPLE_RATE_HZ,
    );
    assert!(plan_a.gain_staging.recommended_bus_trim_db.is_finite());

    let snap_a = capture_studio_calibration_snapshot("校准前基准", &plan_a);

    let mut studio_b = studio_a.clone();
    studio_b.tape_formula = TapeFormula::Formula900;
    studio_b.tape_speed = TapeSpeedIps::Ips30;
    studio_b.drive_db = 3.5;
    studio_b.console_topology = ConsoleTopology::AmericanDiscrete;
    apply_calibration_gain_staging(&mut studio_b, &plan_a);

    let plan_b = plan_tape_console_calibration(
        &project,
        &studio_b,
        Some(&levels),
        VuReferenceLevel::Minus18Dbfs,
        DEFAULT_CALIBRATION_SAMPLE_RATE_HZ,
    );
    let snap_b = capture_studio_calibration_snapshot("自动增益校准后", &plan_b);
    let diff = compare_studio_calibration_snapshots(&snap_a, &snap_b);
    assert!(!diff.identical);

    let digest_b = save_and_verify_tape_console_project(&mut project, &studio_b)
        .expect("persist calibrated studio state");
    let reloaded = load_or_default_tape_console_project(&project).expect("reload calibrated state");
    assert_eq!(reloaded.compute_deterministic_digest(), digest_b);
}
