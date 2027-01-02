use super::{
    CorrelationMetrics, LissajousPhaseScope, MonoAlertLevel, PhaseScopeConfig, PhaseScopeError,
    PhaseScopeRegistry, PolarDecayGrid, PolarPoint, ScopeDisplayMode, StereoSample,
};

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = PhaseScopeConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.grid_size = 64;
    assert_eq!(cfg.validate(), Err(PhaseScopeError::InvalidGridSize(64)));

    cfg.grid_size = 15;
    assert_eq!(cfg.validate(), Err(PhaseScopeError::InvalidGridSize(15)));

    cfg = PhaseScopeConfig::default();
    cfg.sample_rate_hz = 4000;
    assert_eq!(
        cfg.validate(),
        Err(PhaseScopeError::InvalidSampleRate(4000))
    );

    cfg = PhaseScopeConfig::default();
    cfg.decay_half_life_ms = 0.0;
    assert!(matches!(
        cfg.validate(),
        Err(PhaseScopeError::InvalidHalfLifeMs(_))
    ));

    cfg = PhaseScopeConfig::default();
    cfg.mono_alert_corr_threshold = 0.2;
    cfg.mono_recover_corr_threshold = 0.1;
    assert!(matches!(
        cfg.validate(),
        Err(PhaseScopeError::InvalidMonoThreshold(_))
    ));
}

#[test]
fn error_display_messages_are_chinese() {
    let err = PhaseScopeError::InvalidGridSize(16);
    assert!(err.to_string().contains("极坐标网格尺寸"));
    let err2 = PhaseScopeError::EmptyFrameBatch;
    assert!(err2.to_string().contains("采样帧批次"));
}

#[test]
fn polar_mapping_lissajous_45_mono_is_vertical() {
    let cfg = PhaseScopeConfig::default();
    let sample = StereoSample::new(0.8, 0.8);
    let point = PolarPoint::from_sample(sample, &cfg);
    assert!(point.x.abs() < 1e-9);
    assert!(point.y > 0.99);
    assert!((point.radius - 1.0).abs() < 1e-6);
}

#[test]
fn polar_mapping_anti_phase_is_horizontal() {
    let cfg = PhaseScopeConfig::default();
    let sample = StereoSample::new(0.7, -0.7);
    let point = PolarPoint::from_sample(sample, &cfg);
    assert!(point.x > 0.98);
    assert!(point.y.abs() < 1e-9);
}

#[test]
fn polar_mapping_cartesian_mode_preserves_lr() {
    let cfg = PhaseScopeConfig {
        display_mode: ScopeDisplayMode::CartesianLr,
        ..PhaseScopeConfig::default()
    };
    let sample = StereoSample::new(-0.5, 0.25);
    let point = PolarPoint::from_sample(sample, &cfg);
    assert!((point.x + 0.5).abs() < 1e-9);
    assert!((point.y - 0.25).abs() < 1e-9);
}

#[test]
fn grid_decay_and_prune_follow_half_life() -> Result<(), PhaseScopeError> {
    let mut grid = PolarDecayGrid::new(33)?;
    let pt = PolarPoint {
        x: 0.0,
        y: 0.5,
        radius: 0.5,
        angle_rad: core::f64::consts::FRAC_PI_2,
    };
    let cell = grid.deposit_point(pt, 0.8);
    assert_eq!(grid.active_count(), 1);

    let pruned = grid.apply_decay(100.0, 100.0, 0.01)?;
    assert_eq!(pruned, 0);
    let val = grid.active_cells().get(&cell).copied().unwrap_or(0.0);
    assert!((val - 0.4).abs() < 1e-9);

    let pruned_all = grid.apply_decay(1000.0, 100.0, 0.01)?;
    assert_eq!(pruned_all, 1);
    assert_eq!(grid.active_count(), 0);
    Ok(())
}

#[test]
fn grid_sector_histogram_rejects_bad_count() -> Result<(), PhaseScopeError> {
    let grid = PolarDecayGrid::new(33)?;
    assert_eq!(
        grid.polar_sector_histogram(2),
        Err(PhaseScopeError::InvalidSectorCount(2))
    );
    let hist = grid.polar_sector_histogram(8)?;
    assert_eq!(hist.len(), 8);
    Ok(())
}

#[test]
fn correlation_metrics_detects_mono_and_inverted() -> Result<(), PhaseScopeError> {
    let cfg = PhaseScopeConfig::default();
    let mono = vec![StereoSample::new(0.5, 0.5), StereoSample::new(-0.5, -0.5)];
    let m_mono = CorrelationMetrics::compute(&mono, &cfg)?;
    assert!((m_mono.correlation - 1.0).abs() < 1e-9);
    assert!(m_mono.stereo_width < 1e-9);
    assert!(m_mono.is_active);

    let inv = vec![StereoSample::new(0.6, -0.6), StereoSample::new(-0.6, 0.6)];
    let m_inv = CorrelationMetrics::compute(&inv, &cfg)?;
    assert!((m_inv.correlation + 1.0).abs() < 1e-9);
    assert!((m_inv.stereo_width - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn correlation_rejects_non_finite_and_empty() {
    let cfg = PhaseScopeConfig::default();
    assert_eq!(
        CorrelationMetrics::compute(&[], &cfg),
        Err(PhaseScopeError::EmptyFrameBatch)
    );
    let bad = vec![StereoSample::new(f64::NAN, 0.0)];
    assert_eq!(
        CorrelationMetrics::compute(&bad, &cfg),
        Err(PhaseScopeError::InvalidSampleValue)
    );
}

#[test]
fn scope_alert_transitions_and_hold_decay() -> Result<(), PhaseScopeError> {
    let cfg = PhaseScopeConfig {
        alert_hold_ms: 200.0,
        ..PhaseScopeConfig::default()
    };
    let mut scope = LissajousPhaseScope::new(cfg)?;

    let mono = vec![StereoSample::new(0.5, 0.5); 8];
    let snap_mono = scope.process_batch(&mono, 20.0)?;
    assert_eq!(snap_mono.alert_level, MonoAlertLevel::MonoCollapse);

    let inv = vec![StereoSample::new(0.5, -0.5); 8];
    let snap_inv = scope.process_batch(&inv, 20.0)?;
    assert_eq!(snap_inv.alert_level, MonoAlertLevel::PhaseInverted);

    let snap_hold = scope.step_decay_only(100.0)?;
    assert_eq!(snap_hold.alert_level, MonoAlertLevel::PhaseInverted);

    let snap_clear = scope.step_decay_only(150.0)?;
    assert_eq!(snap_clear.alert_level, MonoAlertLevel::Normal);
    Ok(())
}

#[test]
fn scope_tracks_quadrant_energy_and_reset() -> Result<(), PhaseScopeError> {
    let mut scope = LissajousPhaseScope::new(PhaseScopeConfig::default())?;
    let batch = vec![StereoSample::new(0.8, 0.2), StereoSample::new(0.6, 0.1)];
    let snap = scope.process_batch(&batch, 16.0)?;
    assert!(snap.active_cell_count > 0);
    assert!(snap.quadrant_energies[0] > 0.0);
    assert_eq!(snap.processed_frames, 2);

    scope.reset();
    assert_eq!(scope.grid().active_count(), 0);
    assert_eq!(scope.processed_frames(), 0);
    Ok(())
}

#[test]
fn registry_manages_tracks_and_alerted_set() -> Result<(), PhaseScopeError> {
    let mut reg = PhaseScopeRegistry::new();
    reg.register_track(1, PhaseScopeConfig::default())?;
    assert_eq!(
        reg.register_track(1, PhaseScopeConfig::default()),
        Err(PhaseScopeError::DuplicateTrackId(1))
    );
    reg.register_track(2, PhaseScopeConfig::default())?;

    let inv = vec![StereoSample::new(0.5, -0.5); 4];
    let snap = reg.process_track(1, &inv, 20.0)?;
    assert_eq!(snap.alert_level, MonoAlertLevel::PhaseInverted);
    assert!(reg.alerted_tracks().contains(&1));

    let stereo = vec![StereoSample::new(0.6, 0.1), StereoSample::new(0.1, 0.6)];
    let _ = reg.process_track(2, &stereo, 20.0)?;
    assert!(!reg.alerted_tracks().contains(&2));

    let summary = reg.summary();
    assert_eq!(summary.total_tracks, 2);
    assert_eq!(summary.alerted_track_count, 1);
    assert!(summary.active_grid_cells > 0);

    reg.unregister_track(1)?;
    assert!(!reg.alerted_tracks().contains(&1));
    assert_eq!(
        reg.unregister_track(99),
        Err(PhaseScopeError::TrackNotFound(99))
    );
    Ok(())
}
