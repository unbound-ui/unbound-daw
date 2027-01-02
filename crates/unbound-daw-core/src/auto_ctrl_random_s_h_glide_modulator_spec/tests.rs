use super::*;

fn sample_config(id: &str, seed: u64) -> RandomShModulatorConfig {
    RandomShModulatorConfig {
        modulator_id: id.to_owned(),
        seed_origin: SeedOrigin::Fixed(seed),
        sync_division: StepSyncDivision::Sixteenth,
        glide_mode: GlideCurveMode::Linear,
        glide_ratio: 0.5,
        polarity: SampleHoldPolarity::Unipolar,
        depth: 1.0,
        bipolar_offset: 0.0,
        phase_offset_steps: 0,
    }
}

#[test]
fn seed_origin_produces_distinct_deterministic_seeds() {
    let fixed_a = SeedOrigin::Fixed(42).resolve_seed();
    let fixed_b = SeedOrigin::Fixed(42).resolve_seed();
    let fixed_c = SeedOrigin::Fixed(43).resolve_seed();
    assert_eq!(fixed_a, fixed_b);
    assert_ne!(fixed_a, fixed_c);

    let slot_a = SeedOrigin::DerivedFromSlot {
        project_seed: 100,
        track_id: 1,
        modulator_slot: 0,
    }
    .resolve_seed();
    let slot_b = SeedOrigin::DerivedFromSlot {
        project_seed: 100,
        track_id: 1,
        modulator_slot: 1,
    }
    .resolve_seed();
    let slot_c = SeedOrigin::DerivedFromSlot {
        project_seed: 100,
        track_id: 2,
        modulator_slot: 0,
    }
    .resolve_seed();
    assert_ne!(slot_a, slot_b);
    assert_ne!(slot_a, slot_c);
    assert_ne!(slot_b, slot_c);
}

#[test]
fn prng_random_access_and_range() {
    let seed = SeedOrigin::Fixed(999).resolve_seed();
    let mut prng = DeterministicPrng::new(seed);
    for _ in 0..64 {
        let value = prng.next_unit_f64();
        assert!((0.0..1.0).contains(&value));
    }
    let s10_first = DeterministicPrng::sample_at_step(seed, 10);
    let s10_second = DeterministicPrng::sample_at_step(seed, 10);
    let s11 = DeterministicPrng::sample_at_step(seed, 11);
    assert_eq!(s10_first.to_bits(), s10_second.to_bits());
    assert_ne!(s10_first.to_bits(), s11.to_bits());
}

#[test]
fn step_sync_division_ticks_and_samples() -> Result<(), ModulatorSpecError> {
    let q = StepSyncDivision::Quarter.ticks_per_step(960)?;
    let e = StepSyncDivision::Eighth.ticks_per_step(960)?;
    let s = StepSyncDivision::Sixteenth.ticks_per_step(960)?;
    let t = StepSyncDivision::ThirtySecond.ticks_per_step(960)?;
    let te = StepSyncDivision::TripletEighth.ticks_per_step(960)?;
    let ts = StepSyncDivision::TripletSixteenth.ticks_per_step(960)?;
    let de = StepSyncDivision::DottedEighth.ticks_per_step(960)?;
    let free = StepSyncDivision::FreeRunningMillihz(2000).ticks_per_step(960)?;

    assert_eq!(q, Some(960));
    assert_eq!(e, Some(480));
    assert_eq!(s, Some(240));
    assert_eq!(t, Some(120));
    assert_eq!(te, Some(320));
    assert_eq!(ts, Some(160));
    assert_eq!(de, Some(720));
    assert_eq!(free, None);

    let quarter_samples = StepSyncDivision::Quarter.step_duration_samples(120.0, 48_000.0)?;
    assert!((quarter_samples - 24_000.0).abs() < 1e-6);

    let free_samples =
        StepSyncDivision::FreeRunningMillihz(2000).step_duration_samples(120.0, 48_000.0)?;
    assert!((free_samples - 24_000.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn glide_curves_satisfy_boundary_and_monotonicity() {
    for mode in [
        GlideCurveMode::Linear,
        GlideCurveMode::Exponential,
        GlideCurveMode::SCurve,
    ] {
        let start = mode.apply_curve(0.0);
        let mid = mode.apply_curve(0.5);
        let end = mode.apply_curve(1.0);
        assert!(start.abs() < 1e-6);
        assert!((end - 1.0).abs() < 1e-6);
        assert!(mid > start && mid < end);
    }
    assert!((GlideCurveMode::None.apply_curve(0.25) - 1.0).abs() < 1e-12);
    assert!((GlideCurveMode::SCurve.apply_curve(0.5) - 0.5).abs() < 1e-6);
    assert!(GlideCurveMode::Exponential.apply_curve(0.5) > 0.5);
}

#[test]
fn engine_glide_and_hold_phases() -> Result<(), ModulatorSpecError> {
    let config = sample_config("mod_filter_cutoff", 12345);
    let mut engine = RandomShModulatorEngine::new(config)?;
    let start = engine.evaluate_at_step(5, 0.0)?;
    let quarter = engine.evaluate_at_step(5, 0.25)?;
    let hold = engine.evaluate_at_step(5, 0.5)?;
    let late_hold = engine.evaluate_at_step(5, 0.95)?;

    assert!((start.glided_raw - start.previous_raw).abs() < 1e-9);
    let expected_mid = start.previous_raw + (start.target_raw - start.previous_raw) * 0.5;
    assert!((quarter.glided_raw - expected_mid).abs() < 1e-9);
    assert!((hold.glided_raw - start.target_raw).abs() < 1e-9);
    assert!((late_hold.glided_raw - start.target_raw).abs() < 1e-9);

    let advanced = engine.advance_to_step(5, 0.75)?;
    assert_eq!(engine.last_step_index(), 5);
    assert!((advanced.output_value - late_hold.output_value).abs() < 1e-9);

    engine.reset();
    assert_eq!(engine.last_step_index(), 0);
    Ok(())
}

#[test]
fn engine_bipolar_and_tick_sync() -> Result<(), ModulatorSpecError> {
    let mut config = sample_config("mod_pan", 777);
    config.polarity = SampleHoldPolarity::Bipolar;
    config.depth = 0.8;
    config.bipolar_offset = 0.1;
    config.glide_mode = GlideCurveMode::SCurve;

    let engine = RandomShModulatorEngine::new(config)?;
    let tick_snap = engine.evaluate_at_tick(1200, 960)?;
    assert!(tick_snap.is_some());
    if let Some(snap) = tick_snap {
        assert_eq!(snap.step_index, 5);
        assert!(snap.sub_step_phase.abs() < 1e-9);
        assert!((-1.0..=1.0).contains(&snap.output_value));
    }

    let sample_snap = engine.evaluate_at_sample(30_000, 120.0, 48_000.0)?;
    assert_eq!(sample_snap.step_index, 5);
    assert!((-1.0..=1.0).contains(&sample_snap.output_value));
    Ok(())
}

#[test]
fn validation_rejects_invalid_configs_with_chinese_errors() {
    let mut bad_id = sample_config("   ", 1);
    let err_id = RandomShModulatorEngine::new(bad_id.clone());
    assert!(matches!(err_id, Err(ModulatorSpecError::EmptyModulatorId)));
    if let Err(err) = err_id {
        assert!(err.to_string().contains("标识"));
    }

    bad_id.modulator_id = "ok".to_owned();
    bad_id.glide_ratio = 1.5;
    assert!(matches!(
        RandomShModulatorEngine::new(bad_id.clone()),
        Err(ModulatorSpecError::InvalidGlideRatio)
    ));

    bad_id.glide_ratio = 0.5;
    bad_id.depth = -0.1;
    assert!(matches!(
        RandomShModulatorEngine::new(bad_id.clone()),
        Err(ModulatorSpecError::InvalidDepth)
    ));

    bad_id.depth = 1.0;
    bad_id.bipolar_offset = 2.0;
    assert!(matches!(
        RandomShModulatorEngine::new(bad_id.clone()),
        Err(ModulatorSpecError::InvalidOffset)
    ));

    bad_id.bipolar_offset = 0.0;
    bad_id.sync_division = StepSyncDivision::FreeRunningMillihz(10);
    assert!(matches!(
        RandomShModulatorEngine::new(bad_id),
        Err(ModulatorSpecError::InvalidFreeRateMillihz)
    ));
}

#[test]
fn registry_batch_sync_and_digest_determinism() -> Result<(), ModulatorSpecError> {
    let mut reg_a = ModulatorSyncRegistry::new();
    assert!(matches!(
        reg_a.evaluate_batch_at_sample(0, 120.0, 48_000.0),
        Err(ModulatorSpecError::EmptyBatch)
    ));

    reg_a.register(sample_config("alpha", 11))?;
    reg_a.register(sample_config("beta", 22))?;
    assert_eq!(reg_a.count(), 2);
    assert!(matches!(
        reg_a.register(sample_config("alpha", 33)),
        Err(ModulatorSpecError::DuplicateModulatorId(_))
    ));
    reg_a.set_locked("alpha", true)?;
    assert!(reg_a.is_locked("alpha"));
    assert!(!reg_a.is_locked("beta"));
    assert!(matches!(
        reg_a.set_locked("missing", true),
        Err(ModulatorSpecError::UnknownModulatorId(_))
    ));

    let mut reg_b = ModulatorSyncRegistry::new();
    reg_b.register(sample_config("beta", 22))?;
    reg_b.register(sample_config("alpha", 11))?;
    reg_b.set_locked("alpha", true)?;

    let digest_a = reg_a.compute_sync_digest(12_000, 128.0, 48_000.0)?;
    let digest_b = reg_b.compute_sync_digest(12_000, 128.0, 48_000.0)?;
    assert_eq!(digest_a, digest_b);
    Ok(())
}
