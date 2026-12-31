use super::*;

fn dft_magnitude(samples: &[f32], freq_hz: f64, sample_rate: f64) -> f64 {
    let mut re = 0.0f64;
    let mut im = 0.0f64;
    let omega = TAU_F64 * freq_hz / sample_rate;
    let mut idx = 0usize;
    while idx < samples.len() {
        let (s, c) = sin_cos_approx(omega * (idx as f64));
        let v = samples[idx] as f64;
        re += v * c;
        im -= v * s;
        idx += 1;
    }
    (re * re + im * im).sqrt() / (samples.len() as f64)
}

#[test]
fn test_default_config_valid() {
    let cfg = RingModConfig::default();
    assert!(cfg.validate().is_ok());
    let shifter = RingModFreqShifter::new(cfg);
    assert!(shifter.is_ok());
}

#[test]
fn test_invalid_configs_chinese_messages() {
    let mut cfg = RingModConfig::default();

    cfg.sample_rate = 100.0;
    assert_eq!(cfg.validate().err(), Some(RingModError::InvalidSampleRate));
    assert!(RingModError::InvalidSampleRate.message().contains("采样率"));

    cfg = RingModConfig::default();
    cfg.frequency_hz = 30_000.0;
    assert_eq!(cfg.validate().err(), Some(RingModError::InvalidFrequency));
    assert!(
        RingModError::InvalidFrequency
            .message()
            .contains("调制频率")
    );

    cfg = RingModConfig::default();
    cfg.stereo_offset_hz = 3_000.0;
    assert_eq!(
        cfg.validate().err(),
        Some(RingModError::InvalidStereoOffset)
    );
    assert!(
        RingModError::InvalidStereoOffset
            .message()
            .contains("立体声")
    );

    cfg = RingModConfig::default();
    cfg.lfo_rate_hz = 100.0;
    assert_eq!(cfg.validate().err(), Some(RingModError::InvalidLfoRate));
    assert!(RingModError::InvalidLfoRate.message().contains("低频振荡"));

    cfg = RingModConfig::default();
    cfg.lfo_depth_hz = -1.0;
    assert_eq!(cfg.validate().err(), Some(RingModError::InvalidLfoDepth));
    assert!(RingModError::InvalidLfoDepth.message().contains("深度"));

    cfg = RingModConfig::default();
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate().err(), Some(RingModError::InvalidFeedback));
    assert!(RingModError::InvalidFeedback.message().contains("反馈"));

    cfg = RingModConfig::default();
    cfg.mix = 1.5;
    assert_eq!(cfg.validate().err(), Some(RingModError::InvalidMix));
    assert!(RingModError::InvalidMix.message().contains("干湿比"));

    cfg = RingModConfig::default();
    cfg.output_gain_linear = -0.1;
    assert_eq!(cfg.validate().err(), Some(RingModError::InvalidOutputGain));
    assert!(RingModError::InvalidOutputGain.message().contains("增益"));

    cfg = RingModConfig::default();
    cfg.dc_block_hz = 200.0;
    assert_eq!(cfg.validate().err(), Some(RingModError::InvalidDcBlock));
    assert!(RingModError::InvalidDcBlock.message().contains("直流阻断"));

    cfg = RingModConfig::default();
    cfg.smoothing_ms = 500.0;
    assert_eq!(cfg.validate().err(), Some(RingModError::InvalidSmoothing));
    assert!(RingModError::InvalidSmoothing.message().contains("平滑"));
}

#[test]
fn test_ring_mod_sidebands() {
    let sr = 48_000.0;
    let f_in = 1_000.0;
    let f_mod = 250.0;
    let cfg = RingModConfig {
        sample_rate: sr as f32,
        mode: ModMode::RingMod,
        waveform: CarrierWaveform::Sine,
        frequency_hz: f_mod as f32,
        smoothing_ms: 0.0,
        ..RingModConfig::default()
    };
    let shifter_res = RingModFreqShifter::new(cfg);
    assert!(shifter_res.is_ok());
    let mut shifter = match shifter_res {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(shifter.latency_samples(), 0);

    let mut out = [0.0f32; 4096];
    let mut idx = 0usize;
    while idx < out.len() {
        let (s, _) = sin_cos_approx(TAU_F64 * f_in * (idx as f64) / sr);
        out[idx] = shifter.process_sample_mono(s as f32);
        idx += 1;
    }
    let slice = &out[1024..];
    let mag_sum = dft_magnitude(slice, f_in + f_mod, sr);
    let mag_diff = dft_magnitude(slice, f_in - f_mod, sr);
    let mag_orig = dft_magnitude(slice, f_in, sr);
    assert!(mag_sum > 0.2);
    assert!(mag_diff > 0.2);
    assert!(mag_orig < 0.02);
}

#[test]
fn test_freq_shift_up_suppression() {
    let sr = 48_000.0;
    let f_in = 1_000.0;
    let f_shift = 300.0;
    let cfg = RingModConfig {
        sample_rate: sr as f32,
        mode: ModMode::FreqShiftUp,
        waveform: CarrierWaveform::Sine,
        frequency_hz: f_shift as f32,
        smoothing_ms: 0.0,
        ..RingModConfig::default()
    };
    let mut shifter = match RingModFreqShifter::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(shifter.latency_samples(), 1);

    let mut out = [0.0f32; 4096];
    let mut idx = 0usize;
    while idx < out.len() {
        let (s, _) = sin_cos_approx(TAU_F64 * f_in * (idx as f64) / sr);
        out[idx] = shifter.process_sample_mono(s as f32);
        idx += 1;
    }
    let slice = &out[1024..];
    let mag_up = dft_magnitude(slice, f_in + f_shift, sr);
    let mag_down = dft_magnitude(slice, f_in - f_shift, sr);
    assert!(mag_up > 0.35);
    assert!(mag_up > mag_down * 20.0);
}

#[test]
fn test_freq_shift_down_suppression() {
    let sr = 48_000.0;
    let f_in = 1_000.0;
    let f_shift = 300.0;
    let cfg = RingModConfig {
        sample_rate: sr as f32,
        mode: ModMode::FreqShiftDown,
        waveform: CarrierWaveform::Sine,
        frequency_hz: f_shift as f32,
        smoothing_ms: 0.0,
        ..RingModConfig::default()
    };
    let mut shifter = match RingModFreqShifter::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut out = [0.0f32; 4096];
    let mut idx = 0usize;
    while idx < out.len() {
        let (s, _) = sin_cos_approx(TAU_F64 * f_in * (idx as f64) / sr);
        out[idx] = shifter.process_sample_mono(s as f32);
        idx += 1;
    }
    let slice = &out[1024..];
    let mag_up = dft_magnitude(slice, f_in + f_shift, sr);
    let mag_down = dft_magnitude(slice, f_in - f_shift, sr);
    assert!(mag_down > 0.35);
    assert!(mag_down > mag_up * 20.0);
}

#[test]
fn test_stereo_spread_opposite_shifts() {
    let sr = 48_000.0;
    let f_in = 800.0;
    let f_shift = 200.0;
    let cfg = RingModConfig {
        sample_rate: sr as f32,
        mode: ModMode::FreqShiftStereoSpread,
        frequency_hz: f_shift as f32,
        smoothing_ms: 0.0,
        ..RingModConfig::default()
    };
    let mut shifter = match RingModFreqShifter::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut left = [0.0f32; 4096];
    let mut right = [0.0f32; 4096];
    let mut idx = 0usize;
    while idx < left.len() {
        let (s, _) = sin_cos_approx(TAU_F64 * f_in * (idx as f64) / sr);
        let (ol, or) = shifter.process_sample_stereo(s as f32, s as f32);
        left[idx] = ol;
        right[idx] = or;
        idx += 1;
    }
    let l_up = dft_magnitude(&left[1024..], f_in + f_shift, sr);
    let l_dn = dft_magnitude(&left[1024..], f_in - f_shift, sr);
    let r_up = dft_magnitude(&right[1024..], f_in + f_shift, sr);
    let r_dn = dft_magnitude(&right[1024..], f_in - f_shift, sr);
    assert!(l_up > l_dn * 20.0);
    assert!(r_dn > r_up * 20.0);
}

#[test]
fn test_waveforms_and_lfo_bounded() {
    let waveforms = [
        CarrierWaveform::Sine,
        CarrierWaveform::Triangle,
        CarrierWaveform::Saw,
        CarrierWaveform::SquareSoft,
    ];
    let mut w_idx = 0usize;
    while w_idx < waveforms.len() {
        let cfg = RingModConfig {
            mode: ModMode::RingMod,
            waveform: waveforms[w_idx],
            frequency_hz: 180.0,
            lfo_rate_hz: 4.0,
            lfo_depth_hz: 60.0,
            stereo_offset_hz: 12.0,
            ..RingModConfig::default()
        };
        let mut shifter = match RingModFreqShifter::new(cfg) {
            Ok(s) => s,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let mut idx = 0usize;
        while idx < 512 {
            let (ol, or) = shifter.process_sample_stereo(0.75, -0.5);
            assert!(ol.is_finite() && ol.abs() <= 2.5);
            assert!(or.is_finite() && or.abs() <= 2.5);
            idx += 1;
        }
        w_idx += 1;
    }
}

#[test]
fn test_feedback_stability() {
    let fbs = [-0.95f32, 0.95f32];
    let mut f_idx = 0usize;
    while f_idx < fbs.len() {
        let cfg = RingModConfig {
            mode: ModMode::FreqShiftUp,
            frequency_hz: 50.0,
            feedback: fbs[f_idx],
            mix: 1.0,
            ..RingModConfig::default()
        };
        let mut shifter = match RingModFreqShifter::new(cfg) {
            Ok(s) => s,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let mut idx = 0usize;
        while idx < 2048 {
            let x = if idx == 0 { 1.0 } else { 0.0 };
            let y = shifter.process_sample_mono(x);
            assert!(y.is_finite() && y.abs() < 4.0);
            idx += 1;
        }
        f_idx += 1;
    }
}

#[test]
fn test_reset_determinism_and_sanitize() {
    let cfg = RingModConfig::default();
    let mut shifter = match RingModFreqShifter::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut first = [0.0f32; 64];
    let mut idx = 0usize;
    while idx < first.len() {
        first[idx] = shifter.process_sample_mono(0.5);
        idx += 1;
    }
    shifter.reset();
    assert_eq!(shifter.telemetry().processed_frames, 0);
    idx = 0;
    while idx < first.len() {
        let y = shifter.process_sample_mono(0.5);
        assert_eq!(y, first[idx]);
        idx += 1;
    }

    let safe_nan = shifter.process_sample_mono(f32::NAN);
    let safe_inf = shifter.process_sample_mono(f32::INFINITY);
    assert!(safe_nan.is_finite());
    assert!(safe_inf.is_finite());
}

#[test]
fn test_block_processing_and_mismatch() {
    let cfg = RingModConfig::default();
    let mut s1 = match RingModFreqShifter::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut s2 = match RingModFreqShifter::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut left_blk = [0.25f32; 32];
    let mut right_blk = [-0.25f32; 32];
    assert!(
        s1.process_block_stereo(&mut left_blk, &mut right_blk)
            .is_ok()
    );

    let mut idx = 0usize;
    while idx < 32 {
        let (ol, or) = s2.process_sample_stereo(0.25, -0.25);
        assert_eq!(left_blk[idx], ol);
        assert_eq!(right_blk[idx], or);
        idx += 1;
    }

    let mut short = [0.0f32; 4];
    let mut long = [0.0f32; 5];
    assert_eq!(
        s1.process_block_stereo(&mut short, &mut long).err(),
        Some(RingModError::ChannelLengthMismatch)
    );
    assert!(
        RingModError::ChannelLengthMismatch
            .message()
            .contains("不一致")
    );
}
