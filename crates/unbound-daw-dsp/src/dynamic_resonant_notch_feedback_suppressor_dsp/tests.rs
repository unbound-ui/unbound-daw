use super::*;
use core::fmt::Write;

struct StackTextBuf {
    bytes: [u8; 256],
    len: usize,
}

impl StackTextBuf {
    fn new() -> Self {
        Self {
            bytes: [0u8; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.bytes[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl Write for StackTextBuf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let src = s.as_bytes();
        let avail = self.bytes.len().saturating_sub(self.len);
        let copy_len = if src.len() < avail { src.len() } else { avail };
        let mut i = 0usize;
        while i < copy_len {
            self.bytes[self.len + i] = src[i];
            i += 1;
        }
        self.len += copy_len;
        Ok(())
    }
}

fn has_cjk_char(text: &str) -> bool {
    for ch in text.chars() {
        let code = ch as u32;
        if (0x4E00..=0x9FFF).contains(&code) {
            return true;
        }
    }
    false
}

fn make_sine_sample(freq_hz: f64, sample_rate_hz: f64, sample_idx: usize, amp: f64) -> f64 {
    let phase = core::f64::consts::TAU * freq_hz * (sample_idx as f64) / sample_rate_hz;
    amp * sin_cos_f64(phase).0
}

fn compute_rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0f64;
    let mut i = 0usize;
    while i < samples.len() {
        acc += samples[i] * samples[i];
        i += 1;
    }
    sqrt_f64(acc / (samples.len() as f64))
}

fn lcg_next_unit(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    let top = ((*state >> 33) as u32) as f64;
    (top / 2_147_483_648.0) - 1.0
}

#[test]
fn test_core_math_accuracy() {
    assert!((sqrt_f64(0.0) - 0.0).abs() < 1.0e-12);
    assert!((sqrt_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1.0e-12);
    assert!((sqrt_f64(144.0) - 12.0).abs() < 1.0e-12);

    let (s0, c0) = sin_cos_f64(0.0);
    assert!(s0.abs() < 1.0e-12);
    assert!((c0 - 1.0).abs() < 1.0e-12);

    let (s_half, c_half) = sin_cos_f64(core::f64::consts::FRAC_PI_2);
    assert!((s_half - 1.0).abs() < 1.0e-11);
    assert!(c_half.abs() < 1.0e-11);

    let (s_pi, c_pi) = sin_cos_f64(core::f64::consts::PI);
    assert!(s_pi.abs() < 1.0e-11);
    assert!((c_pi + 1.0).abs() < 1.0e-11);

    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((exp_f64(1.0) - core::f64::consts::E).abs() < 1.0e-11);
    assert!((ln_f64(core::f64::consts::E) - 1.0).abs() < 1.0e-11);
    assert!((log10_f64(1000.0) - 3.0).abs() < 1.0e-10);
    assert!((pow10_f64(2.0) - 100.0).abs() < 1.0e-9);

    assert!((db_to_linear(-6.020_599_9) - 0.5).abs() < 1.0e-4);
    assert!((linear_to_db(0.5) + 6.020_599_9).abs() < 1.0e-3);
    assert!((freq_distance_cents(440.0, 880.0) - 1200.0).abs() < 1.0e-6);
    assert_eq!(max_notch_slots(), 16);
    assert_eq!(detector_band_count(), 48);
    assert_eq!(goertzel_block_size(), 128);
    assert_eq!(autocorr_window_len(), 128);
}

#[test]
fn test_config_validation_and_chinese_error_messages() {
    let all_errors = [
        SuppressorError::InvalidSampleRate,
        SuppressorError::InvalidFrequencyRange,
        SuppressorError::InvalidSlotBudget,
        SuppressorError::InvalidNotchQ,
        SuppressorError::InvalidMaxAttenuationDb,
        SuppressorError::InvalidEnvelopeTime,
        SuppressorError::InvalidThresholdDb,
        SuppressorError::InvalidHarmonicGuard,
        SuppressorError::SlotIndexOutOfBounds,
        SuppressorError::SlotFrequencyOutOfRange,
        SuppressorError::SlotLockedByFixedMode,
        SuppressorError::NoAvailableSlot,
        SuppressorError::InvalidBufferLength,
    ];
    let mut idx = 0usize;
    while idx < all_errors.len() {
        let mut buf = StackTextBuf::new();
        let res = write!(&mut buf, "{}", all_errors[idx]);
        assert!(res.is_ok());
        assert!(!buf.as_str().is_empty());
        assert!(has_cjk_char(buf.as_str()));
        idx += 1;
    }

    let mut bad_sr = FeedbackSuppressorConfig::default();
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        DynamicResonantNotchSuppressor::new(bad_sr),
        Err(SuppressorError::InvalidSampleRate)
    );

    let mut bad_range = FeedbackSuppressorConfig::default();
    bad_range.min_freq_hz = 5_000.0;
    bad_range.max_freq_hz = 2_000.0;
    assert_eq!(
        DynamicResonantNotchSuppressor::new(bad_range),
        Err(SuppressorError::InvalidFrequencyRange)
    );

    let mut bad_slots = FeedbackSuppressorConfig::default();
    bad_slots.fixed_slot_count = 10;
    bad_slots.live_slot_count = 10;
    assert_eq!(
        DynamicResonantNotchSuppressor::new(bad_slots),
        Err(SuppressorError::InvalidSlotBudget)
    );

    let mut bad_q = FeedbackSuppressorConfig::default();
    bad_q.notch_q = 0.2;
    assert_eq!(
        DynamicResonantNotchSuppressor::new(bad_q),
        Err(SuppressorError::InvalidNotchQ)
    );

    let mut bad_env = FeedbackSuppressorConfig::default();
    bad_env.envelope.attack_ms = -5.0;
    assert_eq!(
        DynamicResonantNotchSuppressor::new(bad_env),
        Err(SuppressorError::InvalidEnvelopeTime)
    );

    let mut bad_depth = FeedbackSuppressorConfig::default();
    bad_depth.envelope.max_attenuation_db = 90.0;
    assert_eq!(
        DynamicResonantNotchSuppressor::new(bad_depth),
        Err(SuppressorError::InvalidMaxAttenuationDb)
    );

    let mut bad_thr = FeedbackSuppressorConfig::default();
    bad_thr.peak_to_median_threshold_db = 1.0;
    assert_eq!(
        DynamicResonantNotchSuppressor::new(bad_thr),
        Err(SuppressorError::InvalidThresholdDb)
    );

    let mut bad_guard = FeedbackSuppressorConfig::default();
    bad_guard.harmonic_guard.min_matching_harmonics = 0;
    assert_eq!(
        DynamicResonantNotchSuppressor::new(bad_guard),
        Err(SuppressorError::InvalidHarmonicGuard)
    );
}

#[test]
fn test_biquad_peaking_cut_frequency_response() {
    let sr = 48_000.0;
    let mut biquad = NotchBiquadCore::identity();
    biquad.update_peaking_cut(sr, 1_000.0, 24.0, 24.0);

    let center_db = linear_to_db(biquad.magnitude_response_linear(sr, 1_000.0));
    let low_db = linear_to_db(biquad.magnitude_response_linear(sr, 200.0));
    let high_db = linear_to_db(biquad.magnitude_response_linear(sr, 5_000.0));

    assert!(center_db < -22.5 && center_db > -25.5);
    assert!(low_db.abs() < 0.25);
    assert!(high_db.abs() < 0.25);

    biquad.update_peaking_cut(sr, 1_000.0, 24.0, 0.0);
    let flat_db = linear_to_db(biquad.magnitude_response_linear(sr, 1_000.0));
    assert!(flat_db.abs() < 1.0e-6);
}

#[test]
fn test_single_frequency_howling_detection_and_suppression() {
    let mut cfg = FeedbackSuppressorConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.notch_q = 18.0;
    cfg.envelope.attack_ms = 8.0;
    cfg.envelope.step_attenuation_db = 8.0;
    cfg.envelope.max_attenuation_db = 24.0;
    let Ok(mut suppressor) = DynamicResonantNotchSuppressor::new(cfg) else {
        assert!(false);
        return;
    };

    let howl_freq = 1_500.0;
    let mut tail_out = [0.0f64; 512];
    let mut tail_in = [0.0f64; 512];
    let total_samples = 9_600usize;
    let mut n = 0usize;
    while n < total_samples {
        let x = make_sine_sample(howl_freq, cfg.sample_rate_hz, n, 0.8);
        let y = suppressor.process_sample_mono(x);
        if n >= total_samples - 512 {
            let k = n - (total_samples - 512);
            tail_in[k] = x;
            tail_out[k] = y;
        }
        n += 1;
    }

    let in_rms = compute_rms(&tail_in);
    let out_rms = compute_rms(&tail_out);
    let reduction_db = linear_to_db(in_rms / out_rms);

    assert!(suppressor.telemetry().feedback_detections >= 1);
    assert!(suppressor.live_active_count() >= 1);
    assert!(reduction_db > 10.0);

    let mut found_near_howl = false;
    let mut slot_idx = 0usize;
    while slot_idx < cfg.total_slots() {
        if let Ok(snap) = suppressor.slot_snapshot(slot_idx) {
            if snap.active && freq_distance_cents(snap.center_freq_hz, howl_freq) < 120.0 {
                found_near_howl = true;
                assert!(snap.current_attenuation_db > 10.0);
            }
        }
        slot_idx += 1;
    }
    assert!(found_near_howl);
}

#[test]
fn test_harmonic_guard_protects_musical_tone() {
    let mut cfg = FeedbackSuppressorConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.harmonic_guard.enabled = true;
    cfg.harmonic_guard.harmonic_ratio_threshold = 0.16;
    cfg.harmonic_guard.min_matching_harmonics = 2;
    let Ok(mut suppressor) = DynamicResonantNotchSuppressor::new(cfg) else {
        assert!(false);
        return;
    };

    let f0 = 440.0;
    let mut n = 0usize;
    while n < 4_096 {
        let s1 = make_sine_sample(f0, cfg.sample_rate_hz, n, 0.50);
        let s2 = make_sine_sample(f0 * 2.0, cfg.sample_rate_hz, n, 0.30);
        let s3 = make_sine_sample(f0 * 3.0, cfg.sample_rate_hz, n, 0.22);
        let s4 = make_sine_sample(f0 * 4.0, cfg.sample_rate_hz, n, 0.16);
        let _ = suppressor.process_sample_mono(s1 + s2 + s3 + s4);
        n += 1;
    }

    let tel = suppressor.telemetry();
    assert!(tel.harmonic_guard_rejections >= 1);
    assert!(tel.last_verdict.is_musical_protected);
    assert!(tel.last_verdict.matched_harmonics >= 2);
    assert_eq!(suppressor.active_slot_count(), 0);
}

#[test]
fn test_broadband_noise_does_not_false_trigger() {
    let cfg = FeedbackSuppressorConfig::default();
    let Ok(mut suppressor) = DynamicResonantNotchSuppressor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut rng_state = 0x9E37_79B9_7F4A_7C15u64;
    let mut n = 0usize;
    while n < 6_144 {
        let noise = 0.35 * lcg_next_unit(&mut rng_state);
        let out = suppressor.process_sample_mono(noise);
        assert!(out.is_finite());
        n += 1;
    }

    assert_eq!(suppressor.active_slot_count(), 0);
    assert_eq!(suppressor.telemetry().feedback_detections, 0);
}

#[test]
fn test_fixed_and_live_dual_mode_slot_allocation_and_eviction() {
    let mut cfg = FeedbackSuppressorConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.fixed_slot_count = 2;
    cfg.live_slot_count = 2;
    cfg.confirmation_frames = 2;
    cfg.envelope.hold_ms = 2_000.0;
    cfg.envelope.release_ms = 2_000.0;
    let Ok(mut suppressor) = DynamicResonantNotchSuppressor::new(cfg) else {
        assert!(false);
        return;
    };

    assert!(suppressor.lock_fixed_slot(0, 320.0, 20.0, 18.0).is_ok());
    assert!(suppressor.lock_fixed_slot(1, 640.0, 20.0, 15.0).is_ok());
    assert_eq!(suppressor.fixed_active_count(), 2);

    let live_freqs = [1_200.0, 2_400.0, 4_200.0];
    let mut f_idx = 0usize;
    let mut sample_clock = 0usize;
    while f_idx < live_freqs.len() {
        let freq = live_freqs[f_idx];
        let mut k = 0usize;
        while k < 2_560 {
            let x = make_sine_sample(freq, cfg.sample_rate_hz, sample_clock, 0.75);
            let _ = suppressor.process_sample_mono(x);
            sample_clock += 1;
            k += 1;
        }
        f_idx += 1;
    }

    assert_eq!(suppressor.fixed_active_count(), 2);
    assert_eq!(suppressor.live_active_count(), 2);
    assert!(suppressor.telemetry().live_slot_reassignments >= 1);

    let Ok(fixed0) = suppressor.slot_snapshot(0) else {
        assert!(false);
        return;
    };
    let Ok(fixed1) = suppressor.slot_snapshot(1) else {
        assert!(false);
        return;
    };
    assert_eq!(fixed0.mode, SlotAllocationMode::Fixed);
    assert!((fixed0.center_freq_hz - 320.0).abs() < 1.0e-6);
    assert!((fixed1.center_freq_hz - 640.0).abs() < 1.0e-6);

    suppressor.reset_live_slots();
    assert_eq!(suppressor.fixed_active_count(), 2);
    assert_eq!(suppressor.live_active_count(), 0);
}

#[test]
fn test_dynamic_envelope_attack_hold_release_lifecycle() {
    let mut cfg = FeedbackSuppressorConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.fixed_slot_count = 1;
    cfg.live_slot_count = 2;
    cfg.envelope.attack_ms = 6.0;
    cfg.envelope.hold_ms = 40.0;
    cfg.envelope.release_ms = 45.0;
    cfg.envelope.step_attenuation_db = 12.0;
    cfg.envelope.max_attenuation_db = 24.0;
    let Ok(mut suppressor) = DynamicResonantNotchSuppressor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut n = 0usize;
    while n < 2_560 {
        let x = make_sine_sample(2_000.0, cfg.sample_rate_hz, n, 0.8);
        let _ = suppressor.process_sample_mono(x);
        n += 1;
    }

    let Ok(after_attack) = suppressor.slot_snapshot(1) else {
        assert!(false);
        return;
    };
    assert!(after_attack.active);
    let peak_depth = after_attack.current_attenuation_db;
    assert!(peak_depth > 8.0);

    let mut s = 0usize;
    while s < 1_024 {
        let _ = suppressor.process_sample_mono(0.0);
        s += 1;
    }
    let Ok(during_hold) = suppressor.slot_snapshot(1) else {
        assert!(false);
        return;
    };
    assert!(during_hold.active);
    assert!(during_hold.current_attenuation_db >= peak_depth * 0.85);

    let mut r = 0usize;
    while r < 24_000 {
        let _ = suppressor.process_sample_mono(0.0);
        r += 1;
    }
    let Ok(after_release) = suppressor.slot_snapshot(1) else {
        assert!(false);
        return;
    };
    assert!(!after_release.active);
    assert_eq!(after_release.state, SlotLifecycleState::Inactive);
    assert_eq!(suppressor.live_active_count(), 0);
}

#[test]
fn test_stereo_linked_processing_bypass_and_promotion() {
    let mut cfg = FeedbackSuppressorConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.fixed_slot_count = 2;
    cfg.live_slot_count = 2;
    let Ok(mut suppressor) = DynamicResonantNotchSuppressor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut bad_l = [0.0f64; 16];
    let mut bad_r = [0.0f64; 8];
    assert_eq!(
        suppressor.process_block_stereo(&mut bad_l, &mut bad_r),
        Err(SuppressorError::InvalidBufferLength)
    );

    suppressor.set_bypass(true);
    let (bl, br) = suppressor.process_sample_stereo(0.42, -0.37);
    assert!((bl - 0.42).abs() < 1.0e-12);
    assert!((br + 0.37).abs() < 1.0e-12);
    suppressor.set_bypass(false);

    let (nl, nr) = suppressor.process_sample_stereo(f64::NAN, f64::INFINITY);
    assert!(nl.is_finite());
    assert!(nr.is_finite());

    let mut left = [0.0f64; 512];
    let mut right = [0.0f64; 512];
    let mut block_idx = 0usize;
    while block_idx < 8 {
        let mut i = 0usize;
        while i < 512 {
            let sample_idx = block_idx * 512 + i;
            let s = make_sine_sample(1_800.0, cfg.sample_rate_hz, sample_idx, 0.7);
            left[i] = s;
            right[i] = s * 0.9;
            i += 1;
        }
        assert!(
            suppressor
                .process_block_stereo(&mut left, &mut right)
                .is_ok()
        );
        block_idx += 1;
    }

    assert!(suppressor.live_active_count() >= 1);
    assert!(suppressor.promote_live_slot_to_fixed(2).is_ok());
    let Ok(promoted) = suppressor.slot_snapshot(2) else {
        assert!(false);
        return;
    };
    assert_eq!(promoted.mode, SlotAllocationMode::Fixed);
    assert_eq!(promoted.state, SlotLifecycleState::Locked);

    let combined_at_notch = suppressor.combined_magnitude_db(promoted.center_freq_hz);
    assert!(combined_at_notch < -5.0);

    assert!(suppressor.release_slot(2).is_ok());
    assert_eq!(
        suppressor.slot_snapshot(99),
        Err(SuppressorError::SlotIndexOutOfBounds)
    );
}

#[test]
fn test_sensitivity_modes_and_autocorrelation_purity() {
    assert!(
        DetectorSensitivity::Conservative.threshold_offset_db()
            > DetectorSensitivity::Balanced.threshold_offset_db()
    );
    assert!(
        DetectorSensitivity::Aggressive.threshold_offset_db()
            < DetectorSensitivity::Balanced.threshold_offset_db()
    );

    let sr = 48_000.0;
    let f_sine = 1_000.0;
    let mut sine_win = [0.0f64; 128];
    let mut i = 0usize;
    while i < 128 {
        sine_win[i] = make_sine_sample(f_sine, sr, i, 1.0);
        i += 1;
    }
    let full_corr = normalized_autocorrelation_at_lag(&sine_win, 48);
    let half_corr = normalized_autocorrelation_at_lag(&sine_win, 24);
    assert!(full_corr > 0.98);
    assert!(half_corr < -0.98);

    let p_target = goertzel_slice_power(&sine_win, 1_000.0, sr);
    let p_off = goertzel_slice_power(&sine_win, 2_500.0, sr);
    assert!(p_target > p_off * 100.0);

    let mut cfg = FeedbackSuppressorConfig::default();
    cfg.auto_assign_fixed_slots = true;
    cfg.fixed_slot_count = 2;
    cfg.live_slot_count = 2;
    let Ok(mut suppressor) = DynamicResonantNotchSuppressor::new(cfg) else {
        assert!(false);
        return;
    };
    suppressor.set_sensitivity(DetectorSensitivity::Aggressive);
    suppressor.set_auto_assign_fixed_slots(true);

    let mut n = 0usize;
    while n < 2_560 {
        let x = make_sine_sample(2_200.0, sr, n, 0.7);
        let _ = suppressor.process_sample_mono(x);
        n += 1;
    }
    assert!(suppressor.fixed_active_count() >= 1);
    suppressor.reset_all_slots();
    assert_eq!(suppressor.active_slot_count(), 0);
}
