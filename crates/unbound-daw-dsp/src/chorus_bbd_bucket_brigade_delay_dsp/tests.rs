use super::{
    BbdBucketChorusConfig, BbdBucketChorusDsp, BbdBucketChorusError, BbdChipProfile,
    BbdChorusPreset, BbdLfoWaveform,
};

#[test]
fn validates_config_and_reports_chinese_errors() {
    let mut bad_rate = BbdBucketChorusConfig::default();
    bad_rate.sample_rate_hz = 1_000.0;
    let err = BbdBucketChorusDsp::new(bad_rate).err();
    assert_eq!(err, Some(BbdBucketChorusError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message_zh().contains("采样率"));
    }

    let mut bad_stages = BbdBucketChorusConfig::default();
    bad_stages.stages = 16;
    assert_eq!(
        BbdBucketChorusDsp::new(bad_stages).err(),
        Some(BbdBucketChorusError::InvalidStages)
    );

    let mut bad_fb = BbdBucketChorusConfig::default();
    bad_fb.feedback = 0.99;
    assert_eq!(
        BbdBucketChorusDsp::new(bad_fb).err(),
        Some(BbdBucketChorusError::InvalidFeedback)
    );

    let mut bad_phase = BbdBucketChorusConfig::default();
    bad_phase.stereo_phase_deg = 220.0;
    assert_eq!(
        BbdBucketChorusDsp::new(bad_phase).err(),
        Some(BbdBucketChorusError::InvalidStereoPhaseDeg)
    );

    let mut bad_mix = BbdBucketChorusConfig::default();
    bad_mix.mix = 1.5;
    assert_eq!(
        BbdBucketChorusDsp::new(bad_mix).err(),
        Some(BbdBucketChorusError::InvalidMix)
    );
}

#[test]
fn stereo_inverted_lfo_produces_wide_decorrelated_output() {
    let mut cfg = BbdBucketChorusConfig::default_with_rate(48_000.0);
    cfg.stereo_phase_deg = 180.0;
    cfg.mod_depth_ms = 3.5;
    cfg.lfo_rate_hz = 1.5;
    cfg.mix = 1.0;
    cfg.lfo_waveform = BbdLfoWaveform::Sine;

    let dsp_res = BbdBucketChorusDsp::new(cfg);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let mut diff_energy = 0.0_f64;
        for i in 0..4_800_usize {
            let t = (i as f64) / 48_000.0;
            let input = super::sin_unit_f64(t * 220.0) as f32 * 0.4;
            let (out_l, out_r) = dsp.process_sample(input, input);
            assert!(out_l.is_finite());
            assert!(out_r.is_finite());
            let d = (out_l - out_r) as f64;
            diff_energy += d * d;
        }
        assert!(diff_energy > 1.0);
        let tel = dsp.telemetry();
        assert_eq!(tel.processed_frames, 4_800);
        assert!(tel.left_clock_hz > 10_000.0);
        assert!(tel.right_clock_hz > 10_000.0);
        assert!(tel.anti_alias_effective_hz <= cfg.anti_alias_hz + 1.0);
        assert!(tel.reconstruct_effective_hz <= cfg.reconstruct_hz + 1.0);
    }
}

#[test]
fn reset_is_deterministic_and_bit_exact() {
    let dsp_res = BbdBucketChorusDsp::from_preset(BbdChorusPreset::WarmEnsemble, 44_100.0);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        for i in 0..512_usize {
            let s = ((i as f32) * 0.037).fract_approx() - 0.5;
            let _ = dsp.process_sample(s, -s);
        }
        let first_digest = dsp.telemetry().state_digest;

        dsp.reset();
        assert_eq!(dsp.telemetry().processed_frames, 0);

        for i in 0..512_usize {
            let s = ((i as f32) * 0.037).fract_approx() - 0.5;
            let _ = dsp.process_sample(s, -s);
        }
        let second_digest = dsp.telemetry().state_digest;
        assert_eq!(first_digest, second_digest);
    }
}

#[test]
fn sanitizes_non_finite_inputs_and_handles_buffer_mismatch() {
    let dsp_res = BbdBucketChorusDsp::from_preset(BbdChorusPreset::ClassicStereo, 48_000.0);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let (out_l, out_r) = dsp.process_sample(f32::NAN, f32::INFINITY);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        let (out_l2, out_r2) = dsp.process_sample(f32::NEG_INFINITY, 1.0e-30);
        assert!(out_l2.is_finite());
        assert!(out_r2.is_finite());

        let mut left = [0.1_f32; 64];
        let mut right = [0.1_f32; 32];
        assert_eq!(
            dsp.process_block(&mut left, &mut right).err(),
            Some(BbdBucketChorusError::BufferLengthMismatch)
        );
    }
}

#[test]
fn all_presets_and_profiles_produce_valid_configs_and_labels() {
    let presets = [
        BbdChorusPreset::ClassicStereo,
        BbdChorusPreset::WarmEnsemble,
        BbdChorusPreset::DeepAnalog,
        BbdChorusPreset::SubtleWidth,
        BbdChorusPreset::LushVibrato,
    ];
    for preset in presets {
        assert!(!preset.label_zh().is_empty());
        let dsp_res = BbdBucketChorusDsp::from_preset(preset, 48_000.0);
        assert!(dsp_res.is_ok());
    }

    let profiles = [
        BbdChipProfile::Mn3007Classic,
        BbdChipProfile::Mn3207Compact,
        BbdChipProfile::Mn3005Deep,
        BbdChipProfile::Custom,
    ];
    for profile in profiles {
        assert!(!profile.label_zh().is_empty());
        assert!(profile.default_stages() >= 64);
    }
}

#[test]
fn saturation_limits_high_amplitude_peaks() {
    let mut cfg = BbdBucketChorusConfig::default_with_rate(48_000.0);
    cfg.saturation_drive = 2.8;
    cfg.feedback = 0.0;
    cfg.mix = 1.0;
    cfg.output_gain = 1.0;

    let dsp_res = BbdBucketChorusDsp::new(cfg);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let mut max_out = 0.0_f32;
        for _ in 0..2_048 {
            let (l, r) = dsp.process_sample(4.0, -4.0);
            assert!(l.is_finite());
            assert!(r.is_finite());
            let p = if l.abs() > r.abs() { l.abs() } else { r.abs() };
            if p > max_out {
                max_out = p;
            }
        }
        assert!(max_out <= 1.25);
    }
}

trait FractApprox {
    fn fract_approx(self) -> f32;
}

impl FractApprox for f32 {
    fn fract_approx(self) -> f32 {
        self - ((self as i32) as f32)
    }
}
