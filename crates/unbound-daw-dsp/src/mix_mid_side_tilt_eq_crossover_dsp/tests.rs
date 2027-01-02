use super::{
    CrossoverTopology, EnergyConservationMatrix, EnergyConservationMode, MidSideTiltEqCrossover,
    MsTiltConfig, TiltEqError, abs_f64, db_to_linear, energy_delta_db, is_matrix_energy_balanced,
    linear_to_db, pivot_frequency_ratio, sin_cos_f64,
};

#[test]
fn config_validation_rejects_out_of_range_values() {
    let mut cfg = MsTiltConfig::default();
    cfg.sample_rate = 4_000.0;
    assert_eq!(cfg.validate(), Err(TiltEqError::InvalidSampleRate));

    cfg = MsTiltConfig::default();
    cfg.mid_pivot_hz = 10.0;
    assert_eq!(cfg.validate(), Err(TiltEqError::InvalidPivotFreq));

    cfg = MsTiltConfig::default();
    cfg.side_pivot_hz = 25_000.0;
    assert_eq!(cfg.validate(), Err(TiltEqError::InvalidPivotFreq));

    cfg = MsTiltConfig::default();
    cfg.mid_tilt_db = 15.0;
    assert_eq!(cfg.validate(), Err(TiltEqError::InvalidTiltGainDb));

    cfg = MsTiltConfig::default();
    cfg.side_tilt_db = -13.0;
    assert_eq!(cfg.validate(), Err(TiltEqError::InvalidTiltGainDb));

    cfg = MsTiltConfig::default();
    cfg.shelf_q = 0.1;
    assert_eq!(cfg.validate(), Err(TiltEqError::InvalidShelfSlope));

    cfg = MsTiltConfig::default();
    cfg.stereo_width = 2.5;
    assert_eq!(cfg.validate(), Err(TiltEqError::InvalidStereoWidth));

    cfg = MsTiltConfig::default();
    cfg.ms_matrix_gain = -0.1;
    assert_eq!(cfg.validate(), Err(TiltEqError::InvalidMatrixGain));

    cfg = MsTiltConfig::default();
    cfg.smoothing_coeff = 1.0;
    assert_eq!(cfg.validate(), Err(TiltEqError::InvalidSmoothingCoeff));
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let errors = [
        TiltEqError::InvalidSampleRate,
        TiltEqError::InvalidPivotFreq,
        TiltEqError::InvalidTiltGainDb,
        TiltEqError::InvalidShelfSlope,
        TiltEqError::InvalidStereoWidth,
        TiltEqError::InvalidMatrixGain,
        TiltEqError::InvalidSmoothingCoeff,
        TiltEqError::InvalidFrameLength,
        TiltEqError::NonFiniteSample,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn orthonormal_ms_matrix_roundtrip_and_energy_conservation() {
    let pairs = [
        (0.8, -0.3),
        (-0.5, 0.9),
        (0.0, 0.0),
        (1.0, 1.0),
        (0.6, -0.6),
    ];
    for (l, r) in pairs {
        let (m, s) = EnergyConservationMatrix::encode(l, r);
        let energy_lr = l * l + r * r;
        let energy_ms = m * m + s * s;
        assert!(abs_f64(energy_lr - energy_ms) < 1.0e-12);
        let (rl, rr) = EnergyConservationMatrix::decode(m, s);
        assert!(abs_f64(rl - l) < 1.0e-12);
        assert!(abs_f64(rr - r) < 1.0e-12);
    }

    let snap = EnergyConservationMatrix::compute_snapshot(
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        EnergyConservationMode::MatrixFrobenius,
    );
    assert!(is_matrix_energy_balanced(&snap, 1.0e-9));
    assert!(abs_f64(snap.determinant + 1.0) < 1.0e-9);
}

#[test]
fn db_linear_conversion_roundtrip() {
    let values = [-12.0, -6.0, -3.0, 0.0, 3.0, 6.0, 12.0];
    for db in values {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!(abs_f64(back - db) < 1.0e-9);
    }
}

#[test]
fn lr4_flat_tilt_preserves_unity_magnitude_and_energy() {
    let cfg = MsTiltConfig {
        topology: CrossoverTopology::LinkwitzRiley4,
        energy_mode: EnergyConservationMode::MatrixFrobenius,
        mid_tilt_db: 0.0,
        side_tilt_db: 0.0,
        ..MsTiltConfig::default()
    };
    let mut proc = match MidSideTiltEqCrossover::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };

    for freq in [120.0, 450.0, 900.0, 2_500.0, 8_000.0] {
        let mid_db = proc.pivot_response_db(false, freq).unwrap_or(99.0);
        let side_db = proc.pivot_response_db(true, freq).unwrap_or(99.0);
        assert!(abs_f64(mid_db) < 1.0e-6);
        assert!(abs_f64(side_db) < 1.0e-6);
    }

    let mut left = [0.0_f64; 512];
    let mut right = [0.0_f64; 512];
    let mut i = 0;
    while i < left.len() {
        let t = (i as f64) / cfg.sample_rate;
        let (s1, _) = sin_cos_f64(2.0 * core::f64::consts::PI * 300.0 * t);
        let (s2, _) = sin_cos_f64(2.0 * core::f64::consts::PI * 3_200.0 * t);
        left[i] = 0.5 * s1 + 0.25 * s2;
        right[i] = 0.5 * s1 - 0.25 * s2;
        i += 1;
    }

    let tel = match proc.process_block(&mut left, &mut right) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };
    assert_eq!(tel.frames_processed, 512);
    assert!(abs_f64(tel.energy_ratio - 1.0) < 0.08);
    assert!(abs_f64(energy_delta_db(tel.input_energy, tel.output_energy)) < 0.4);
}

#[test]
fn positive_tilt_boosts_highs_and_cuts_lows_around_pivot() {
    let cfg = MsTiltConfig {
        mid_pivot_hz: 1_000.0,
        side_pivot_hz: 1_000.0,
        mid_tilt_db: 6.0,
        side_tilt_db: -6.0,
        energy_mode: EnergyConservationMode::Disabled,
        topology: CrossoverTopology::LinkwitzRiley4,
        ..MsTiltConfig::default()
    };
    let proc = match MidSideTiltEqCrossover::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };

    let mid_low = proc.pivot_response_db(false, 120.0).unwrap_or(0.0);
    let mid_high = proc.pivot_response_db(false, 8_000.0).unwrap_or(0.0);
    assert!(mid_high > mid_low + 4.0);

    let side_low = proc.pivot_response_db(true, 120.0).unwrap_or(0.0);
    let side_high = proc.pivot_response_db(true, 8_000.0).unwrap_or(0.0);
    assert!(side_low > side_high + 4.0);
}

#[test]
fn one_pole_and_lr2_topologies_process_stably() {
    for topo in [
        CrossoverTopology::OnePoleTilt,
        CrossoverTopology::LinkwitzRiley2,
        CrossoverTopology::LinkwitzRiley4,
    ] {
        let cfg = MsTiltConfig {
            topology: topo,
            mid_tilt_db: 3.0,
            side_tilt_db: -2.0,
            energy_mode: EnergyConservationMode::LoudnessPivotLocked,
            ..MsTiltConfig::default()
        };
        let mut proc = match MidSideTiltEqCrossover::new(cfg) {
            Ok(p) => p,
            Err(_) => return assert!(false),
        };
        let mut l = [0.25_f32; 256];
        let mut r = [-0.25_f32; 256];
        let mut i = 0;
        while i < l.len() {
            let phase = (i as f64) * 0.17;
            let (s, c) = sin_cos_f64(phase);
            l[i] = (0.4 * s) as f32;
            r[i] = (0.4 * c) as f32;
            i += 1;
        }
        let tel = match proc.process_block_f32(&mut l, &mut r) {
            Ok(t) => t,
            Err(_) => return assert!(false),
        };
        assert_eq!(tel.frames_processed, 256);
        assert!(tel.output_energy.is_finite());
        assert!(l.iter().all(|v| v.is_finite()));
        assert!(r.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn per_band_power_mode_and_non_finite_guard() {
    let cfg = MsTiltConfig {
        mid_tilt_db: 9.0,
        side_tilt_db: -9.0,
        energy_mode: EnergyConservationMode::PerBandPower,
        ..MsTiltConfig::default()
    };
    let mut proc = match MidSideTiltEqCrossover::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let snap = proc.energy_matrix();
    assert!(snap.mid_compensation_gain.is_finite());
    assert!(snap.side_compensation_gain.is_finite());

    assert_eq!(
        proc.process_frame(f64::NAN, 0.0),
        Err(TiltEqError::NonFiniteSample)
    );
    let mut l = [0.0_f64; 4];
    let mut r = [0.0_f64; 3];
    assert_eq!(
        proc.process_block(&mut l, &mut r),
        Err(TiltEqError::InvalidFrameLength)
    );
}

#[test]
fn reset_and_update_config_and_ratio_helper() {
    let mut proc = match MidSideTiltEqCrossover::new(MsTiltConfig::default()) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    assert!(proc.process_frame(0.5, -0.5).is_ok());
    assert_eq!(proc.telemetry().frames_processed, 1);

    proc.reset();
    assert_eq!(proc.telemetry().frames_processed, 0);

    let updated = MsTiltConfig {
        mid_pivot_hz: 600.0,
        side_pivot_hz: 1_800.0,
        ..MsTiltConfig::default()
    };
    assert!(proc.update_config(updated).is_ok());
    assert_eq!(proc.config().mid_pivot_hz, 600.0);

    let ratio = pivot_frequency_ratio(600.0, 1_800.0).unwrap_or(0.0);
    assert!(abs_f64(ratio - 3.0) < 1.0e-12);
    assert_eq!(
        pivot_frequency_ratio(0.0, 1_800.0),
        Err(TiltEqError::InvalidPivotFreq)
    );
}

#[test]
fn topology_and_energy_mode_labels_are_chinese() {
    let topos = [
        CrossoverTopology::OnePoleTilt,
        CrossoverTopology::LinkwitzRiley2,
        CrossoverTopology::LinkwitzRiley4,
    ];
    for t in topos {
        assert!(
            t.label_zh()
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
    let modes = [
        EnergyConservationMode::Disabled,
        EnergyConservationMode::PerBandPower,
        EnergyConservationMode::MatrixFrobenius,
        EnergyConservationMode::LoudnessPivotLocked,
    ];
    for m in modes {
        assert!(
            m.label_zh()
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
}
