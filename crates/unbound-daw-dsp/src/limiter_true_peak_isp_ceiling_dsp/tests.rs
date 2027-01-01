use core::fmt::Write;

use super::{
    FixedAudioDelayLine, PolyphaseFir4x, StereoLinkMode, StereoTruePeakMeter4x,
    TruePeakCeilingLimiter, TruePeakLimiterConfig, TruePeakLimiterError, db_to_linear,
    dbtp_to_linear, detector_group_delay_samples, linear_to_dbtp, max_lookahead_samples,
    oversampling_factor, polyphase_fir_phase_coeffs, polyphase_taps_per_phase, silence_floor_dbtp,
};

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
        let remaining = self.bytes.len().saturating_sub(self.len);
        let copy_len = if src.len() < remaining {
            src.len()
        } else {
            remaining
        };
        let mut idx = 0usize;
        while idx < copy_len {
            self.bytes[self.len + idx] = src[idx];
            idx += 1;
        }
        self.len += copy_len;
        Ok(())
    }
}

#[test]
fn polyphase_fir_unity_dc_gain_and_symmetry() {
    assert_eq!(oversampling_factor(), 4);
    assert_eq!(polyphase_taps_per_phase(), 12);
    assert_eq!(detector_group_delay_samples(), 5);

    let mut phase = 0usize;
    while phase < oversampling_factor() {
        let coeffs = match polyphase_fir_phase_coeffs(phase) {
            Some(c) => c,
            None => {
                assert!(false);
                return;
            }
        };
        let mut sum = 0.0;
        let mut tap = 0usize;
        while tap < polyphase_taps_per_phase() {
            sum += coeffs[tap];
            tap += 1;
        }
        assert!((sum - 1.0).abs() < 1.0e-12);
        phase += 1;
    }
    assert!(polyphase_fir_phase_coeffs(4).is_none());

    let mut fir = PolyphaseFir4x::new();
    let dc = 0.75_f32;
    let mut sub = [0.0; 4];
    let mut step = 0usize;
    while step < 24 {
        sub = fir.process_sample(dc);
        step += 1;
    }
    let mut idx = 0usize;
    while idx < 4 {
        assert!((sub[idx] - (dc as f64)).abs() < 1.0e-6);
        idx += 1;
    }
}

#[test]
fn true_peak_4x_detects_inter_sample_peak_around_plus_3_dbtp() {
    let mut meter = StereoTruePeakMeter4x::new();
    let pattern: [f32; 4] = [1.0, 1.0, -1.0, -1.0];
    let mut steady_peak_lin = 0.0;
    let mut step = 0usize;
    while step < 80 {
        let sample = pattern[step % 4];
        let (tp_l, tp_r) = meter.process_frame(sample, sample);
        if step >= 16 {
            if tp_l > steady_peak_lin {
                steady_peak_lin = tp_l;
            }
            if tp_r > steady_peak_lin {
                steady_peak_lin = tp_r;
            }
        }
        step += 1;
    }
    let steady_dbtp = linear_to_dbtp(steady_peak_lin);
    assert!(steady_peak_lin > 1.40 && steady_peak_lin < 1.43);
    assert!(steady_dbtp > 2.95 && steady_dbtp < 3.05);
    assert!(meter.isp_frames_detected() > 0);
}

#[test]
fn brickwall_limiter_enforces_ceiling_on_inter_sample_peaks() -> Result<(), TruePeakLimiterError> {
    let cfg = TruePeakLimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_dbtp: -1.0,
        input_gain_db: 6.0,
        lookahead_samples: 32,
        hold_ms: 2.0,
        release_ms: 60.0,
        stereo_link_mode: StereoLinkMode::LinkedMax,
        stereo_link_amount: 1.0,
        safety_margin_db: 0.1,
        enable_hard_safety_clip: true,
    };
    let mut limiter = TruePeakCeilingLimiter::new(cfg)?;
    let mut out_meter = StereoTruePeakMeter4x::new();
    let ceiling_lin = cfg.ceiling_linear();

    let pattern: [f32; 4] = [0.95, 0.95, -0.95, -0.95];
    let mut step = 0usize;
    while step < 320 {
        let sample = pattern[step % 4];
        let (out_l, out_r) = limiter.process_stereo_sample(sample, -sample);
        assert!(out_l.is_finite() && out_r.is_finite());
        assert!((out_l as f64).abs() <= ceiling_lin + 1.0e-5);
        assert!((out_r as f64).abs() <= ceiling_lin + 1.0e-5);
        let _ = out_meter.process_frame(out_l, out_r);
        step += 1;
    }

    assert!(out_meter.peak_hold_linked_dbtp() <= cfg.ceiling_dbtp + 0.05);
    let telemetry = limiter.telemetry();
    assert_eq!(telemetry.frames_processed, 320);
    assert!(telemetry.limiting_frames > 0);
    assert!(telemetry.max_gain_reduction_db > 5.0);
    Ok(())
}

#[test]
fn stereo_link_modes_preserve_or_decouple_channel_gains() -> Result<(), TruePeakLimiterError> {
    let base_cfg = TruePeakLimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_dbtp: -3.0,
        input_gain_db: 0.0,
        lookahead_samples: 16,
        hold_ms: 1.0,
        release_ms: 50.0,
        stereo_link_mode: StereoLinkMode::LinkedMax,
        stereo_link_amount: 1.0,
        safety_margin_db: 0.05,
        enable_hard_safety_clip: true,
    };
    let mut linked = TruePeakCeilingLimiter::new(base_cfg)?;

    let mut unlinked_cfg = base_cfg;
    unlinked_cfg.stereo_link_mode = StereoLinkMode::Unlinked;
    let mut unlinked = TruePeakCeilingLimiter::new(unlinked_cfg)?;

    let mut step = 0usize;
    while step < 120 {
        let _ = linked.process_stereo_sample(0.95, 0.20);
        let _ = unlinked.process_stereo_sample(0.95, 0.20);
        step += 1;
    }

    let linked_m = linked.last_metrics();
    assert!((linked_m.applied_gain_left - linked_m.applied_gain_right).abs() < 1.0e-12);
    assert!(linked_m.applied_gain_left < 0.85);

    let unlinked_m = unlinked.last_metrics();
    assert!(unlinked_m.applied_gain_left < 0.85);
    assert!((unlinked_m.applied_gain_right - 1.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn release_time_recovers_gain_monotonically_after_transient() -> Result<(), TruePeakLimiterError> {
    let fast_cfg = TruePeakLimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_dbtp: -6.0,
        input_gain_db: 0.0,
        lookahead_samples: 8,
        hold_ms: 0.0,
        release_ms: 10.0,
        stereo_link_mode: StereoLinkMode::LinkedMax,
        stereo_link_amount: 1.0,
        safety_margin_db: 0.0,
        enable_hard_safety_clip: true,
    };
    let mut slow_cfg = fast_cfg;
    slow_cfg.release_ms = 200.0;

    let mut fast_lim = TruePeakCeilingLimiter::new(fast_cfg)?;
    let mut slow_lim = TruePeakCeilingLimiter::new(slow_cfg)?;

    let mut step = 0usize;
    while step < 32 {
        let _ = fast_lim.process_mono_sample(1.0);
        let _ = slow_lim.process_mono_sample(1.0);
        step += 1;
    }

    let mut flush = 0usize;
    while flush < 16 {
        let _ = fast_lim.process_mono_sample(0.0);
        let _ = slow_lim.process_mono_sample(0.0);
        flush += 1;
    }

    let mut prev_fast_gain = fast_lim.last_metrics().applied_gain_left;
    let mut step_rel = 0usize;
    while step_rel < 480 {
        let _ = fast_lim.process_mono_sample(0.0);
        let _ = slow_lim.process_mono_sample(0.0);
        let curr_fast = fast_lim.last_metrics().applied_gain_left;
        assert!(curr_fast + 1.0e-12 >= prev_fast_gain);
        prev_fast_gain = curr_fast;
        step_rel += 1;
    }

    assert!(fast_lim.last_metrics().applied_gain_left > slow_lim.last_metrics().applied_gain_left);
    Ok(())
}

#[test]
fn nan_inf_and_overflow_inputs_do_not_propagate() -> Result<(), TruePeakLimiterError> {
    let mut limiter = TruePeakCeilingLimiter::new(TruePeakLimiterConfig::default())?;
    let hostile: [(f32, f32); 8] = [
        (f32::NAN, 0.5),
        (f32::INFINITY, f32::NEG_INFINITY),
        (1.0e20, -1.0e20),
        (1.0e-38, -1.0e-38),
        (0.0, 0.0),
        (0.25, -0.25),
        (0.0, 0.0),
        (0.0, 0.0),
    ];

    let mut idx = 0usize;
    while idx < hostile.len() {
        let (l, r) = hostile[idx];
        let (ol, or) = limiter.process_stereo_sample(l, r);
        assert!(ol.is_finite() && or.is_finite());
        idx += 1;
    }

    let mut tail = 0usize;
    while tail < 128 {
        let (ol, or) = limiter.process_stereo_sample(0.0, 0.0);
        assert!(ol.is_finite() && or.is_finite());
        tail += 1;
    }

    assert!(limiter.sanitized_sample_count() >= 5);
    assert!(limiter.telemetry().sanitized_sample_count >= 5);
    Ok(())
}

#[test]
fn stereo_block_processing_and_delay_line_alignment() -> Result<(), TruePeakLimiterError> {
    let mut delay = FixedAudioDelayLine::new(4)?;
    let seq: [f32; 6] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let mut out = [0.0_f32; 6];
    let mut i = 0usize;
    while i < 6 {
        out[i] = delay.push_pop(seq[i]);
        i += 1;
    }
    assert_eq!(out, [0.0, 0.0, 0.0, 0.0, 1.0, 2.0]);

    let cfg = TruePeakLimiterConfig::default().with_lookahead_ms(1.0)?;
    let mut limiter = TruePeakCeilingLimiter::new(cfg)?;
    assert_eq!(
        limiter.latency_samples(),
        detector_group_delay_samples() + 48
    );

    let in_l = [0.2_f32; 64];
    let in_r = [-0.2_f32; 64];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    limiter.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;

    let short_r = [0.0_f32; 32];
    let err = limiter.process_stereo_block(&in_l, &short_r, &mut out_l, &mut out_r);
    assert_eq!(err, Err(TruePeakLimiterError::BlockLengthMismatch));
    Ok(())
}

#[test]
fn config_validation_and_chinese_error_messages() {
    let bad_cases: [TruePeakLimiterConfig; 9] = [
        TruePeakLimiterConfig {
            sample_rate_hz: 1_000.0,
            ..TruePeakLimiterConfig::default()
        },
        TruePeakLimiterConfig {
            ceiling_dbtp: 1.5,
            ..TruePeakLimiterConfig::default()
        },
        TruePeakLimiterConfig {
            input_gain_db: 50.0,
            ..TruePeakLimiterConfig::default()
        },
        TruePeakLimiterConfig {
            lookahead_samples: max_lookahead_samples() + 1,
            ..TruePeakLimiterConfig::default()
        },
        TruePeakLimiterConfig {
            hold_ms: -1.0,
            ..TruePeakLimiterConfig::default()
        },
        TruePeakLimiterConfig {
            release_ms: 0.2,
            ..TruePeakLimiterConfig::default()
        },
        TruePeakLimiterConfig {
            stereo_link_amount: 1.5,
            ..TruePeakLimiterConfig::default()
        },
        TruePeakLimiterConfig {
            safety_margin_db: 4.0,
            ..TruePeakLimiterConfig::default()
        },
        TruePeakLimiterConfig {
            ceiling_dbtp: f64::NAN,
            ..TruePeakLimiterConfig::default()
        },
    ];

    let mut idx = 0usize;
    while idx < bad_cases.len() {
        let res = TruePeakCeilingLimiter::new(bad_cases[idx]);
        match res {
            Ok(_) => assert!(false),
            Err(err) => {
                let mut buf = StackTextBuf::new();
                let _ = write!(buf, "{}", err);
                let text = buf.as_str();
                assert!(!text.is_empty());
                assert!(!text.is_ascii());
            }
        }
        idx += 1;
    }

    let bad_la_ms = TruePeakLimiterConfig::default().with_lookahead_ms(50.0);
    assert_eq!(bad_la_ms, Err(TruePeakLimiterError::InvalidLookaheadMs));

    assert!((dbtp_to_linear(0.0) - 1.0).abs() < 1.0e-12);
    assert!((db_to_linear(-6.020599913279624) - 0.5).abs() < 1.0e-6);
    assert!((linear_to_dbtp(0.0) - silence_floor_dbtp()).abs() < 1.0e-12);
    assert!((linear_to_dbtp(f64::NAN) - silence_floor_dbtp()).abs() < 1.0e-12);
}
