use unbound_daw_core::NonEmptyString;
use unbound_daw_core::model::Project;
use unbound_daw_core::spectral_dynamics_model::{
    AbComparisonSlot, AuditionListenMode, SPECTRAL_DYNAMICS_EXTENSION_KEY, SpectralDynamicsCommand,
    SpectralDynamicsStudioState, apply_studio_command, builtin_spectral_dynamics_presets,
    load_spectral_dynamics_state, state_fnv1a_checksum, undo_studio_command,
};
use unbound_daw_core::spectral_dynamics_studio_bridge::{
    TELEMETRY_SPECTRUM_BINS, apply_smart_suggestion_to_studio, diagnose_spectral_masking_from_bins,
    load_or_default_spectral_dynamics_project, project_has_spectral_dynamics_extension,
    save_and_verify_spectral_dynamics_project,
};
use unbound_daw_core::spectral_masking_planner::MaskingPlannerConfig;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("SpecDynW2Bridge").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn project_extra_fields_persistence_roundtrip_and_checksum_integrity() {
    let mut project = make_test_project();
    assert!(!project_has_spectral_dynamics_extension(&project));
    let default_state =
        load_or_default_spectral_dynamics_project(&project).expect("load default studio state");
    assert_eq!(default_state, SpectralDynamicsStudioState::default());

    let presets = builtin_spectral_dynamics_presets();
    assert!(presets.len() >= 6);

    let mut studio = SpectralDynamicsStudioState::default();
    let _ = apply_studio_command(
        &mut studio,
        SpectralDynamicsCommand::ApplyBuiltinPreset {
            preset_id: presets[0].id.clone(),
        },
    )
    .expect("apply builtin preset");
    let _ = apply_studio_command(
        &mut studio,
        SpectralDynamicsCommand::SwitchAbSlot(AbComparisonSlot::SlotB),
    )
    .expect("switch to slot b");
    let _ = apply_studio_command(
        &mut studio,
        SpectralDynamicsCommand::SetListenMode(AuditionListenMode::ResonanceDelta),
    )
    .expect("set listen mode");

    let digest_before = save_and_verify_spectral_dynamics_project(&mut project, &studio)
        .expect("save and verify spectral dynamics state");
    assert_ne!(digest_before, 0);
    assert!(project_has_spectral_dynamics_extension(&project));
    assert!(
        project
            .extra_fields
            .contains_key(SPECTRAL_DYNAMICS_EXTENSION_KEY)
    );

    let reloaded = load_spectral_dynamics_state(&project)
        .expect("load spectral dynamics state")
        .expect("state must exist in extra_fields");
    assert_eq!(reloaded.active_slot, AbComparisonSlot::SlotB);
    assert_eq!(reloaded.listen_mode, AuditionListenMode::ResonanceDelta);
    assert_eq!(
        state_fnv1a_checksum(&reloaded).expect("reloaded checksum"),
        digest_before
    );
}

#[test]
fn masking_diagnosis_from_telemetry_bins_and_smart_suggestion_apply_undo() {
    let mut project = make_test_project();
    let mut main_bins = [-42.0_f32; TELEMETRY_SPECTRUM_BINS];
    let mut sc_bins = [-46.0_f32; TELEMETRY_SPECTRUM_BINS];

    for idx in 10..16 {
        main_bins[idx] = -8.0;
        sc_bins[idx] = -9.0;
    }
    main_bins[42] = -4.0;
    main_bins[43] = -5.0;
    sc_bins[42] = -10.0;

    let report = diagnose_spectral_masking_from_bins(
        &main_bins,
        Some(&sc_bins),
        128,
        &MaskingPlannerConfig::default(),
    )
    .expect("diagnose masking from telemetry bins");
    assert!(report.overall_clarity_score.is_finite());
    assert!(
        !report.suggestions.is_empty(),
        "expected masking/resonance suggestions"
    );

    let mut studio = SpectralDynamicsStudioState::default();
    let initial_checksum = state_fnv1a_checksum(&studio).expect("initial checksum");

    let undo_rec = apply_smart_suggestion_to_studio(&mut studio, &report.suggestions[0])
        .expect("apply smart suggestion");
    let modified_checksum = state_fnv1a_checksum(&studio).expect("modified checksum");
    assert_ne!(initial_checksum, modified_checksum);

    let persisted_checksum = save_and_verify_spectral_dynamics_project(&mut project, &studio)
        .expect("persist suggested state");
    assert_eq!(persisted_checksum, modified_checksum);

    undo_studio_command(&mut studio, &undo_rec).expect("undo smart suggestion");
    assert_eq!(
        state_fnv1a_checksum(&studio).expect("restored checksum"),
        initial_checksum
    );
}
