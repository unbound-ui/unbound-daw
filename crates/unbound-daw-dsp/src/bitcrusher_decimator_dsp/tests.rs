use super::*;

#[test]
fn config_validation_rejects_invalid_ranges() {
    let mut cfg = BitcrusherConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 100.0;
    assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidSampleRate));
    cfg = BitcrusherConfig::default();

    cfg.bit_depth = 0.5;
    assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidBitDepth));
    cfg = BitcrusherConfig::default();

    cfg.downsample_factor = 0.0;
    assert_eq!(
        cfg.validate(),
        Err(BitcrusherError::InvalidDownsampleFactor)
    );
    cfg = BitcrusherConfig::default();

    cfg.jitter = 1.5;
    assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidJitter));
    cfg = BitcrusherConfig::default();

    cfg.drive = 0.0;
    assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidDrive));
    cfg = BitcrusherConfig::default();

    cfg.dither_amount = 3.0;
    assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidDitherAmount));
    cfg = BitcrusherConfig::default();

    cfg.pre_filter_cutoff_hz = 40_000.0;
    assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidPreFilterCutoff));
    cfg = BitcrusherConfig::default();

    cfg.post_filter_cutoff_hz = 5.0;
    assert_eq!(
        cfg.validate(),
        Err(BitcrusherError::InvalidPostFilterCutoff)
    );
    cfg = BitcrusherConfig::default();

    cfg.mix = -0.1;
    assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidMix));
    cfg = BitcrusherConfig::default();

    cfg.output_gain = 10.0;
    assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidOutputGain));
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let all = [
        BitcrusherError::InvalidSampleRate,
        BitcrusherError::InvalidBitDepth,
        BitcrusherError::InvalidDownsampleFactor,
        BitcrusherError::InvalidJitter,
        BitcrusherError::InvalidDrive,
        BitcrusherError::InvalidDitherAmount,
        BitcrusherError::InvalidPreFilterCutoff,
        BitcrusherError::InvalidPostFilterCutoff,
        BitcrusherError::InvalidMix,
        BitcrusherError::InvalidOutputGain,
        BitcrusherError::NonFiniteSample,
    ];
    for err in all {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn bypass_returns_input_unchanged() {
    let cfg = BitcrusherConfig {
        bypass: true,
        bit_depth: 2.0,
        downsample_factor: 16.0,
        ..BitcrusherConfig::default()
    };
    let mut dsp = match BitcrusherDecimatorDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let samples = [0.0, 0.25, -0.5, 0.75, -0.125];
    for s in samples {
        assert_eq!(dsp.process_sample(0, s), Ok(s));
    }
    assert_eq!(dsp.telemetry().sample_count, 5);
}

#[test]
fn non_finite_sample_returns_error() {
    let mut dsp = match BitcrusherDecimatorDsp::new(BitcrusherConfig::default()) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    assert_eq!(
        dsp.process_sample(0, f32::NAN),
        Err(BitcrusherError::NonFiniteSample)
    );
    assert_eq!(
        dsp.process_sample(1, f32::INFINITY),
        Err(BitcrusherError::NonFiniteSample)
    );
    assert_eq!(
        dsp.process_sample(0, f32::NEG_INFINITY),
        Err(BitcrusherError::NonFiniteSample)
    );
}

#[test]
fn bit_depth_quantization_reduces_distinct_levels() {
    let cfg = BitcrusherConfig {
        bit_depth: 3.0,
        downsample_factor: 1.0,
        dc_block: false,
        pre_clip_mode: PreClipMode::HardClip,
        quantize_mode: QuantizeMode::MidTread,
        ..BitcrusherConfig::default()
    };
    let mut dsp = match BitcrusherDecimatorDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut out = [0.0f32; 64];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = ((i as f32) / 31.5) - 1.0;
    }
    assert!(dsp.process_mono_in_place(&mut out).is_ok());
    let mut unique = [0.0f32; 32];
    let mut unique_len = 0usize;
    for v in out {
        let mut seen = false;
        for u in unique.iter().take(unique_len) {
            if abs_f32(*u - v) < 1.0e-5 {
                seen = true;
                break;
            }
        }
        if !seen && unique_len < unique.len() {
            unique[unique_len] = v;
            unique_len += 1;
        }
    }
    assert!(unique_len <= 9);
    assert!(dsp.telemetry().quantization_error_rms() > 0.0);
}

#[test]
fn sample_and_hold_decimator_holds_values_across_factor() {
    let cfg = BitcrusherConfig {
        bit_depth: 24.0,
        downsample_factor: 4.0,
        dc_block: false,
        hold_mode: HoldMode::SampleAndHold,
        pre_clip_mode: PreClipMode::HardClip,
        ..BitcrusherConfig::default()
    };
    let mut dsp = match BitcrusherDecimatorDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut buf = [0.0f32; 16];
    for (i, v) in buf.iter_mut().enumerate() {
        *v = (i as f32 + 1.0) * 0.05;
    }
    assert!(dsp.process_mono_in_place(&mut buf).is_ok());
    assert_eq!(buf[0], buf[1]);
    assert_eq!(buf[1], buf[2]);
    assert_eq!(dsp.telemetry().hold_transitions, 4);
}

#[test]
fn presets_validate_and_process_stereo_deterministically() {
    let presets = [
        BitcrusherConfig::lo_fi_vintage(),
        BitcrusherConfig::chiptune_8bit(),
        BitcrusherConfig::gritty_drum_crush(),
    ];
    for cfg in presets {
        assert!(cfg.validate().is_ok());
        let mut a = match BitcrusherDecimatorDsp::new(cfg) {
            Ok(d) => d,
            Err(_) => return assert!(false),
        };
        let mut b = match BitcrusherDecimatorDsp::new(cfg) {
            Ok(d) => d,
            Err(_) => return assert!(false),
        };
        let mut la = [0.2f32, -0.4, 0.8, -0.9, 0.5, -0.1, 0.3, -0.7];
        let mut ra = [-0.2f32, 0.4, -0.8, 0.9, -0.5, 0.1, -0.3, 0.7];
        let mut lb = la;
        let mut rb = ra;
        assert!(a.process_stereo_in_place(&mut la, &mut ra).is_ok());
        assert!(b.process_stereo_in_place(&mut lb, &mut rb).is_ok());
        assert_eq!(la, lb);
        assert_eq!(ra, rb);
        for v in la.iter().chain(ra.iter()) {
            assert!(v.is_finite());
            assert!(abs_f32(*v) <= 1.0);
        }
    }
}

#[test]
fn reset_and_update_config_restore_clean_state() {
    let cfg = BitcrusherConfig::lo_fi_vintage();
    let mut dsp = match BitcrusherDecimatorDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut buf = [0.5f32; 16];
    assert!(dsp.process_mono_in_place(&mut buf).is_ok());
    assert!(dsp.telemetry().sample_count == 16);
    dsp.reset();
    assert_eq!(dsp.telemetry().sample_count, 0);
    assert_eq!(dsp.telemetry().output_peak, 0.0);

    let mut next_cfg = BitcrusherConfig::chiptune_8bit();
    next_cfg.sample_rate_hz = 44_100.0;
    assert!(dsp.update_config(next_cfg).is_ok());
    assert_eq!(dsp.config().sample_rate_hz, 44_100.0);
    assert_eq!(
        BitcrusherTelemetry::effective_sample_rate(48_000.0, 4.0),
        12_000.0
    );
}
