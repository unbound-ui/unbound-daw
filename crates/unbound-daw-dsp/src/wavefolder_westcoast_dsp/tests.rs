use super::{
    BiasCompensationMode, OversampleMode, WavefolderConfig, WavefolderError, WavefolderPreset,
    WavefolderTopology, WavefolderWestcoastDsp, abs_f32, sin_f32, sine_fold, static_transfer,
    triangle_fold,
};
use core::f32::consts::{PI, TAU};

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn test_error_messages_are_chinese() {
    let errors = [
        WavefolderError::InvalidSampleRate,
        WavefolderError::InvalidDriveDb,
        WavefolderError::InvalidFoldAmount,
        WavefolderError::InvalidStages,
        WavefolderError::InvalidSymmetryBias,
        WavefolderError::InvalidStereoOffset,
        WavefolderError::InvalidMix,
        WavefolderError::InvalidOutputTrimDb,
        WavefolderError::InvalidPostLowpassHz,
        WavefolderError::InvalidDcBlockHz,
        WavefolderError::InvalidSmoothingMs,
        WavefolderError::InvalidStereoBufferLength,
        WavefolderError::InvalidInterleavedBufferLength,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(contains_cjk(msg));
    }
}

#[test]
fn test_config_validation_rejects_out_of_range() {
    let mut cfg = WavefolderConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(WavefolderError::InvalidSampleRate));

    let mut cfg = WavefolderConfig::default();
    cfg.drive_db = 48.0;
    assert_eq!(cfg.validate(), Err(WavefolderError::InvalidDriveDb));

    let mut cfg = WavefolderConfig::default();
    cfg.fold_amount = -0.1;
    assert_eq!(cfg.validate(), Err(WavefolderError::InvalidFoldAmount));

    let mut cfg = WavefolderConfig::default();
    cfg.stages = 0;
    assert_eq!(cfg.validate(), Err(WavefolderError::InvalidStages));

    let mut cfg = WavefolderConfig::default();
    cfg.symmetry_bias = 1.5;
    assert_eq!(cfg.validate(), Err(WavefolderError::InvalidSymmetryBias));

    let mut cfg = WavefolderConfig::default();
    cfg.mix = 1.2;
    assert_eq!(cfg.validate(), Err(WavefolderError::InvalidMix));

    let mut cfg = WavefolderConfig::default();
    cfg.post_lowpass_hz = 24_000.0;
    assert_eq!(cfg.validate(), Err(WavefolderError::InvalidPostLowpassHz));

    let mut cfg = WavefolderConfig::default();
    cfg.dc_block_hz = 2.0;
    assert_eq!(cfg.validate(), Err(WavefolderError::InvalidDcBlockHz));

    let mut cfg = WavefolderConfig::default();
    cfg.smoothing_ms = -1.0;
    assert_eq!(cfg.validate(), Err(WavefolderError::InvalidSmoothingMs));
}

#[test]
fn test_all_presets_valid_and_bounded() {
    let presets = [
        WavefolderPreset::GentleWarmth,
        WavefolderPreset::BuchlaSine,
        WavefolderPreset::SergeTriangle,
        WavefolderPreset::LockhartBite,
        WavefolderPreset::AsymmetricHarmonic,
    ];
    for preset in presets {
        let mut dsp = match WavefolderWestcoastDsp::from_preset(preset, 48_000.0) {
            Ok(d) => d,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let mut peak = 0.0f32;
        for n in 0..256 {
            let phase = TAU * 220.0 * (n as f32) / 48_000.0;
            let sample = 0.8 * sin_f32(phase);
            let out = dsp.process_sample_mono(sample);
            assert!(out.is_finite());
            let a = abs_f32(out);
            if a > peak {
                peak = a;
            }
        }
        assert!(peak > 0.05);
        assert!(peak <= 2.5);
    }
}

#[test]
fn test_sine_and_triangle_fold_identities() {
    assert!(abs_f32(sine_fold(0.0)) < 1.0e-5);
    assert!(abs_f32(sine_fold(1.0) - 1.0) < 1.0e-4);
    assert!(abs_f32(sine_fold(2.0)) < 1.0e-4);
    assert!(abs_f32(sine_fold(-1.0) + 1.0) < 1.0e-4);
    assert!(abs_f32(sine_fold(3.0) + 1.0) < 1.0e-4);

    assert!(abs_f32(triangle_fold(0.0)) < 1.0e-5);
    assert!(abs_f32(triangle_fold(0.5) - 0.5) < 1.0e-5);
    assert!(abs_f32(triangle_fold(1.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(triangle_fold(1.5) - 0.5) < 1.0e-5);
    assert!(abs_f32(triangle_fold(2.0)) < 1.0e-5);
    assert!(abs_f32(triangle_fold(-1.0) + 1.0) < 1.0e-5);
}

#[test]
fn test_zero_bias_is_odd_symmetric() {
    let topologies = [
        WavefolderTopology::SineFold,
        WavefolderTopology::TriangleFold,
        WavefolderTopology::LockhartCell,
        WavefolderTopology::HybridSineTri,
    ];
    for topo in topologies {
        for i in 1..20 {
            let x = (i as f32) * 0.1;
            let pos = static_transfer(x, topo, 1.5, 1.8, 2, 0.0);
            let neg = static_transfer(-x, topo, 1.5, 1.8, 2, 0.0);
            assert!(abs_f32(pos + neg) < 1.0e-3);
        }
    }
}

#[test]
fn test_nonzero_bias_introduces_even_asymmetry() {
    let pos = static_transfer(0.4, WavefolderTopology::SineFold, 1.5, 1.5, 1, 0.35);
    let neg = static_transfer(-0.4, WavefolderTopology::SineFold, 1.5, 1.5, 1, 0.35);
    assert!(abs_f32(pos + neg) > 0.05);
}

#[test]
fn test_dc_blocker_attenuates_bias_offset() {
    let cfg = WavefolderConfig {
        sample_rate_hz: 48_000.0,
        topology: WavefolderTopology::SineFold,
        oversample: OversampleMode::TwoX,
        bias_compensation: BiasCompensationMode::DcBlock,
        drive_db: 0.0,
        fold_amount: 0.5,
        stages: 1,
        symmetry_bias: 0.6,
        stereo_bias_offset: 0.0,
        mix: 1.0,
        output_trim_db: 0.0,
        post_lowpass_hz: 16_000.0,
        dc_block_hz: 40.0,
        smoothing_ms: 0.0,
        bypass: false,
    };
    let mut dsp = match WavefolderWestcoastDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut tail_sum = 0.0f32;
    let total = 4_000usize;
    let tail = 500usize;
    for n in 0..total {
        let out = dsp.process_sample_mono(0.0);
        if n >= total - tail {
            tail_sum += out;
        }
    }
    let avg = tail_sum / (tail as f32);
    assert!(abs_f32(avg) < 0.05);
}

#[test]
fn test_bypass_passes_through_input() {
    let mut cfg = WavefolderConfig::default();
    cfg.bypass = true;
    let mut dsp = match WavefolderWestcoastDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut left = [0.2f32, -0.5, 0.75, 0.0];
    let mut right = [-0.1f32, 0.4, -0.8, 0.3];
    let orig_l = left;
    let orig_r = right;
    let res = dsp.process_block_stereo(&mut left, &mut right);
    assert_eq!(res, Ok(()));
    assert_eq!(left, orig_l);
    assert_eq!(right, orig_r);
}

#[test]
fn test_non_finite_input_is_sanitized() {
    let mut dsp = match WavefolderWestcoastDsp::new(WavefolderConfig::default()) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let out_nan = dsp.process_sample_mono(f32::NAN);
    let out_inf = dsp.process_sample_mono(f32::INFINITY);
    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());
    assert_eq!(dsp.telemetry().non_finite_sanitized_count, 2);
}

#[test]
fn test_stereo_bias_offset_decorrelates_channels() {
    let cfg = WavefolderConfig {
        stereo_bias_offset: 0.25,
        smoothing_ms: 0.0,
        fold_amount: 2.0,
        drive_db: 6.0,
        ..WavefolderConfig::default()
    };
    let mut dsp = match WavefolderWestcoastDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut diff_energy = 0.0f32;
    for n in 0..128 {
        let s = 0.7 * sin_f32(PI * 0.05 * (n as f32));
        let (l, r) = dsp.process_frame_stereo(s, s);
        diff_energy += abs_f32(l - r);
    }
    assert!(diff_energy > 1.0);
}

#[test]
fn test_interleaved_block_length_check() {
    let mut dsp = match WavefolderWestcoastDsp::new(WavefolderConfig::default()) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut odd_buf = [0.1f32, 0.2, 0.3];
    assert_eq!(
        dsp.process_block_interleaved_stereo(&mut odd_buf),
        Err(WavefolderError::InvalidInterleavedBufferLength)
    );
    let mut left = [0.1f32, 0.2];
    let mut right = [0.3f32];
    assert_eq!(
        dsp.process_block_stereo(&mut left, &mut right),
        Err(WavefolderError::InvalidStereoBufferLength)
    );
}
