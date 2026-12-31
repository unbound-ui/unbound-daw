use super::*;

fn approx_eq(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        BusVcaDuckingError::InvalidSampleRate,
        BusVcaDuckingError::InvalidChannelCount,
        BusVcaDuckingError::InvalidChannelIndex,
        BusVcaDuckingError::InvalidVcaGroupIndex,
        BusVcaDuckingError::InvalidGainDb,
        BusVcaDuckingError::InvalidThresholdDb,
        BusVcaDuckingError::InvalidRatio,
        BusVcaDuckingError::InvalidKneeDb,
        BusVcaDuckingError::InvalidTimeMs,
        BusVcaDuckingError::InvalidMaxReductionDb,
        BusVcaDuckingError::InvalidLookaheadSamples,
        BusVcaDuckingError::InvalidWindowSamples,
        BusVcaDuckingError::InvalidBufferLength,
        BusVcaDuckingError::InvalidMix,
    ];
    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn sanitize_guards_nan_inf_and_denormals() {
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(1.0e-40), 0.0);
    assert_eq!(sanitize_sample(-1.0e-35), 0.0);
    assert!(approx_eq(sanitize_sample(0.25), 0.25, 1.0e-7));

    assert_eq!(sanitize_gain_linear(f32::NAN, 4.0), 1.0);
    assert_eq!(sanitize_gain_linear(f32::INFINITY, 4.0), 1.0);
    assert_eq!(sanitize_gain_linear(-0.5, 4.0), 0.0);
    assert_eq!(sanitize_gain_linear(1.0e-40, 4.0), 0.0);
    assert!(approx_eq(sanitize_gain_linear(6.0, 2.0), 2.0, 1.0e-7));

    assert_eq!(db_to_linear(f32::NAN), 0.0);
    assert_eq!(db_to_linear(f32::NEG_INFINITY), 0.0);
    assert_eq!(db_to_linear(MIN_DB), 0.0);
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1.0e-6));
    assert!(approx_eq(db_to_linear(-6.0206), 0.5, 1.0e-3));

    assert_eq!(linear_to_db(f32::NAN), MIN_DB);
    assert_eq!(linear_to_db(0.0), MIN_DB);
    assert_eq!(linear_to_db(1.0e-40), MIN_DB);
    assert!(approx_eq(linear_to_db(1.0), 0.0, 1.0e-5));
}

#[test]
fn vca_matrix_validation() {
    assert_eq!(
        VcaGroupMatrix::new(0).err(),
        Some(BusVcaDuckingError::InvalidChannelCount)
    );
    assert_eq!(
        VcaGroupMatrix::new(MAX_CHANNELS + 1).err(),
        Some(BusVcaDuckingError::InvalidChannelCount)
    );
    let mut m = VcaGroupMatrix::new(4).ok();
    assert!(m.is_some());
    if let Some(ref mut matrix) = m {
        assert_eq!(
            matrix.set_channel_fader_db(4, 0.0).err(),
            Some(BusVcaDuckingError::InvalidChannelIndex)
        );
        assert_eq!(
            matrix.set_vca_fader_db(MAX_VCA_GROUPS, 0.0).err(),
            Some(BusVcaDuckingError::InvalidVcaGroupIndex)
        );
        assert_eq!(
            matrix.set_vca_fader_db(0, f32::NAN).err(),
            Some(BusVcaDuckingError::InvalidGainDb)
        );
        assert_eq!(
            matrix.apply_vca_delta_db(0, f32::INFINITY).err(),
            Some(BusVcaDuckingError::InvalidGainDb)
        );
    }
}

#[test]
fn vca_gain_linkage_and_relative_offsets() {
    let Ok(mut matrix) = VcaGroupMatrix::new(4) else {
        assert!(false);
        return;
    };
    assert!(matrix.set_channel_fader_db(0, -3.0).is_ok());
    assert!(matrix.set_channel_fader_db(1, -9.0).is_ok());
    assert!(matrix.assign_channel_to_vca(0, Some(0)).is_ok());
    assert!(matrix.assign_channel_to_vca(1, Some(0)).is_ok());
    assert!(matrix.set_channel_relative_offset_db(1, 1.5).is_ok());

    assert!(matrix.set_vca_fader_db(0, -6.0).is_ok());
    assert!(matrix.set_vca_trim_offset_db(0, 1.0).is_ok());

    let Ok(s0) = matrix.snapshot(0) else {
        assert!(false);
        return;
    };
    let Ok(s1) = matrix.snapshot(1) else {
        assert!(false);
        return;
    };
    assert!(approx_eq(s0.effective_gain_db, -8.0, 1.0e-5));
    assert!(approx_eq(s1.effective_gain_db, -12.5, 1.0e-5));

    assert!(matrix.apply_vca_delta_db(0, -4.0).is_ok());
    let Ok(s0_after) = matrix.snapshot(0) else {
        assert!(false);
        return;
    };
    let Ok(s1_after) = matrix.snapshot(1) else {
        assert!(false);
        return;
    };
    assert!(approx_eq(
        s0_after.effective_gain_db - s1_after.effective_gain_db,
        4.5,
        1.0e-5
    ));

    assert!(matrix.set_vca_linked(0, false).is_ok());
    let Ok(s0_unlinked) = matrix.snapshot(0) else {
        assert!(false);
        return;
    };
    assert!(approx_eq(s0_unlinked.effective_gain_db, -3.0, 1.0e-5));

    assert!(matrix.set_vca_linked(0, true).is_ok());
    assert!(matrix.coalesce_vca_to_channel(0).is_ok());
    let Ok(ch0) = matrix.channel_state(0) else {
        assert!(false);
        return;
    };
    assert_eq!(ch0.vca_group, None);
    assert!(approx_eq(ch0.relative_offset_db, 0.0, 1.0e-6));
    assert!(approx_eq(ch0.fader_db, -12.0, 1.0e-5));
}

#[test]
fn vca_bind_preserving_level_and_floor_silence() {
    let Ok(mut matrix) = VcaGroupMatrix::new(2) else {
        assert!(false);
        return;
    };
    assert!(matrix.set_vca_fader_db(1, -6.0).is_ok());
    assert!(matrix.set_channel_fader_db(0, -2.0).is_ok());
    assert!(matrix.bind_channel_preserving_level(0, 1).is_ok());
    let Ok(s0) = matrix.snapshot(0) else {
        assert!(false);
        return;
    };
    assert!(approx_eq(s0.effective_gain_db, -2.0, 1.0e-5));

    assert!(matrix.set_vca_fader_db(1, MIN_DB).is_ok());
    let Ok(s0_floor) = matrix.snapshot(0) else {
        assert!(false);
        return;
    };
    assert_eq!(s0_floor.effective_gain_db, MIN_DB);
    assert_eq!(s0_floor.effective_gain_linear, 0.0);
}

#[test]
fn solo_mute_solo_safe_truth_table_mute_overrides_solo() {
    let Ok(mut matrix) = VcaGroupMatrix::new(4) else {
        assert!(false);
        return;
    };
    matrix.set_priority(SoloMutePriority::MuteOverridesSolo);

    assert!(matrix.set_channel_solo(0, true).is_ok());
    assert!(matrix.set_channel_mute(0, true).is_ok());
    assert!(matrix.set_channel_solo_safe(1, true).is_ok());
    assert!(matrix.set_channel_solo_safe(2, true).is_ok());
    assert!(matrix.set_channel_mute(2, true).is_ok());

    let snaps = matrix.snapshots();
    assert!(!snaps[0].audible);
    assert!(!snaps[0].muted_by_solo);
    assert_eq!(snaps[0].reason, MuteReason::ExplicitMute);

    assert!(snaps[1].audible);
    assert!(!snaps[1].muted_by_solo);
    assert_eq!(snaps[1].reason, MuteReason::Audible);

    assert!(!snaps[2].audible);
    assert!(!snaps[2].muted_by_solo);
    assert_eq!(snaps[2].reason, MuteReason::ExplicitMute);

    assert!(!snaps[3].audible);
    assert!(snaps[3].muted_by_solo);
    assert_eq!(snaps[3].reason, MuteReason::MutedByOtherSolo);
}

#[test]
fn solo_mute_solo_safe_truth_table_solo_overrides_mute() {
    let Ok(mut matrix) = VcaGroupMatrix::new(3) else {
        assert!(false);
        return;
    };
    matrix.set_priority(SoloMutePriority::SoloOverridesMute);

    assert!(matrix.set_channel_solo(0, true).is_ok());
    assert!(matrix.set_channel_mute(0, true).is_ok());
    assert!(matrix.assign_channel_to_vca(1, Some(0)).is_ok());
    assert!(matrix.set_vca_mute(0, true).is_ok());
    assert!(matrix.set_channel_solo_safe(1, true).is_ok());
    assert!(matrix.set_channel_solo_safe(2, true).is_ok());

    let snaps = matrix.snapshots();
    assert!(snaps[0].audible);
    assert_eq!(snaps[0].reason, MuteReason::Audible);

    assert!(!snaps[1].audible);
    assert_eq!(snaps[1].reason, MuteReason::VcaGroupMute);

    assert!(snaps[2].audible);
    assert_eq!(snaps[2].reason, MuteReason::Audible);

    assert!(matrix.set_vca_solo(0, true).is_ok());
    let Ok(s1_group_solo) = matrix.snapshot(1) else {
        assert!(false);
        return;
    };
    assert!(s1_group_solo.audible);
    assert_eq!(s1_group_solo.reason, MuteReason::Audible);

    matrix.clear_all_solos();
    assert!(!matrix.any_solo_active());
    let Ok(s1_after_clear) = matrix.snapshot(1) else {
        assert!(false);
        return;
    };
    assert!(!s1_after_clear.audible);
    assert_eq!(s1_after_clear.reason, MuteReason::VcaGroupMute);
    matrix.clear_all_mutes();
    let Ok(s1_unmuted) = matrix.snapshot(1) else {
        assert!(false);
        return;
    };
    assert!(s1_unmuted.audible);
}

#[test]
fn apply_channel_stereo_sanitizes_and_scales() {
    let Ok(mut matrix) = VcaGroupMatrix::new(2) else {
        assert!(false);
        return;
    };
    assert!(matrix.set_channel_fader_db(0, -6.0206).is_ok());
    let mut left = [1.0, f32::NAN, f32::INFINITY, 1.0e-40];
    let mut right = [-1.0, 0.5, f32::NEG_INFINITY, 0.0];
    let Ok(snap) = matrix.apply_channel_stereo(0, &mut left, &mut right) else {
        assert!(false);
        return;
    };
    assert!(snap.audible);
    assert!(approx_eq(left[0], 0.5, 1.0e-3));
    assert_eq!(left[1], 0.0);
    assert_eq!(left[2], 0.0);
    assert_eq!(left[3], 0.0);
    assert!(approx_eq(right[0], -0.5, 1.0e-3));
    assert!(approx_eq(right[1], 0.25, 1.0e-3));
    assert_eq!(right[2], 0.0);
    assert_eq!(right[3], 0.0);
}

#[test]
fn ducking_config_validation() {
    let mut cfg = DuckingConfig::default();
    assert!(cfg.validate().is_ok());
    cfg.sample_rate_hz = 0.0;
    assert_eq!(
        cfg.validate().err(),
        Some(BusVcaDuckingError::InvalidSampleRate)
    );

    let mut cfg = DuckingConfig::default();
    cfg.lookahead_samples = MAX_LOOKAHEAD_SAMPLES + 1;
    assert_eq!(
        cfg.validate().err(),
        Some(BusVcaDuckingError::InvalidLookaheadSamples)
    );

    let mut cfg = DuckingConfig::default();
    cfg.rms_window_samples = 0;
    assert_eq!(
        cfg.validate().err(),
        Some(BusVcaDuckingError::InvalidWindowSamples)
    );

    let mut cfg = DuckingConfig::default();
    cfg.ratio = 0.5;
    assert_eq!(cfg.validate().err(), Some(BusVcaDuckingError::InvalidRatio));

    let mut cfg = DuckingConfig::default();
    cfg.mix = 1.5;
    assert_eq!(cfg.validate().err(), Some(BusVcaDuckingError::InvalidMix));
}

#[test]
fn gain_reduction_curve_hard_and_soft_knee() {
    assert_eq!(compute_gain_reduction_db(-30.0, -20.0, 4.0, 0.0, 18.0), 0.0);
    assert!(approx_eq(
        compute_gain_reduction_db(-8.0, -20.0, 4.0, 0.0, 18.0),
        9.0,
        1.0e-5
    ));
    assert!(approx_eq(
        compute_gain_reduction_db(20.0, -20.0, 4.0, 0.0, 12.0),
        12.0,
        1.0e-5
    ));

    let at_threshold = compute_gain_reduction_db(-20.0, -20.0, 4.0, 8.0, 18.0);
    assert!(at_threshold > 0.0 && at_threshold < 3.0);
    assert!(approx_eq(at_threshold, 0.75, 1.0e-5));
    assert_eq!(
        compute_gain_reduction_db(f32::NAN, -20.0, 4.0, 8.0, 18.0),
        0.0
    );
}

#[test]
fn sidechain_ducker_lookahead_and_peak_reduction() {
    let cfg = DuckingConfig {
        sample_rate_hz: 48_000.0,
        detector_mode: DetectorMode::Peak,
        threshold_db: -20.0,
        ratio: 5.0,
        knee_db: 0.0,
        max_reduction_db: 16.0,
        attack_ms: 0.0,
        release_ms: 10.0,
        hold_ms: 0.0,
        lookahead_samples: 8,
        rms_window_samples: 16,
        mix: 1.0,
    };
    let Ok(mut ducker) = SidechainDucker::new(cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(ducker.latency_samples(), 8);

    let mut left = [1.0_f32; 32];
    let mut right = [1.0_f32; 32];
    let sc = [1.0_f32; 32];
    let mut gr = [0.0_f32; 32];
    assert!(
        ducker
            .process_stereo_block(&mut left, &mut right, &sc, Some(&mut gr))
            .is_ok()
    );

    for i in 0..8 {
        assert_eq!(left[i], 0.0);
        assert_eq!(right[i], 0.0);
    }
    assert!(gr[0] > 15.0);
    assert!(left[8] < 0.2 && left[8] > 0.0);
    assert!(approx_eq(left[8], right[8], 1.0e-6));
}

#[test]
fn sidechain_ducker_rms_and_nan_inf_stability() {
    let cfg = DuckingConfig {
        sample_rate_hz: 48_000.0,
        detector_mode: DetectorMode::Rms,
        threshold_db: -18.0,
        ratio: 4.0,
        knee_db: 6.0,
        max_reduction_db: 12.0,
        attack_ms: 2.0,
        release_ms: 50.0,
        hold_ms: 5.0,
        lookahead_samples: 16,
        rms_window_samples: 32,
        mix: 1.0,
    };
    let Ok(mut ducker) = SidechainDucker::new(cfg) else {
        assert!(false);
        return;
    };

    let mut audio = [0.5_f32; 128];
    let mut sc = [0.8_f32; 128];
    audio[10] = f32::NAN;
    audio[11] = f32::INFINITY;
    sc[20] = f32::NAN;
    sc[21] = f32::NEG_INFINITY;
    sc[22] = 1.0e-42;

    let mut gr = [0.0_f32; 128];
    assert!(
        ducker
            .process_mono_block(&mut audio, &sc, Some(&mut gr))
            .is_ok()
    );
    for i in 0..128 {
        assert!(audio[i].is_finite());
        assert!(gr[i].is_finite());
        assert!(gr[i] >= 0.0 && gr[i] <= 12.0 + 1.0e-5);
    }
    let tel = ducker.telemetry();
    assert!(tel.max_gain_reduction_db > 0.5);
    ducker.reset();
    assert_eq!(ducker.telemetry().gain_reduction_db, 0.0);
    assert_eq!(ducker.telemetry().max_gain_reduction_db, 0.0);
}

#[test]
fn sidechain_ducker_hold_and_release_monotonic() {
    let cfg = DuckingConfig {
        sample_rate_hz: 10_000.0,
        detector_mode: DetectorMode::Peak,
        threshold_db: -20.0,
        ratio: 4.0,
        knee_db: 0.0,
        max_reduction_db: 18.0,
        attack_ms: 0.0,
        release_ms: 20.0,
        hold_ms: 1.0,
        lookahead_samples: 0,
        rms_window_samples: 8,
        mix: 1.0,
    };
    let Ok(mut ducker) = SidechainDucker::new(cfg) else {
        assert!(false);
        return;
    };

    let _ = ducker.process_sample(1.0, 1.0, 1.0);
    let peak_gr = ducker.telemetry().gain_reduction_db;
    assert!(peak_gr > 10.0);

    for _ in 0..10 {
        let _ = ducker.process_sample(1.0, 1.0, 0.0);
        assert!(approx_eq(
            ducker.telemetry().gain_reduction_db,
            peak_gr,
            1.0e-5
        ));
    }

    let mut prev = peak_gr;
    for _ in 0..50 {
        let _ = ducker.process_sample(1.0, 1.0, 0.0);
        let cur = ducker.telemetry().gain_reduction_db;
        assert!(cur <= prev + 1.0e-6);
        prev = cur;
    }
    assert!(prev < peak_gr);
}

#[test]
fn integrated_kernel_runs_end_to_end() {
    let cfg = DuckingConfig {
        lookahead_samples: 4,
        rms_window_samples: 8,
        attack_ms: 1.0,
        release_ms: 30.0,
        ..DuckingConfig::default()
    };
    let Ok(mut kernel) = BusVcaDuckingKernel::new(4, cfg) else {
        assert!(false);
        return;
    };
    assert!(kernel.vca_matrix.assign_channel_to_vca(0, Some(0)).is_ok());
    assert!(kernel.vca_matrix.set_vca_fader_db(0, -6.0206).is_ok());

    let mut ch_l = [0.8_f32; 64];
    let mut ch_r = [0.8_f32; 64];
    let Ok(snap) = kernel.apply_channel_gain_block(0, &mut ch_l, &mut ch_r) else {
        assert!(false);
        return;
    };
    assert!(snap.audible);
    assert!(approx_eq(ch_l[0], 0.4, 1.0e-3));

    let sc = [0.9_f32; 64];
    let Ok(tel) = kernel.process_ducked_bus_block(&mut ch_l, &mut ch_r, &sc, None) else {
        assert!(false);
        return;
    };
    assert!(tel.gain_reduction_db > 0.0);
    assert!(tel.gain_linear < 1.0);
    assert!(ch_l[63].is_finite());
}
