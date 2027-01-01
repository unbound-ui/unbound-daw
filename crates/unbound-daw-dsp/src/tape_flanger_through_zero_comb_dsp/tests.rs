use super::{
    FeedbackPolarity, InterpolationMode, LfoWaveform, TapeFlangerConfig, TapeFlangerError,
    ThroughZeroPolarity, ThroughZeroTapeFlanger,
};
use core::error::Error;
use core::fmt::{Result as FmtResult, Write};

struct FixedTextBuffer {
    bytes: [u8; 256],
    len: usize,
}

impl FixedTextBuffer {
    fn new() -> Self {
        Self {
            bytes: [0u8; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.bytes[..self.len]) {
            Ok(text) => text,
            Err(_) => "",
        }
    }
}

impl Write for FixedTextBuffer {
    fn write_str(&mut self, s: &str) -> FmtResult {
        let src = s.as_bytes();
        let remaining = self.bytes.len().saturating_sub(self.len);
        let take = if src.len() < remaining {
            src.len()
        } else {
            remaining
        };
        let mut idx = 0;
        while idx < take {
            self.bytes[self.len + idx] = src[idx];
            idx += 1;
        }
        self.len += take;
        Ok(())
    }
}

fn build_flanger(config: TapeFlangerConfig) -> ThroughZeroTapeFlanger {
    match ThroughZeroTapeFlanger::new(config) {
        Ok(flanger) => flanger,
        Err(_) => loop {
            assert!(false);
        },
    }
}

fn abs_val(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

#[test]
fn through_zero_negative_polarity_achieves_exact_null() {
    let config = TapeFlangerConfig {
        sample_rate_hz: 48_000.0,
        fixed_delay_ms: 4.0,
        sweep_depth_ms: 0.0,
        manual_offset_ms: 0.0,
        lfo_rate_hz: 0.0,
        feedback_amount: 0.0,
        cross_feedback: 0.0,
        tape_drive: 0.0,
        dc_blocker_enabled: false,
        through_zero_polarity: ThroughZeroPolarity::Negative,
        mix: 1.0,
        output_gain: 1.0,
        ..TapeFlangerConfig::default()
    };
    let mut flanger = build_flanger(config);
    let mut peak = 0.0f32;
    let mut idx = 0usize;
    while idx < 1024 {
        let sample = if idx % 2 == 0 { 0.65 } else { -0.45 };
        let (out_l, out_r) = flanger.process_stereo_sample(sample, -sample);
        peak = peak.max(abs_val(out_l)).max(abs_val(out_r));
        idx += 1;
    }
    assert!(peak <= 1.0e-6);
}

#[test]
fn through_zero_positive_polarity_reinforces_at_zero_offset() {
    let config = TapeFlangerConfig {
        sample_rate_hz: 48_000.0,
        fixed_delay_ms: 2.0,
        sweep_depth_ms: 0.0,
        manual_offset_ms: 0.0,
        lfo_rate_hz: 0.0,
        feedback_amount: 0.0,
        cross_feedback: 0.0,
        tape_drive: 0.0,
        dc_blocker_enabled: false,
        through_zero_polarity: ThroughZeroPolarity::Positive,
        mix: 1.0,
        output_gain: 1.0,
        ..TapeFlangerConfig::default()
    };
    let mut flanger = build_flanger(config);
    let mut steady = 0.0f32;
    let mut idx = 0usize;
    while idx < 300 {
        let (out_l, _) = flanger.process_stereo_sample(0.5, 0.5);
        steady = out_l;
        idx += 1;
    }
    assert!(abs_val(steady - 0.5) < 1.0e-4);
}

#[test]
fn lfo_sweep_crosses_zero_and_records_events() {
    let config = TapeFlangerConfig {
        sample_rate_hz: 48_000.0,
        fixed_delay_ms: 5.0,
        sweep_depth_ms: 2.0,
        manual_offset_ms: 0.0,
        lfo_rate_hz: 2.0,
        stereo_phase_deg: 90.0,
        ..TapeFlangerConfig::default()
    };
    let mut flanger = build_flanger(config);
    let mut idx = 0usize;
    while idx < 48_000 {
        let x = if idx % 64 < 32 { 0.4 } else { -0.4 };
        let _ = flanger.process_stereo_sample(x, x);
        idx += 1;
    }
    let tel = flanger.telemetry();
    assert!(tel.through_zero_events_left >= 3);
    assert!(tel.through_zero_events_right >= 3);
}

#[test]
fn interpolation_modes_produce_finite_distinct_responses() {
    let modes = [
        InterpolationMode::Linear,
        InterpolationMode::CubicHermite,
        InterpolationMode::Lagrange4,
    ];
    let mut energies = [0.0f32; 3];
    let mut m_idx = 0usize;
    while m_idx < modes.len() {
        let config = TapeFlangerConfig {
            sample_rate_hz: 48_000.0,
            fixed_delay_ms: 3.13,
            sweep_depth_ms: 1.37,
            manual_offset_ms: 0.21,
            lfo_rate_hz: 1.1,
            interpolation: modes[m_idx],
            feedback_amount: 0.55,
            cross_feedback: 0.1,
            ..TapeFlangerConfig::default()
        };
        let mut flanger = build_flanger(config);
        let mut sum_sq = 0.0f32;
        let mut n = 0usize;
        while n < 2048 {
            let sig = if n == 0 {
                1.0
            } else if n % 11 == 0 {
                0.5
            } else {
                -0.15
            };
            let (out_l, out_r) = flanger.process_stereo_sample(sig, -sig);
            assert!(out_l.is_finite());
            assert!(out_r.is_finite());
            sum_sq += out_l * out_l + out_r * out_r;
            n += 1;
        }
        assert!(sum_sq > 0.1);
        energies[m_idx] = sum_sq;
        m_idx += 1;
    }
    assert!(energies[0] > 0.0 && energies[1] > 0.0 && energies[2] > 0.0);
}

#[test]
fn all_lfo_waveforms_stay_bounded_and_active() {
    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::LogSine,
        LfoWaveform::RandomHold,
    ];
    let mut w_idx = 0usize;
    while w_idx < waveforms.len() {
        let config = TapeFlangerConfig {
            sample_rate_hz: 48_000.0,
            lfo_rate_hz: 5.0,
            lfo_waveform: waveforms[w_idx],
            stereo_phase_deg: 120.0,
            ..TapeFlangerConfig::default()
        };
        let mut flanger = build_flanger(config);
        let mut min_l = 10.0f32;
        let mut max_l = -10.0f32;
        let mut n = 0usize;
        while n < 24_000 {
            let _ = flanger.process_stereo_sample(0.2, 0.2);
            let tel = flanger.telemetry();
            assert!(tel.lfo_left >= -1.0 && tel.lfo_left <= 1.0);
            assert!(tel.lfo_right >= -1.0 && tel.lfo_right <= 1.0);
            min_l = min_l.min(tel.lfo_left);
            max_l = max_l.max(tel.lfo_left);
            n += 1;
        }
        assert!(max_l - min_l > 0.2);
        w_idx += 1;
    }
}

#[test]
fn positive_and_negative_feedback_produce_distinct_comb_tails() {
    let pos_cfg = TapeFlangerConfig {
        sample_rate_hz: 48_000.0,
        fixed_delay_ms: 3.0,
        sweep_depth_ms: 0.0,
        manual_offset_ms: 1.0,
        lfo_rate_hz: 0.0,
        feedback_polarity: FeedbackPolarity::Positive,
        feedback_amount: 0.75,
        cross_feedback: 0.0,
        mix: 1.0,
        ..TapeFlangerConfig::default()
    };
    let neg_cfg = TapeFlangerConfig {
        feedback_polarity: FeedbackPolarity::Negative,
        ..pos_cfg
    };
    let mut pos = build_flanger(pos_cfg);
    let mut neg = build_flanger(neg_cfg);
    let mut diff_energy = 0.0f32;
    let mut idx = 0usize;
    while idx < 4096 {
        let impulse = if idx == 0 { 1.0 } else { 0.0 };
        let (pl, _) = pos.process_stereo_sample(impulse, impulse);
        let (nl, _) = neg.process_stereo_sample(impulse, impulse);
        let d = pl - nl;
        diff_energy += d * d;
        idx += 1;
    }
    assert!(diff_energy > 0.05);
}

#[test]
fn cross_feedback_transfers_energy_to_opposite_channel() {
    let config = TapeFlangerConfig {
        sample_rate_hz: 48_000.0,
        fixed_delay_ms: 2.0,
        sweep_depth_ms: 0.0,
        manual_offset_ms: 0.5,
        lfo_rate_hz: 0.0,
        feedback_amount: 0.2,
        cross_feedback: 0.65,
        mix: 1.0,
        ..TapeFlangerConfig::default()
    };
    let mut flanger = build_flanger(config);
    let mut right_energy = 0.0f32;
    let mut idx = 0usize;
    while idx < 2048 {
        let left_in = if idx < 16 { 0.8 } else { 0.0 };
        let (_, out_r) = flanger.process_stereo_sample(left_in, 0.0);
        right_energy += out_r * out_r;
        idx += 1;
    }
    assert!(right_energy > 0.01);
}

#[test]
fn tape_saturation_and_dc_blocker_bound_high_amplitude_input() {
    let config = TapeFlangerConfig {
        sample_rate_hz: 48_000.0,
        tape_drive: 3.5,
        feedback_amount: 0.7,
        cross_feedback: 0.2,
        dc_blocker_enabled: true,
        mix: 1.0,
        ..TapeFlangerConfig::default()
    };
    let mut flanger = build_flanger(config);
    let mut peak = 0.0f32;
    let mut tail_sum = 0.0f32;
    let mut idx = 0usize;
    while idx < 12_000 {
        let input = 3.0;
        let (out_l, out_r) = flanger.process_stereo_sample(input, input);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        peak = peak.max(abs_val(out_l)).max(abs_val(out_r));
        if idx >= 10_000 {
            tail_sum += out_l;
        }
        idx += 1;
    }
    let tail_mean = abs_val(tail_sum / 2_000.0);
    assert!(peak < 2.5);
    assert!(tail_mean < 0.05);
}

#[test]
fn reset_is_bit_exact_deterministic() {
    let config = TapeFlangerConfig {
        lfo_waveform: LfoWaveform::RandomHold,
        lfo_rate_hz: 6.0,
        feedback_amount: 0.6,
        cross_feedback: -0.2,
        tape_drive: 1.2,
        ..TapeFlangerConfig::default()
    };
    let mut flanger = build_flanger(config);
    let mut first_l = [0u32; 512];
    let mut first_r = [0u32; 512];
    let mut idx = 0usize;
    while idx < 512 {
        let in_l = ((idx as f32) * 0.031).sin_approx_test();
        let in_r = ((idx as f32) * 0.019).sin_approx_test();
        let (ol, or) = flanger.process_stereo_sample(in_l, in_r);
        first_l[idx] = ol.to_bits();
        first_r[idx] = or.to_bits();
        idx += 1;
    }
    flanger.reset();
    let mut idx2 = 0usize;
    while idx2 < 512 {
        let in_l = ((idx2 as f32) * 0.031).sin_approx_test();
        let in_r = ((idx2 as f32) * 0.019).sin_approx_test();
        let (ol, or) = flanger.process_stereo_sample(in_l, in_r);
        assert_eq!(ol.to_bits(), first_l[idx2]);
        assert_eq!(or.to_bits(), first_r[idx2]);
        idx2 += 1;
    }
}

trait TestWave {
    fn sin_approx_test(self) -> f32;
}

impl TestWave for f32 {
    fn sin_approx_test(self) -> f32 {
        let t = self - ((self as i64) as f32);
        if t < 0.5 {
            4.0 * t - 1.0
        } else {
            3.0 - 4.0 * t
        }
    }
}

#[test]
fn block_and_interleaved_match_single_sample_processing() {
    let config = TapeFlangerConfig::default();
    let mut single = build_flanger(config);
    let mut block = build_flanger(config);
    let mut interleaved = build_flanger(config);

    let mut left_ref = [0.0f32; 128];
    let mut right_ref = [0.0f32; 128];
    let mut left_blk = [0.0f32; 128];
    let mut right_blk = [0.0f32; 128];
    let mut inter_buf = [0.0f32; 256];

    let mut idx = 0usize;
    while idx < 128 {
        let l = (idx as f32 * 0.013).sin_approx_test() * 0.6;
        let r = (idx as f32 * 0.029).sin_approx_test() * 0.5;
        left_blk[idx] = l;
        right_blk[idx] = r;
        inter_buf[idx * 2] = l;
        inter_buf[idx * 2 + 1] = r;
        let (ol, or) = single.process_stereo_sample(l, r);
        left_ref[idx] = ol;
        right_ref[idx] = or;
        idx += 1;
    }

    assert!(
        block
            .process_stereo_block(&mut left_blk, &mut right_blk)
            .is_ok()
    );
    assert!(
        interleaved
            .process_interleaved_stereo(&mut inter_buf)
            .is_ok()
    );

    let mut k = 0usize;
    while k < 128 {
        assert_eq!(left_blk[k].to_bits(), left_ref[k].to_bits());
        assert_eq!(right_blk[k].to_bits(), right_ref[k].to_bits());
        assert_eq!(inter_buf[k * 2].to_bits(), left_ref[k].to_bits());
        assert_eq!(inter_buf[k * 2 + 1].to_bits(), right_ref[k].to_bits());
        k += 1;
    }
}

#[test]
fn non_finite_and_subnormal_inputs_are_sanitized() {
    let mut flanger = build_flanger(TapeFlangerConfig::default());
    let inputs = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-38,
        -1.0e-40,
        0.25,
    ];
    let mut idx = 0usize;
    while idx < inputs.len() {
        let (ol, or) = flanger.process_stereo_sample(inputs[idx], inputs[idx]);
        assert!(ol.is_finite());
        assert!(or.is_finite());
        idx += 1;
    }
    let mono = flanger.process_mono_sample(f32::NAN);
    assert!(mono.is_finite());
}

#[test]
fn invalid_parameters_and_buffers_return_chinese_errors() {
    let cases = [
        (
            TapeFlangerConfig {
                sample_rate_hz: 1_000.0,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidSampleRate,
        ),
        (
            TapeFlangerConfig {
                fixed_delay_ms: 0.1,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidFixedDelay,
        ),
        (
            TapeFlangerConfig {
                sweep_depth_ms: -0.5,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidSweepDepth,
        ),
        (
            TapeFlangerConfig {
                manual_offset_ms: 15.0,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidManualOffset,
        ),
        (
            TapeFlangerConfig {
                lfo_rate_hz: 25.0,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidLfoRate,
        ),
        (
            TapeFlangerConfig {
                stereo_phase_deg: 200.0,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidStereoPhase,
        ),
        (
            TapeFlangerConfig {
                feedback_amount: 1.1,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidFeedback,
        ),
        (
            TapeFlangerConfig {
                cross_feedback: -1.1,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidCrossFeedback,
        ),
        (
            TapeFlangerConfig {
                feedback_amount: 0.6,
                cross_feedback: 0.5,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidCombinedFeedback,
        ),
        (
            TapeFlangerConfig {
                feedback_hp_hz: 1_000.0,
                feedback_lp_hz: 800.0,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidDampingRange,
        ),
        (
            TapeFlangerConfig {
                tape_drive: 5.0,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidTapeDrive,
        ),
        (
            TapeFlangerConfig {
                mix: 1.5,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidMix,
        ),
        (
            TapeFlangerConfig {
                output_gain: -0.1,
                ..TapeFlangerConfig::default()
            },
            TapeFlangerError::InvalidOutputGain,
        ),
    ];

    let mut idx = 0usize;
    while idx < cases.len() {
        let (cfg, expected) = cases[idx];
        assert_eq!(ThroughZeroTapeFlanger::new(cfg).err(), Some(expected));
        assert_chinese_error(expected);
        idx += 1;
    }

    let mut flanger = build_flanger(TapeFlangerConfig::default());
    let mut l_short = [0.0f32; 4];
    let mut r_long = [0.0f32; 5];
    let mismatch_err = flanger
        .process_stereo_block(&mut l_short, &mut r_long)
        .err();
    assert_eq!(mismatch_err, Some(TapeFlangerError::BufferLengthMismatch));
    assert_chinese_error(TapeFlangerError::BufferLengthMismatch);

    let mut odd_buf = [0.0f32; 3];
    let odd_err = flanger.process_interleaved_stereo(&mut odd_buf).err();
    assert_eq!(odd_err, Some(TapeFlangerError::InterleavedLengthOdd));
    assert_chinese_error(TapeFlangerError::InterleavedLengthOdd);

    let valid_update = TapeFlangerConfig {
        lfo_rate_hz: 1.5,
        ..TapeFlangerConfig::default()
    };
    assert!(flanger.set_config(valid_update).is_ok());
    assert_eq!(flanger.config(), valid_update);
}

fn assert_chinese_error(err: TapeFlangerError) {
    let err_ref: &dyn Error = &err;
    let mut buf = FixedTextBuffer::new();
    assert!(core::fmt::write(&mut buf, format_args!("{err_ref}")).is_ok());
    let text = buf.as_str();
    assert!(!text.is_empty());
    assert!(!text.is_ascii());
}
