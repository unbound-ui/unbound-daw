use super::{
    CarrierWaveform, HilbertAllpassPair, ModulationMode, RingModConfig, RingModError,
    RingModHilbertSsbProcessor, goertzel_power, sin_cos_f64, tanh_soft, wrap_phase,
};

const SR: f64 = 48_000.0;
const TAU: f64 = core::f64::consts::TAU;

fn make_sine_buffer(len: usize, freq_hz: f64, amp: f32) -> [f32; 4096] {
    let mut buf = [0.0f32; 4096];
    let n = if len > 4096 { 4096 } else { len };
    for (idx, dst) in buf[..n].iter_mut().enumerate() {
        let phase = TAU * freq_hz * (idx as f64) / SR;
        *dst = amp * (sin_cos_f64(phase).0 as f32);
    }
    buf
}

#[test]
fn trig_helpers_accuracy() {
    let samples = [
        -10.0, -3.14159, -1.5, 0.0, 0.785398, 1.570796, 3.14159, 9.42477,
    ];
    for &x in &samples {
        let (s, c) = sin_cos_f64(x);
        let norm = s * s + c * c;
        assert!((norm - 1.0).abs() < 1e-10);
        let w = wrap_phase(x);
        assert!(w > -core::f64::consts::PI && w <= core::f64::consts::PI);
    }
    assert!((sin_cos_f64(0.0).0).abs() < 1e-12);
    assert!((sin_cos_f64(0.0).1 - 1.0).abs() < 1e-12);
    assert!((tanh_soft(0.0)).abs() < 1e-12);
    assert!(tanh_soft(10.0) > 0.99 && tanh_soft(10.0) <= 1.01);
}

#[test]
fn config_validation_and_chinese_errors() {
    assert_eq!(
        RingModConfig::default_for_sample_rate(0.0),
        Err(RingModError::InvalidSampleRate)
    );
    assert!(RingModError::InvalidSampleRate.message().contains("采样率"));
    assert!(
        RingModError::InvalidCarrierFreq
            .message()
            .contains("载波频率")
    );
    assert!(RingModError::InvalidMix.message().contains("干湿比"));
    assert!(RingModError::InvalidDrive.message().contains("驱动量"));
    assert!(RingModError::InvalidFeedback.message().contains("反馈"));
    assert!(RingModError::InvalidLfoRate.message().contains("调制速率"));
    assert!(RingModError::InvalidLfoDepth.message().contains("调制深度"));
    assert!(
        RingModError::InvalidBufferLength
            .message()
            .contains("缓冲区长度")
    );
    assert!(RingModError::NonFiniteSample.message().contains("非有限"));

    let mut cfg = match RingModConfig::default_for_sample_rate(SR) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.carrier_freq_hz = 25_000.0;
    assert_eq!(cfg.validate(), Err(RingModError::InvalidCarrierFreq));

    cfg.carrier_freq_hz = 220.0;
    cfg.mix = 1.2;
    assert_eq!(cfg.validate(), Err(RingModError::InvalidMix));

    cfg.mix = 1.0;
    cfg.drive = 5.0;
    assert_eq!(cfg.validate(), Err(RingModError::InvalidDrive));

    cfg.drive = 1.0;
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(RingModError::InvalidFeedback));

    cfg.feedback = 0.0;
    cfg.lfo_rate_hz = 80.0;
    assert_eq!(cfg.validate(), Err(RingModError::InvalidLfoRate));

    cfg.lfo_rate_hz = 1.0;
    cfg.lfo_depth = -0.1;
    assert_eq!(cfg.validate(), Err(RingModError::InvalidLfoDepth));
}

#[test]
fn hilbert_pair_quadrature_orthogonality() {
    let mut hilbert = HilbertAllpassPair::new();
    let freqs = [200.0, 1_000.0, 4_000.0];
    for &freq in &freqs {
        hilbert.reset();
        let mut dot = 0.0f64;
        let mut ei = 0.0f64;
        let mut eq = 0.0f64;
        for idx in 0..2400 {
            let x = sin_cos_f64(TAU * freq * (idx as f64) / SR).0;
            let (i_val, q_val) = hilbert.process(x);
            if idx >= 800 {
                dot += i_val * q_val;
                ei += i_val * i_val;
                eq += q_val * q_val;
            }
        }
        let corr = dot / (ei * eq).sqrt();
        assert!(corr.abs() < 0.03);
        let gain_ratio = (ei / eq).sqrt();
        assert!((gain_ratio - 1.0).abs() < 0.02);
    }
}

#[test]
fn ring_mod_produces_sum_and_difference_sidebands() {
    let mut cfg = match RingModConfig::default_for_sample_rate(SR) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.carrier_freq_hz = 300.0;
    cfg.mode = ModulationMode::RingMod;
    cfg.dc_block_enabled = false;
    let mut proc = match RingModHilbertSsbProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let input = make_sine_buffer(2400, 1_000.0, 0.8);
    let mut output = [0.0f32; 2400];
    assert_eq!(proc.process_block(&input[..2400], &mut output), Ok(()));

    let steady = &output[480..2400];
    let p_sum = goertzel_power(steady, SR, 1_300.0);
    let p_diff = goertzel_power(steady, SR, 700.0);
    let p_orig = goertzel_power(steady, SR, 1_000.0);

    assert!(p_sum > 0.03);
    assert!(p_diff > 0.03);
    assert!(p_sum / (p_orig + 1e-12) > 100.0);
    assert!(p_diff / (p_orig + 1e-12) > 100.0);
}

#[test]
fn ssb_upper_suppresses_lower_sideband() {
    let mut cfg = match RingModConfig::default_for_sample_rate(SR) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.carrier_freq_hz = 250.0;
    cfg.mode = ModulationMode::SsbUpper;
    cfg.dc_block_enabled = false;
    let mut proc = match RingModHilbertSsbProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let input = make_sine_buffer(3000, 1_000.0, 0.8);
    let mut output = [0.0f32; 3000];
    assert_eq!(proc.process_block(&input[..3000], &mut output), Ok(()));

    let steady = &output[1080..3000];
    let p_upper = goertzel_power(steady, SR, 1_250.0);
    let p_lower = goertzel_power(steady, SR, 750.0);
    assert!(p_upper > 0.1);
    assert!(p_upper / (p_lower + 1e-12) > 500.0);
}

#[test]
fn ssb_lower_suppresses_upper_sideband() {
    let mut cfg = match RingModConfig::default_for_sample_rate(SR) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.carrier_freq_hz = 250.0;
    cfg.mode = ModulationMode::SsbLower;
    cfg.dc_block_enabled = false;
    let mut proc = match RingModHilbertSsbProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let input = make_sine_buffer(3000, 1_000.0, 0.8);
    let mut output = [0.0f32; 3000];
    assert_eq!(proc.process_block(&input[..3000], &mut output), Ok(()));

    let steady = &output[1080..3000];
    let p_upper = goertzel_power(steady, SR, 1_250.0);
    let p_lower = goertzel_power(steady, SR, 750.0);
    assert!(p_lower > 0.1);
    assert!(p_lower / (p_upper + 1e-12) > 500.0);
}

#[test]
fn ssb_bipolar_tracks_carrier_sign() {
    let mut cfg = match RingModConfig::default_for_sample_rate(SR) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.carrier_freq_hz = -250.0;
    cfg.mode = ModulationMode::SsbBipolar;
    cfg.dc_block_enabled = false;
    let mut proc = match RingModHilbertSsbProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let input = make_sine_buffer(3000, 1_000.0, 0.8);
    let mut output = [0.0f32; 3000];
    assert_eq!(proc.process_block(&input[..3000], &mut output), Ok(()));

    let steady = &output[1080..3000];
    let p_upper = goertzel_power(steady, SR, 1_250.0);
    let p_lower = goertzel_power(steady, SR, 750.0);
    assert!(p_lower / (p_upper + 1e-12) > 500.0);
}

#[test]
fn diode_am_waveforms_and_lfo_stay_finite() {
    let modes = [
        ModulationMode::AmplitudeMod,
        ModulationMode::DiodeRingMod,
        ModulationMode::RingMod,
    ];
    let waves = [
        CarrierWaveform::Sine,
        CarrierWaveform::Triangle,
        CarrierWaveform::SquareSoft,
        CarrierWaveform::SawSoft,
    ];
    let input = make_sine_buffer(512, 440.0, 0.6);

    for &mode in &modes {
        for &waveform in &waves {
            let mut cfg = match RingModConfig::default_for_sample_rate(SR) {
                Ok(c) => c,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
            cfg.mode = mode;
            cfg.waveform = waveform;
            cfg.drive = 2.0;
            cfg.feedback = 0.25;
            cfg.lfo_rate_hz = 2.5;
            cfg.lfo_depth = 0.4;
            cfg.stereo_phase_offset_rad = core::f64::consts::FRAC_PI_2;
            let mut proc = match RingModHilbertSsbProcessor::new(cfg) {
                Ok(p) => p,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
            let mut out_l = [0.0f32; 512];
            let mut out_r = [0.0f32; 512];
            assert_eq!(
                proc.process_stereo_block(&input[..512], &input[..512], &mut out_l, &mut out_r),
                Ok(())
            );
            for idx in 0..512 {
                assert!(out_l[idx].is_finite());
                assert!(out_r[idx].is_finite());
                assert!(out_l[idx].abs() < 4.0);
                assert!(out_r[idx].abs() < 4.0);
            }
            assert_eq!(proc.stats().processed_frames, 512);
        }
    }
}

#[test]
fn non_finite_and_mismatched_buffers_rejected() {
    let cfg = match RingModConfig::default_for_sample_rate(SR) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut proc = match RingModHilbertSsbProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        proc.process_sample(f32::NAN),
        Err(RingModError::NonFiniteSample)
    );
    assert_eq!(
        proc.process_stereo_sample(0.1, f32::INFINITY),
        Err(RingModError::NonFiniteSample)
    );
    let mut out = [0.0f32; 2];
    assert_eq!(
        proc.process_block(&[0.0], &mut out),
        Err(RingModError::InvalidBufferLength)
    );
    let mut empty = [0.0f32; 0];
    assert_eq!(
        proc.process_in_place_mono(&mut empty),
        Err(RingModError::InvalidBufferLength)
    );
}

#[test]
fn dry_bypass_preserves_signal_and_reset_clears_stats() {
    let mut cfg = match RingModConfig::default_for_sample_rate(SR) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.mix = 0.0;
    let mut proc = match RingModHilbertSsbProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf = [0.1f32, -0.25, 0.5, -0.75];
    let orig = buf;
    assert_eq!(proc.process_in_place_mono(&mut buf), Ok(()));
    for idx in 0..4 {
        assert!((buf[idx] - orig[idx]).abs() < 1e-6);
    }
    assert_eq!(proc.stats().processed_frames, 4);
    proc.reset();
    assert_eq!(proc.stats().processed_frames, 0);
    assert_eq!(proc.stats().input_peak, 0.0);
}
