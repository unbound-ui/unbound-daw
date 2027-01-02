use super::*;
use core::fmt::Write;

struct StackText {
    buf: [u8; 256],
    len: usize,
}

impl StackText {
    fn new() -> Self {
        Self {
            buf: [0u8; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.buf[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl Write for StackText {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.buf.len().saturating_sub(self.len);
        let copy_len = if bytes.len() < avail {
            bytes.len()
        } else {
            avail
        };
        self.buf[self.len..self.len + copy_len].copy_from_slice(&bytes[..copy_len]);
        self.len += copy_len;
        Ok(())
    }
}

fn sin_approx(phase_rad: f64) -> f64 {
    let pi = 3.141_592_653_589_793;
    let tau = 6.283_185_307_179_586;
    let mut x = phase_rad - floor_f64((phase_rad + pi) / tau) * tau;
    if x > pi * 0.5 {
        x = pi - x;
    } else if x < -pi * 0.5 {
        x = -pi - x;
    }
    let x2 = x * x;
    let mut p = -1.0 / 6_227_020_800.0;
    p = p * x2 + 1.0 / 39_916_800.0;
    p = p * x2 - 1.0 / 362_880.0;
    p = p * x2 + 1.0 / 5_040.0;
    p = p * x2 - 1.0 / 120.0;
    p = p * x2 + 1.0 / 6.0;
    x - x * x2 * p
}

#[test]
fn config_validation_rejects_out_of_range_with_zh_messages() {
    let cases = [
        (
            BitcrusherConfig {
                sample_rate_hz: 1_000.0,
                ..BitcrusherConfig::default()
            },
            BitcrusherError::InvalidSampleRate,
            "采样率",
        ),
        (
            BitcrusherConfig {
                bit_depth: 0.5,
                ..BitcrusherConfig::default()
            },
            BitcrusherError::InvalidBitDepth,
            "量化位深",
        ),
        (
            BitcrusherConfig {
                downsample_factor: 256.0,
                ..BitcrusherConfig::default()
            },
            BitcrusherError::InvalidDownsampleFactor,
            "降采样倍率",
        ),
        (
            BitcrusherConfig {
                clock_jitter: 0.8,
                ..BitcrusherConfig::default()
            },
            BitcrusherError::InvalidClockJitter,
            "时钟抖动",
        ),
        (
            BitcrusherConfig {
                duty_cycle: 0.01,
                ..BitcrusherConfig::default()
            },
            BitcrusherError::InvalidDutyCycle,
            "占空比",
        ),
        (
            BitcrusherConfig {
                input_drive_gain: 0.0,
                ..BitcrusherConfig::default()
            },
            BitcrusherError::InvalidInputDrive,
            "输入激励",
        ),
        (
            BitcrusherConfig {
                dc_bias: 0.9,
                ..BitcrusherConfig::default()
            },
            BitcrusherError::InvalidDcBias,
            "直流偏置",
        ),
        (
            BitcrusherConfig {
                post_lpf_cutoff_hz: 100.0,
                ..BitcrusherConfig::default()
            },
            BitcrusherError::InvalidPostLpfCutoff,
            "后置低通",
        ),
        (
            BitcrusherConfig {
                wet_mix: 1.5,
                ..BitcrusherConfig::default()
            },
            BitcrusherError::InvalidWetMix,
            "干湿混合",
        ),
        (
            BitcrusherConfig {
                output_trim_gain: -0.1,
                ..BitcrusherConfig::default()
            },
            BitcrusherError::InvalidOutputTrim,
            "输出微调",
        ),
    ];

    for (cfg, expected, keyword) in cases {
        let res = BitcrusherProcessor::new(cfg);
        assert_eq!(res, Err(expected));
        let mut text = StackText::new();
        assert!(write!(&mut text, "{expected}").is_ok());
        assert!(text.as_str().contains(keyword));
    }
}

#[test]
fn quantization_metrics_exact_for_integer_and_fractional_bit_depths() {
    let cfg8 = BitcrusherConfig {
        sample_rate_hz: 48_000.0,
        bit_depth: 8.0,
        downsample_factor: 4.0,
        ..BitcrusherConfig::default()
    };
    let m8 = match cfg8.quantization_metrics() {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(m8.levels, 256.0);
    assert!(abs_f64(m8.step_size - (2.0 / 256.0)) < 1.0e-12);
    assert!(abs_f64(m8.effective_sample_rate_hz - 12_000.0) < 1.0e-12);
    assert!(abs_f64(m8.effective_nyquist_hz - 6_000.0) < 1.0e-12);
    assert!(m8.theoretical_sqnr_db > 49.0 && m8.theoretical_sqnr_db < 50.5);

    let cfg_frac = BitcrusherConfig {
        bit_depth: 3.5,
        ..cfg8
    };
    let mf = match cfg_frac.quantization_metrics() {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(mf.levels > 11.31 && mf.levels < 11.32);
    assert!(mf.step_size > 0.17 && mf.step_size < 0.18);
}

#[test]
fn mid_tread_and_mid_riser_staircase_behavior() {
    let cfg_tread = BitcrusherConfig {
        bit_depth: 2.0,
        downsample_factor: 1.0,
        dither_mode: DitherMode::None,
        dc_block_enabled: false,
        topology: QuantizeTopology::MidTread,
        ..BitcrusherConfig::default()
    };
    let mut p_tread = match BitcrusherProcessor::new(cfg_tread) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(p_tread.quantize_scalar(0.0), 0.0);
    assert_eq!(p_tread.quantize_scalar(0.24), 0.0);
    assert_eq!(p_tread.quantize_scalar(0.26), 0.5);
    assert_eq!(p_tread.quantize_scalar(-0.26), -0.5);

    let cfg_riser = BitcrusherConfig {
        topology: QuantizeTopology::MidRiser,
        ..cfg_tread
    };
    let mut p_riser = match BitcrusherProcessor::new(cfg_riser) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(p_riser.quantize_scalar(0.0), 0.25);
    assert_eq!(p_riser.quantize_scalar(-0.01), -0.25);
}

#[test]
fn zero_order_hold_downsampling_holds_exact_staircase_segments() {
    let cfg = BitcrusherConfig {
        bit_depth: 16.0,
        downsample_factor: 4.0,
        dither_mode: DitherMode::None,
        dc_block_enabled: false,
        hold_mode: HoldOrderMode::ZeroOrderHold,
        ..BitcrusherConfig::default()
    };
    let mut proc = match BitcrusherProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = [0.25, 0.50, 0.75, 1.0, -0.50, -0.25, 0.0, 0.125];
    let mut output = [0.0; 8];
    assert!(proc.process_block(&input, &mut output).is_ok());

    assert_eq!(output[0], output[1]);
    assert_eq!(output[1], output[2]);
    assert_eq!(output[2], output[3]);
    assert_eq!(output[4], output[5]);
    assert_eq!(output[5], output[6]);
    assert_eq!(output[6], output[7]);
    assert!(abs_f64(output[0] - 0.25) < 1.0e-3);
    assert!(abs_f64(output[4] + 0.50) < 1.0e-3);
    assert_eq!(proc.telemetry().samples_processed, 8);
    assert_eq!(proc.telemetry().hold_updates, 2);
}

#[test]
fn duty_cycle_gate_zeroes_tail_of_hold_period() {
    let cfg = BitcrusherConfig {
        bit_depth: 12.0,
        downsample_factor: 4.0,
        duty_cycle: 0.5,
        dither_mode: DitherMode::None,
        dc_block_enabled: false,
        hold_mode: HoldOrderMode::DutyCycleGate,
        ..BitcrusherConfig::default()
    };
    let mut proc = match BitcrusherProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = [0.6; 8];
    let mut output = [0.0; 8];
    assert!(proc.process_block(&input, &mut output).is_ok());
    assert!(output[0] > 0.55);
    assert!(output[1] > 0.55);
    assert_eq!(output[2], 0.0);
    assert_eq!(output[3], 0.0);
    assert!(output[4] > 0.55);
    assert_eq!(output[6], 0.0);
}

#[test]
fn tpdf_dither_is_deterministic_and_bounded_by_one_lsb() {
    let cfg = BitcrusherConfig {
        bit_depth: 4.0,
        downsample_factor: 1.0,
        dither_mode: DitherMode::Triangular,
        dc_block_enabled: false,
        dither_seed: 0x1234_5678_9ABC_DEF0,
        ..BitcrusherConfig::default()
    };
    let mut p1 = match BitcrusherProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut p2 = match BitcrusherProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let step = p1.quantization_metrics().step_size;
    let mut varied = false;
    let mut first = 0.0;
    for i in 0..64 {
        let a = p1.process_sample(0.1);
        let b = p2.process_sample(0.1);
        assert_eq!(a, b);
        assert!(abs_f64(a - 0.1) <= step * 1.51);
        if i == 0 {
            first = a;
        } else if a != first {
            varied = true;
        }
    }
    assert!(varied);
}

#[test]
fn dc_blocker_attenuates_constant_bias_and_post_lpf_smooths_edges() {
    let cfg_dc = BitcrusherConfig {
        sample_rate_hz: 48_000.0,
        bit_depth: 8.0,
        downsample_factor: 1.0,
        dc_bias: 0.35,
        dc_block_enabled: true,
        dither_mode: DitherMode::None,
        ..BitcrusherConfig::default()
    };
    let mut p_dc = match BitcrusherProcessor::new(cfg_dc) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut last = 0.0;
    for _ in 0..4_000 {
        last = p_dc.process_sample(0.0);
    }
    assert!(abs_f64(last) < 0.05);

    let cfg_lpf = BitcrusherConfig {
        sample_rate_hz: 48_000.0,
        bit_depth: 6.0,
        downsample_factor: 8.0,
        dc_block_enabled: false,
        dither_mode: DitherMode::None,
        post_lpf_cutoff_hz: 1_500.0,
        ..BitcrusherConfig::default()
    };
    let mut p_lpf = match BitcrusherProcessor::new(cfg_lpf) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let cfg_raw = BitcrusherConfig {
        post_lpf_cutoff_hz: 0.0,
        ..cfg_lpf
    };
    let mut p_raw = match BitcrusherProcessor::new(cfg_raw) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut raw_diff_sum = 0.0;
    let mut lpf_diff_sum = 0.0;
    let mut prev_raw = 0.0;
    let mut prev_lpf = 0.0;
    for i in 0..256 {
        let s = sin_approx((i as f64) * 0.18);
        let r = p_raw.process_sample(s);
        let l = p_lpf.process_sample(s);
        if i > 0 {
            raw_diff_sum += abs_f64(r - prev_raw);
            lpf_diff_sum += abs_f64(l - prev_lpf);
        }
        prev_raw = r;
        prev_lpf = l;
    }
    assert!(lpf_diff_sum < raw_diff_sum);
}

#[test]
fn wet_mix_zero_is_transparent_and_checked_rejects_non_finite() {
    let cfg = BitcrusherConfig {
        bit_depth: 2.0,
        downsample_factor: 16.0,
        wet_mix: 0.0,
        output_trim_gain: 1.0,
        ..BitcrusherConfig::default()
    };
    let mut proc = match BitcrusherProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = [0.123, -0.456, 0.789, -0.012];
    let mut output = [0.0; 4];
    assert!(proc.process_block_checked(&input, &mut output).is_ok());
    for i in 0..4 {
        assert!(abs_f64(output[i] - input[i]) < 1.0e-12);
    }

    let bad = [0.1, f64::NAN, 0.2, 0.3];
    assert_eq!(
        proc.process_block_checked(&bad, &mut output),
        Err(BitcrusherError::NonFiniteSample)
    );
    let mut short = [0.0; 2];
    assert_eq!(
        proc.process_block(&input, &mut short),
        Err(BitcrusherError::BufferLengthMismatch)
    );

    let sanitized = proc.process_sample(f64::INFINITY);
    assert_eq!(sanitized, 0.0);
}

#[test]
fn stereo_linked_vs_dual_independent_and_reset_reproducibility() {
    let cfg_linked = BitcrusherConfig {
        bit_depth: 6.0,
        downsample_factor: 6.0,
        clock_jitter: 0.35,
        dither_mode: DitherMode::None,
        dc_block_enabled: false,
        channel_link: ChannelLinkMode::Linked,
        ..BitcrusherConfig::default()
    };
    let mut linked = match StereoBitcrusherProcessor::new(cfg_linked) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for i in 0..64 {
        let s = sin_approx((i as f64) * 0.11);
        let (l, r) = linked.process_frame(s, s);
        assert_eq!(l, r);
    }
    assert_eq!(
        linked.telemetry_left().hold_updates,
        linked.telemetry_right().hold_updates
    );

    let cfg_dual = BitcrusherConfig {
        channel_link: ChannelLinkMode::DualIndependent,
        ..cfg_linked
    };
    let mut dual = match StereoBitcrusherProcessor::new(cfg_dual) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut first_run_l = [0.0; 32];
    let mut first_run_r = [0.0; 32];
    let mut in_buf = [0.0; 32];
    for i in 0..32 {
        in_buf[i] = sin_approx((i as f64) * 0.19);
    }
    assert!(
        dual.process_stereo_block_checked(&in_buf, &in_buf, &mut first_run_l, &mut first_run_r)
            .is_ok()
    );
    let mut any_diff = false;
    for i in 0..32 {
        if abs_f64(first_run_l[i] - first_run_r[i]) > 1.0e-9 {
            any_diff = true;
        }
    }
    assert!(any_diff);

    dual.reset();
    let mut second_run_l = [0.0; 32];
    let mut second_run_r = [0.0; 32];
    assert!(
        dual.process_stereo_block(&in_buf, &in_buf, &mut second_run_l, &mut second_run_r)
            .is_ok()
    );
    assert_eq!(first_run_l, second_run_l);
    assert_eq!(first_run_r, second_run_r);
}

#[test]
fn telemetry_tracks_clipping_and_quantization_error_rms() {
    let cfg = BitcrusherConfig {
        bit_depth: 3.0,
        downsample_factor: 2.0,
        input_drive_gain: 4.0,
        dither_mode: DitherMode::None,
        dc_block_enabled: false,
        ..BitcrusherConfig::default()
    };
    let mut proc = match BitcrusherProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf = [0.5, 0.5, -0.5, -0.5, 0.13, 0.13, -0.07, -0.07];
    proc.process_block_in_place(&mut buf);
    let t = proc.telemetry();
    assert_eq!(t.samples_processed, 8);
    assert_eq!(t.hold_updates, 4);
    assert!(t.clip_events >= 2);
    assert!(t.quantization_error_rms() > 0.0);
    assert!(t.peak_input_abs >= 0.5);
    assert!(t.peak_output_abs <= 1.0);
    proc.reset_telemetry();
    assert_eq!(proc.telemetry().samples_processed, 0);
    assert_eq!(proc.telemetry().quantization_error_rms(), 0.0);
}
