use core::fmt::Write;

use super::{
    CompLookaheadError, DetectionMode, EnvelopeFollower, EnvelopeFollowerConfig, GainComputer,
    GainComputerConfig, LookaheadCompressor, LookaheadCompressorConfig, LookaheadRingBuffer,
    RmsSlidingDetector, StereoLinkMode, db_to_linear, exp_f64, linear_to_db, ln_f64, log10_f64,
    max_lookahead_samples, max_rms_window_samples, pow10_f64, silence_floor_db, sqrt_f64,
};

struct FixedStringBuffer {
    bytes: [u8; 256],
    len: usize,
}

impl FixedStringBuffer {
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

impl Write for FixedStringBuffer {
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

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn core_math_primitives_accuracy() {
    assert!(approx_eq(sqrt_f64(4.0), 2.0, 1.0e-12));
    assert!(approx_eq(sqrt_f64(2.0), core::f64::consts::SQRT_2, 1.0e-12));
    assert!(approx_eq(sqrt_f64(0.0), 0.0, 1.0e-15));
    assert!(approx_eq(sqrt_f64(-3.0), 0.0, 1.0e-15));

    assert!(approx_eq(exp_f64(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(exp_f64(1.0), core::f64::consts::E, 1.0e-12));
    assert!(approx_eq(
        exp_f64(-1.0),
        1.0 / core::f64::consts::E,
        1.0e-12
    ));

    assert!(approx_eq(ln_f64(1.0), 0.0, 1.0e-12));
    assert!(approx_eq(ln_f64(core::f64::consts::E), 1.0, 1.0e-12));
    assert!(approx_eq(log10_f64(1000.0), 3.0, 1.0e-12));
    assert!(approx_eq(pow10_f64(-1.0), 0.1, 1.0e-12));

    assert!(approx_eq(linear_to_db(1.0), 0.0, 1.0e-11));
    assert!(approx_eq(linear_to_db(0.5), -6.020599913279624, 1.0e-9));
    assert!(approx_eq(db_to_linear(-6.020599913279624), 0.5, 1.0e-9));
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(linear_to_db(0.0), silence_floor_db(), 1.0e-12));
    assert!(approx_eq(db_to_linear(silence_floor_db()), 0.0, 1.0e-12));
}

#[test]
fn lookahead_ring_buffer_exact_delay_and_zero_delay() {
    let zero_res = LookaheadRingBuffer::new(0);
    assert!(zero_res.is_ok());
    if let Ok(mut zero_buf) = zero_res {
        assert!(approx_eq(zero_buf.push_pop(0.75) as f64, 0.75, 1.0e-6));
        assert!(approx_eq(zero_buf.push_pop(-0.25) as f64, -0.25, 1.0e-6));
    }

    let delay_res = LookaheadRingBuffer::new(4);
    assert!(delay_res.is_ok());
    if let Ok(mut ring) = delay_res {
        let inputs = [0.1f32, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];
        let expected = [0.0f32, 0.0, 0.0, 0.0, 0.1, 0.2, 0.3, 0.4];
        let mut idx = 0usize;
        while idx < inputs.len() {
            let out = ring.push_pop(inputs[idx]);
            assert!(approx_eq(out as f64, expected[idx] as f64, 1.0e-6));
            idx += 1;
        }
        ring.reset();
        assert!(approx_eq(ring.push_pop(0.9) as f64, 0.0, 1.0e-6));
    }

    let overflow_res = LookaheadRingBuffer::new(max_lookahead_samples() + 1);
    assert_eq!(
        overflow_res.err(),
        Some(CompLookaheadError::InvalidLookaheadSamples)
    );
}

#[test]
fn rms_sliding_detector_tracks_window_accurately() {
    let det_res = RmsSlidingDetector::new(4);
    assert!(det_res.is_ok());
    if let Ok(mut det) = det_res {
        assert!(approx_eq(det.push_sample(1.0), 0.5, 1.0e-12));
        assert!(approx_eq(det.push_sample(1.0), sqrt_f64(0.5), 1.0e-12));
        assert!(approx_eq(det.push_sample(1.0), sqrt_f64(0.75), 1.0e-12));
        assert!(approx_eq(det.push_sample(1.0), 1.0, 1.0e-12));
        assert!(approx_eq(det.push_sample(0.0), sqrt_f64(0.75), 1.0e-12));
        assert!(approx_eq(det.push_sample(0.0), sqrt_f64(0.5), 1.0e-12));
        assert!(approx_eq(det.push_sample(0.0), 0.5, 1.0e-12));
        assert!(approx_eq(det.push_sample(0.0), 0.0, 1.0e-12));
    }

    assert_eq!(
        RmsSlidingDetector::new(0).err(),
        Some(CompLookaheadError::InvalidRmsWindowSamples)
    );
    assert_eq!(
        RmsSlidingDetector::new(max_rms_window_samples() + 1).err(),
        Some(CompLookaheadError::InvalidRmsWindowSamples)
    );
}

#[test]
fn envelope_follower_attack_and_release_exponential_behavior() {
    let cfg = EnvelopeFollowerConfig {
        sample_rate_hz: 48_000.0,
        detection_mode: DetectionMode::Peak,
        rms_window_samples: 32,
        attack_ms: 2.0,
        release_ms: 20.0,
    };
    let follower_res = EnvelopeFollower::new(cfg);
    assert!(follower_res.is_ok());
    if let Ok(mut follower) = follower_res {
        assert!(follower.attack_coeff() < follower.release_coeff());

        let mut env_after_attack = 0.0;
        let mut idx = 0usize;
        while idx < 96 {
            let (_, env) = follower.process_sample(1.0);
            env_after_attack = env;
            idx += 1;
        }
        assert!(approx_eq(env_after_attack, 1.0 - exp_f64(-1.0), 0.01));

        let mut prev_env = env_after_attack;
        let mut rel_idx = 0usize;
        while rel_idx < 240 {
            let (_, env) = follower.process_sample(0.0);
            assert!(env <= prev_env);
            prev_env = env;
            rel_idx += 1;
        }
        assert!(prev_env < env_after_attack * 0.85);
        assert!(prev_env > 0.0);
    }
}

#[test]
fn gain_computer_hard_and_soft_knee_continuity() {
    let hard_cfg = GainComputerConfig {
        threshold_db: -20.0,
        ratio: 4.0,
        knee_width_db: 0.0,
        makeup_gain_db: 0.0,
        max_reduction_db: 40.0,
    };
    let hard_res = GainComputer::new(hard_cfg);
    assert!(hard_res.is_ok());
    if let Ok(hard) = hard_res {
        assert!(approx_eq(
            hard.compute_gain_reduction_db(-25.0),
            0.0,
            1.0e-12
        ));
        assert!(approx_eq(
            hard.compute_gain_reduction_db(-20.0),
            0.0,
            1.0e-12
        ));
        assert!(approx_eq(
            hard.compute_gain_reduction_db(-8.0),
            9.0,
            1.0e-12
        ));
        assert!(approx_eq(hard.compute_output_db(-8.0), -17.0, 1.0e-12));
    }

    let soft_cfg = GainComputerConfig {
        threshold_db: -20.0,
        ratio: 4.0,
        knee_width_db: 8.0,
        makeup_gain_db: 3.0,
        max_reduction_db: 40.0,
    };
    let soft_res = GainComputer::new(soft_cfg);
    assert!(soft_res.is_ok());
    if let Ok(soft) = soft_res {
        assert!(approx_eq(
            soft.compute_gain_reduction_db(-24.0),
            0.0,
            1.0e-12
        ));
        let mid_gr = soft.compute_gain_reduction_db(-20.0);
        assert!(approx_eq(mid_gr, 0.75, 1.0e-12));
        let upper_edge = soft.compute_gain_reduction_db(-16.0);
        assert!(approx_eq(upper_edge, 3.0, 1.0e-12));
        let just_below_upper = soft.compute_gain_reduction_db(-16.0001);
        assert!(approx_eq(just_below_upper, upper_edge, 1.0e-3));
        assert!(approx_eq(
            soft.compute_gain_reduction_db(-4.0),
            12.0,
            1.0e-12
        ));
    }
}

#[test]
fn lookahead_compressor_attenuates_transient_before_output_arrival() {
    let cfg = LookaheadCompressorConfig {
        sample_rate_hz: 48_000.0,
        lookahead_samples: 32,
        detection_mode: DetectionMode::Peak,
        stereo_link_mode: StereoLinkMode::Max,
        rms_window_samples: 32,
        attack_ms: 0.5,
        release_ms: 50.0,
        gain_computer: GainComputerConfig {
            threshold_db: -18.0,
            ratio: 8.0,
            knee_width_db: 0.0,
            makeup_gain_db: 0.0,
            max_reduction_db: 40.0,
        },
        wet_mix: 1.0,
    };
    let comp_res = LookaheadCompressor::new(cfg);
    assert!(comp_res.is_ok());
    if let Ok(mut comp) = comp_res {
        assert_eq!(comp.latency_samples(), 32);
        let mut idx = 0usize;
        while idx < 32 {
            let out = comp.process_mono_sample(0.9);
            assert!(approx_eq(out as f64, 0.0, 1.0e-6));
            idx += 1;
        }
        let first_transient_out = comp.process_mono_sample(0.9);
        assert!(first_transient_out.is_finite());
        assert!(first_transient_out > 0.0);
        assert!(first_transient_out < 0.35);
        assert!(comp.last_metrics().gain_reduction_db > 10.0);
    }
}

#[test]
fn silence_and_non_finite_sanitization_prevents_poisoning() {
    let cfg = LookaheadCompressorConfig {
        sample_rate_hz: 48_000.0,
        lookahead_samples: 8,
        detection_mode: DetectionMode::Rms,
        stereo_link_mode: StereoLinkMode::Energy,
        rms_window_samples: 8,
        attack_ms: 1.0,
        release_ms: 10.0,
        gain_computer: GainComputerConfig {
            threshold_db: -20.0,
            ratio: 4.0,
            knee_width_db: 4.0,
            makeup_gain_db: 0.0,
            max_reduction_db: 30.0,
        },
        wet_mix: 1.0,
    };
    let comp_res = LookaheadCompressor::new(cfg);
    assert!(comp_res.is_ok());
    if let Ok(mut comp) = comp_res {
        let dirty_samples = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            1.0e-38f32,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        let mut idx = 0usize;
        while idx < dirty_samples.len() {
            let (l, r) = comp.process_stereo_sample(dirty_samples[idx], dirty_samples[idx]);
            assert!(l.is_finite());
            assert!(r.is_finite());
            assert!(approx_eq(l as f64, 0.0, 1.0e-6));
            assert!(approx_eq(r as f64, 0.0, 1.0e-6));
            idx += 1;
        }
        assert!(comp.sanitized_sample_count() >= 6);
        assert!(approx_eq(
            comp.last_metrics().gain_reduction_db,
            0.0,
            1.0e-9
        ));
        assert!(approx_eq(
            comp.last_metrics().applied_gain_linear,
            1.0,
            1.0e-9
        ));

        let mut out_l = [0.0f32; 16];
        let mut out_r = [0.0f32; 16];
        let in_l = [0.5f32; 16];
        let in_r = [0.5f32; 16];
        let block_res = comp.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
        assert!(block_res.is_ok());
        assert!(out_l[15].is_finite());
        assert!(out_l[15] > 0.0);
    }
}

#[test]
fn stereo_block_mismatch_and_chinese_error_messages() {
    let cfg = LookaheadCompressorConfig::default();
    let ms_err = cfg.with_lookahead_ms(50.0);
    assert_eq!(ms_err.err(), Some(CompLookaheadError::InvalidLookaheadMs));

    let comp_res = LookaheadCompressor::new(cfg);
    assert!(comp_res.is_ok());
    if let Ok(mut comp) = comp_res {
        let in_l = [0.1f32; 4];
        let in_r = [0.1f32; 3];
        let mut out_l = [0.0f32; 4];
        let mut out_r = [0.0f32; 4];
        let res = comp.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
        assert_eq!(res.err(), Some(CompLookaheadError::BlockLengthMismatch));
    }

    let all_errors = [
        CompLookaheadError::InvalidSampleRate,
        CompLookaheadError::InvalidLookaheadSamples,
        CompLookaheadError::InvalidLookaheadMs,
        CompLookaheadError::InvalidRmsWindowSamples,
        CompLookaheadError::InvalidAttackMs,
        CompLookaheadError::InvalidReleaseMs,
        CompLookaheadError::InvalidThresholdDb,
        CompLookaheadError::InvalidRatio,
        CompLookaheadError::InvalidKneeWidthDb,
        CompLookaheadError::InvalidMakeupGainDb,
        CompLookaheadError::InvalidMaxReductionDb,
        CompLookaheadError::InvalidWetMix,
        CompLookaheadError::BlockLengthMismatch,
    ];
    let mut idx = 0usize;
    while idx < all_errors.len() {
        let mut buf = FixedStringBuffer::new();
        let fmt_res = write!(&mut buf, "{}", all_errors[idx]);
        assert!(fmt_res.is_ok());
        let text = buf.as_str();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
        idx += 1;
    }
}
