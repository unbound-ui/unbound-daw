use unbound_daw_core::NonEmptyString;
use unbound_daw_core::granular_morph_studio_bridge::{
    DEFAULT_GRANMORPH_SAMPLE_RATE_HZ, compile_wavetable_bank_from_patch,
    load_or_default_granular_morph_project, plan_grain_trajectory_from_patch,
    save_and_verify_granular_morph_project,
};
use unbound_daw_core::granular_wavetable_model::{
    GRANMORPH_EXTENSION_KEY, GrainWindowKind, GranularMorphPatch, HarmonicWarpOp,
    SpectralInterpMode, factory_presets, load_project_granular_morph,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::spectral_wavetable_planner::{
    FORMANT_BANDS, FRAME_SAMPLES, TERRAIN_SUMMARY_POINTS, WAVETABLE_FRAMES,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("GranMorphW2Core").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn project_extra_fields_persistence_roundtrip_and_sibling_isolation() {
    let mut project = make_test_project();
    project.extra_fields.insert(
        "tape_console_studio_v1".to_owned(),
        serde_json::json!({ "keep": true }),
    );
    project.extra_fields.insert(
        "modular_cv_v1".to_owned(),
        serde_json::json!({ "keep": true }),
    );

    let default_loaded =
        load_or_default_granular_morph_project(&project).expect("load default granmorph patch");
    assert_eq!(default_loaded, GranularMorphPatch::default());

    let mut patch = factory_presets().into_iter().nth(1).unwrap_or_default();
    patch.wavetable.morph_position = 0.62;
    patch.wavetable.interp_mode = SpectralInterpMode::LogPerceptual;
    patch.wavetable.warp_op = HarmonicWarpOp::SpectralFold;
    patch.wavetable.warp_amount = 0.35;
    patch.grain_cloud.density_hz = 48.0;
    patch.grain_cloud.window_kind = GrainWindowKind::Tukey;
    patch.formant.shift_semitones = 4.5;

    let digest = save_and_verify_granular_morph_project(&mut project, &patch)
        .expect("save and verify granmorph patch");
    assert_ne!(digest, 0);
    assert!(project.extra_fields.contains_key(GRANMORPH_EXTENSION_KEY));
    assert!(project.extra_fields.contains_key("tape_console_studio_v1"));
    assert!(project.extra_fields.contains_key("modular_cv_v1"));

    let reloaded = load_project_granular_morph(&project)
        .expect("load persisted patch")
        .expect("patch must exist");
    assert_eq!(reloaded.content_hash_fnv1a64(), digest);
    assert!((reloaded.wavetable.morph_position - 0.62).abs() < 1e-9);
    assert_eq!(reloaded.grain_cloud.window_kind, GrainWindowKind::Tukey);
    assert!((reloaded.formant.shift_semitones - 4.5).abs() < 1e-9);
}

#[test]
fn spectral_wavetable_planner_bank_and_trajectory_determinism() {
    let mut patch = GranularMorphPatch::default();
    patch.wavetable.harmonic_tilt = 0.4;
    patch.wavetable.odd_even_balance = -0.25;
    patch.wavetable.warp_op = HarmonicWarpOp::CombFilter;
    patch.wavetable.warp_amount = 0.3;
    patch.grain_cloud.density_hz = 32.0;
    patch.grain_cloud.position_norm = 0.45;
    patch.grain_cloud.position_spray = 0.2;

    let bank_a = compile_wavetable_bank_from_patch(&patch, None).expect("compile bank a");
    let bank_b = compile_wavetable_bank_from_patch(&patch, None).expect("compile bank b");
    assert_eq!(bank_a.frame_count(), WAVETABLE_FRAMES);
    assert_eq!(bank_a.frames[0].len(), FRAME_SAMPLES);
    assert_eq!(bank_a.formant_envelopes.len(), WAVETABLE_FRAMES);
    assert_eq!(bank_a.formant_envelopes[0].len(), FORMANT_BANDS);
    assert_eq!(bank_a.terrain_summary.len(), WAVETABLE_FRAMES);
    assert_eq!(bank_a.terrain_summary[0].len(), TERRAIN_SUMMARY_POINTS);
    assert_eq!(bank_a.bank_hash_fnv1a64, bank_b.bank_hash_fnv1a64);
    assert_eq!(bank_a.bank_hash_fnv1a64, bank_a.recompute_hash());

    let traj_a = plan_grain_trajectory_from_patch(
        &patch,
        0x4752_414E_2026_0787,
        1.5,
        DEFAULT_GRANMORPH_SAMPLE_RATE_HZ,
    );
    let traj_b = plan_grain_trajectory_from_patch(
        &patch,
        0x4752_414E_2026_0787,
        1.5,
        DEFAULT_GRANMORPH_SAMPLE_RATE_HZ,
    );
    assert!(!traj_a.events.is_empty());
    assert_eq!(traj_a, traj_b);
}
