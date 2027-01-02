use super::{
    BarberpoleAllpassNotchPhaser, BarberpoleDirection, BarberpolePhaserConfig, PhaserError,
    WindowShape,
};

fn build_default_phaser() -> Result<BarberpoleAllpassNotchPhaser, PhaserError> {
    BarberpoleAllpassNotchPhaser::from_defaults(48000.0)
}

#[test]
fn config_validation_accepts_defaults() -> Result<(), PhaserError> {
    let cfg = BarberpolePhaserConfig::default_for_sample_rate(48000.0);
    cfg.validate()?;
    let phaser = BarberpoleAllpassNotchPhaser::new(cfg)?;
    assert_eq!(phaser.config().stage_count, 6);
    assert_eq!(phaser.config().voice_count, 4);
    Ok(())
}

#[test]
fn config_validation_rejects_invalid_parameters() {
    let mut cfg = BarberpolePhaserConfig::default_for_sample_rate(48000.0);

    cfg.sample_rate_hz = 1000.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidSampleRate));
    cfg.sample_rate_hz = 48000.0;

    cfg.min_freq_hz = 5000.0;
    cfg.max_freq_hz = 1000.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidFrequencyRange));
    cfg.min_freq_hz = 160.0;
    cfg.max_freq_hz = 3600.0;

    cfg.stage_count = 3;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidStageCount));
    cfg.stage_count = 14;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidStageCount));
    cfg.stage_count = 6;

    cfg.voice_count = 1;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidVoiceCount));
    cfg.voice_count = 5;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidVoiceCount));
    cfg.voice_count = 4;

    cfg.rate_hz = -0.1;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidRateHz));
    cfg.rate_hz = 0.35;

    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidFeedback));
    cfg.feedback = 0.55;

    cfg.mix = 1.2;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidMix));
    cfg.mix = 0.85;

    cfg.stereo_spread = -0.2;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidStereoSpread));
    cfg.stereo_spread = 0.125;

    cfg.output_gain = 5.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidOutputGain));
}

#[test]
fn error_display_messages_are_non_empty_chinese() {
    let errors = [
        PhaserError::InvalidSampleRate,
        PhaserError::InvalidFrequencyRange,
        PhaserError::InvalidStageCount,
        PhaserError::InvalidVoiceCount,
        PhaserError::InvalidRateHz,
        PhaserError::InvalidFeedback,
        PhaserError::InvalidMix,
        PhaserError::InvalidStereoSpread,
        PhaserError::InvalidOutputGain,
        PhaserError::InvalidChannelLayout,
        PhaserError::NonFiniteInput,
    ];
    for err in errors {
        let mut buf = [0u8; 256];
        let mut written = 0usize;
        struct SliceWriter<'a> {
            buf: &'a mut [u8],
            pos: &'a mut usize,
        }
        impl core::fmt::Write for SliceWriter<'_> {
            fn write_str(&mut self, s: &str) -> core::fmt::Result {
                let bytes = s.as_bytes();
                let end = (*self.pos).saturating_add(bytes.len());
                if end > self.buf.len() {
                    return Err(core::fmt::Error);
                }
                self.buf[*self.pos..end].copy_from_slice(bytes);
                *self.pos = end;
                Ok(())
            }
        }
        let mut writer = SliceWriter {
            buf: &mut buf,
            pos: &mut written,
        };
        let res = core::fmt::write(&mut writer, format_args!("{}", err));
        assert!(res.is_ok());
        assert!(written > 0);
        let text = core::str::from_utf8(&buf[..written]).unwrap_or("");
        assert!(
            text.chars()
                .any(|ch| ch as u32 >= 0x4e00 && ch as u32 <= 0x9fff)
        );
    }
}

#[test]
fn rising_and_falling_directions_move_phase_monotonically() -> Result<(), PhaserError> {
    let mut rising = build_default_phaser()?;
    rising.set_rate_hz(4.0)?;
    rising.set_direction(BarberpoleDirection::Rising);
    let p0 = rising.phase();
    for _ in 0..100 {
        let _ = rising.process_sample_mono(0.0)?;
    }
    let p1 = rising.phase();
    assert!(p1 > p0);

    let mut falling = build_default_phaser()?;
    falling.set_rate_hz(4.0)?;
    falling.set_direction(BarberpoleDirection::Falling);
    let _ = falling.process_sample_mono(0.0)?;
    let pf0 = falling.phase();
    assert!(pf0 > 0.99);
    for _ in 0..100 {
        let _ = falling.process_sample_mono(0.0)?;
    }
    let pf1 = falling.phase();
    assert!(pf1 < pf0);
    Ok(())
}

#[test]
fn window_weights_sum_consistently_and_fade_at_wrap() -> Result<(), PhaserError> {
    let mut cfg = BarberpolePhaserConfig::default_for_sample_rate(48000.0);
    cfg.window_shape = WindowShape::Hann;
    let phaser = BarberpoleAllpassNotchPhaser::new(cfg)?;
    let t = phaser.telemetry();
    assert!(t.voice_weights[0] < 1.0e-5);
    let sum: f32 = t.voice_weights.iter().take(t.voice_count).sum();
    assert!((sum - 2.0).abs() < 1.0e-4);

    let mut sin_cfg = cfg;
    sin_cfg.window_shape = WindowShape::Sinusoidal;
    let sin_phaser = BarberpoleAllpassNotchPhaser::new(sin_cfg)?;
    assert!(sin_phaser.telemetry().voice_weights[0] < 1.0e-5);

    let mut tri_cfg = cfg;
    tri_cfg.window_shape = WindowShape::Triangular;
    let tri_phaser = BarberpoleAllpassNotchPhaser::new(tri_cfg)?;
    assert!(tri_phaser.telemetry().voice_weights[0] < 1.0e-5);
    Ok(())
}

#[test]
fn dry_mix_zero_passes_signal_through_unchanged() -> Result<(), PhaserError> {
    let mut phaser = build_default_phaser()?;
    phaser.set_mix(0.0)?;
    phaser.set_output_gain(1.0)?;
    let inputs = [0.0, 0.25, -0.5, 0.75, -0.125];
    for sample in inputs {
        let out = phaser.process_sample_mono(sample)?;
        assert!((out - sample).abs() < 1.0e-6);
    }
    Ok(())
}

#[test]
fn allpass_notch_creates_deep_attenuation_at_cutoff() -> Result<(), PhaserError> {
    let mut cfg = BarberpolePhaserConfig::default_for_sample_rate(48000.0);
    cfg.stage_count = 2;
    cfg.mix = 1.0;
    cfg.inverted_notch = false;
    cfg.min_freq_hz = 250.0;
    cfg.max_freq_hz = 4000.0;
    let phaser = BarberpoleAllpassNotchPhaser::new(cfg)?;
    let cutoff = phaser.estimate_notch_hz(0).unwrap_or(0.0);
    assert!((cutoff - 250.0).abs() < 1.0);
    let notch_mag = phaser.magnitude_response_at(250.0, 0.0);
    let dc_mag = phaser.magnitude_response_at(20.0, 0.0);
    assert!(notch_mag < 0.05);
    assert!(dc_mag > 0.85);
    Ok(())
}

#[test]
fn stereo_spread_produces_distinct_left_and_right_outputs() -> Result<(), PhaserError> {
    let mut phaser = build_default_phaser()?;
    phaser.set_stereo_spread(0.125)?;
    let mut diff_acc = 0.0f32;
    for i in 0..256 {
        let x = ((i as f32) * 0.17).sin() * 0.5;
        let (l, r) = phaser.process_sample_stereo(x, x)?;
        assert!(l.is_finite());
        assert!(r.is_finite());
        diff_acc += (l - r).abs();
    }
    assert!(diff_acc > 0.1);
    Ok(())
}

#[test]
fn high_feedback_remains_bounded_and_finite() -> Result<(), PhaserError> {
    let mut phaser = build_default_phaser()?;
    phaser.set_feedback(0.95)?;
    phaser.set_rate_hz(1.5)?;
    for i in 0..4096 {
        let x = if i % 64 == 0 { 1.0 } else { -0.05 };
        let y = phaser.process_sample_mono(x)?;
        assert!(y.is_finite());
        assert!(y.abs() < 4.0);
    }
    let t = phaser.telemetry();
    assert_eq!(t.processed_frames, 4096);
    assert!(t.peak_output_abs.is_finite());
    assert!(t.feedback_energy.is_finite());
    Ok(())
}

#[test]
fn block_processing_validates_layout_and_matches_sample_api() -> Result<(), PhaserError> {
    let mut phaser = build_default_phaser()?;
    let mut left = [0.1f32; 8];
    let mut right = [0.1f32; 7];
    assert_eq!(
        phaser.process_block_stereo(&mut left, &mut right),
        Err(PhaserError::InvalidChannelLayout)
    );

    let mut interleaved_bad = [0.0f32; 5];
    assert_eq!(
        phaser.process_block_interleaved(&mut interleaved_bad, 2),
        Err(PhaserError::InvalidChannelLayout)
    );
    assert_eq!(
        phaser.process_block_interleaved(&mut interleaved_bad, 3),
        Err(PhaserError::InvalidChannelLayout)
    );

    let mut p_sample = build_default_phaser()?;
    let mut p_block = build_default_phaser()?;
    let mut buf = [0.2f32, -0.3, 0.4, -0.1, 0.0, 0.5, -0.25, 0.15];
    let mut ref_out = [0.0f32; 8];
    for i in 0..buf.len() {
        ref_out[i] = p_sample.process_sample_mono(buf[i])?;
    }
    p_block.process_block_mono(&mut buf)?;
    for i in 0..buf.len() {
        assert!((buf[i] - ref_out[i]).abs() < 1.0e-6);
    }
    Ok(())
}

#[test]
fn rejects_non_finite_inputs() -> Result<(), PhaserError> {
    let mut phaser = build_default_phaser()?;
    assert_eq!(
        phaser.process_sample_mono(f32::NAN),
        Err(PhaserError::NonFiniteInput)
    );
    assert_eq!(
        phaser.process_sample_mono(f32::INFINITY),
        Err(PhaserError::NonFiniteInput)
    );
    assert_eq!(
        phaser.process_sample_stereo(0.0, f32::NEG_INFINITY),
        Err(PhaserError::NonFiniteInput)
    );
    Ok(())
}

#[test]
fn reset_clears_state_and_telemetry() -> Result<(), PhaserError> {
    let mut phaser = build_default_phaser()?;
    for i in 0..128 {
        let _ = phaser.process_sample_mono((i as f32) * 0.005)?;
    }
    assert!(phaser.telemetry().processed_frames > 0);
    phaser.reset();
    let t = phaser.telemetry();
    assert_eq!(t.processed_frames, 0);
    assert_eq!(t.lfo_phase, 0.0);
    assert_eq!(t.peak_output_abs, 0.0);
    assert_eq!(t.feedback_energy, 0.0);
    Ok(())
}

#[test]
fn inverted_notch_swaps_response_polarity() -> Result<(), PhaserError> {
    let mut cfg = BarberpolePhaserConfig::default_for_sample_rate(48000.0);
    cfg.stage_count = 2;
    cfg.mix = 1.0;
    cfg.min_freq_hz = 250.0;
    cfg.max_freq_hz = 4000.0;
    cfg.inverted_notch = false;
    let normal = BarberpoleAllpassNotchPhaser::new(cfg)?;
    cfg.inverted_notch = true;
    let inverted = BarberpoleAllpassNotchPhaser::new(cfg)?;
    let n_notch = normal.magnitude_response_at(250.0, 0.0);
    let i_notch = inverted.magnitude_response_at(250.0, 0.0);
    assert!(n_notch < 0.1);
    assert!(i_notch > 0.85);
    Ok(())
}
