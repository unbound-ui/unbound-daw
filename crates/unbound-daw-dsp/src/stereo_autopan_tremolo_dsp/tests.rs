use super::{
    AutopanTremoloConfig, AutopanTremoloError, LfoWaveform, ModulationMode, PanLaw,
    StereoAutopanTremoloDsp, TempoDivision,
};

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = AutopanTremoloConfig::default();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(
        StereoAutopanTremoloDsp::new(cfg).err(),
        Some(AutopanTremoloError::InvalidSampleRate)
    );

    cfg = AutopanTremoloConfig::default();
    cfg.rate_hz = 0.01;
    assert_eq!(
        StereoAutopanTremoloDsp::new(cfg).err(),
        Some(AutopanTremoloError::InvalidRateHz)
    );

    cfg = AutopanTremoloConfig::default();
    cfg.depth = 1.5;
    assert_eq!(
        StereoAutopanTremoloDsp::new(cfg).err(),
        Some(AutopanTremoloError::InvalidDepth)
    );

    cfg = AutopanTremoloConfig::default();
    cfg.stereo_phase_deg = 400.0;
    assert_eq!(
        StereoAutopanTremoloDsp::new(cfg).err(),
        Some(AutopanTremoloError::InvalidPhaseOffsetDeg)
    );

    cfg = AutopanTremoloConfig::default();
    cfg.shape = -2.0;
    assert_eq!(
        StereoAutopanTremoloDsp::new(cfg).err(),
        Some(AutopanTremoloError::InvalidShape)
    );

    cfg = AutopanTremoloConfig::default();
    cfg.smooth_ms = 0.0;
    assert_eq!(
        StereoAutopanTremoloDsp::new(cfg).err(),
        Some(AutopanTremoloError::InvalidSmoothMs)
    );

    cfg = AutopanTremoloConfig::default();
    cfg.mix = 1.2;
    assert_eq!(
        StereoAutopanTremoloDsp::new(cfg).err(),
        Some(AutopanTremoloError::InvalidMix)
    );

    cfg = AutopanTremoloConfig::default();
    cfg.sample_rate_hz = 8_000.0;
    cfg.crossover_hz = 5_000.0;
    assert_eq!(
        StereoAutopanTremoloDsp::new(cfg).err(),
        Some(AutopanTremoloError::InvalidCrossoverHz)
    );
}

#[test]
fn error_messages_and_labels_are_simplified_chinese() {
    let errors = [
        AutopanTremoloError::InvalidSampleRate,
        AutopanTremoloError::InvalidRateHz,
        AutopanTremoloError::InvalidDepth,
        AutopanTremoloError::InvalidPhaseOffsetDeg,
        AutopanTremoloError::InvalidShape,
        AutopanTremoloError::InvalidSmoothMs,
        AutopanTremoloError::InvalidMix,
        AutopanTremoloError::InvalidCrossoverHz,
        AutopanTremoloError::InvalidTempoBpm,
        AutopanTremoloError::InvalidBlockLength,
        AutopanTremoloError::NonFiniteSample,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    assert!(LfoWaveform::Sine.label_zh().contains("正弦"));
    assert!(ModulationMode::AutoPan.label_zh().contains("声像"));
    assert!(PanLaw::EqualPower.label_zh().contains("等功率"));
    assert!(TempoDivision::Quarter.label_zh().contains("四分"));
}

#[test]
fn autopan_equal_power_preserves_stereo_energy() -> Result<(), AutopanTremoloError> {
    let cfg = AutopanTremoloConfig {
        sample_rate_hz: 48_000.0,
        mode: ModulationMode::AutoPan,
        waveform: LfoWaveform::Sine,
        pan_law: PanLaw::EqualPower,
        rate_hz: 2.0,
        depth: 1.0,
        stereo_phase_deg: 0.0,
        shape: 0.0,
        smooth_ms: 0.5,
        mix: 1.0,
        crossover_hz: 650.0,
        bypass: false,
    };
    let mut dsp = StereoAutopanTremoloDsp::new(cfg)?;
    for _ in 0..400 {
        let _ = dsp.process_frame(1.0, 1.0);
    }
    let mut min_energy = f32::INFINITY;
    let mut max_energy = 0.0_f32;
    for _ in 0..24_000 {
        let (l, r) = dsp.process_frame(1.0, 1.0);
        let energy = l * l + r * r;
        assert!(energy.is_finite());
        if energy < min_energy {
            min_energy = energy;
        }
        if energy > max_energy {
            max_energy = energy;
        }
    }
    assert!(min_energy > 0.90);
    assert!(max_energy < 1.10);
    Ok(())
}

#[test]
fn stereo_tremolo_anti_phase_alternates_channels() -> Result<(), AutopanTremoloError> {
    let cfg = AutopanTremoloConfig {
        sample_rate_hz: 48_000.0,
        mode: ModulationMode::Tremolo,
        waveform: LfoWaveform::Square,
        pan_law: PanLaw::EqualPower,
        rate_hz: 4.0,
        depth: 1.0,
        stereo_phase_deg: 180.0,
        shape: 0.0,
        smooth_ms: 0.2,
        mix: 1.0,
        crossover_hz: 650.0,
        bypass: false,
    };
    let mut dsp = StereoAutopanTremoloDsp::new(cfg)?;
    let mut left_high_right_low = false;
    let mut right_high_left_low = false;
    for _ in 0..12_000 {
        let (l, r) = dsp.process_frame(1.0, 1.0);
        if l > 0.85 && r < 0.15 {
            left_high_right_low = true;
        }
        if r > 0.85 && l < 0.15 {
            right_high_left_low = true;
        }
    }
    assert!(left_high_right_low);
    assert!(right_high_left_low);
    Ok(())
}

#[test]
fn harmonic_tremolo_stays_bounded_and_finite() -> Result<(), AutopanTremoloError> {
    let cfg = AutopanTremoloConfig {
        sample_rate_hz: 48_000.0,
        mode: ModulationMode::HarmonicTremolo,
        waveform: LfoWaveform::Triangle,
        pan_law: PanLaw::EqualPower,
        rate_hz: 3.0,
        depth: 0.9,
        stereo_phase_deg: 0.0,
        shape: 0.25,
        smooth_ms: 2.0,
        mix: 1.0,
        crossover_hz: 700.0,
        bypass: false,
    };
    let mut dsp = StereoAutopanTremoloDsp::new(cfg)?;
    for i in 0..8_000_u32 {
        let x = if i % 40 < 20 { 0.5_f32 } else { -0.5_f32 };
        let (l, r) = dsp.process_frame(x, -x);
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!(l.abs() < 2.0);
        assert!(r.abs() < 2.0);
    }
    assert_eq!(dsp.telemetry().processed_frames, 8_000);
    Ok(())
}

#[test]
fn tempo_sync_and_sample_and_hold_are_deterministic() -> Result<(), AutopanTremoloError> {
    let mut cfg = AutopanTremoloConfig::default();
    cfg.waveform = LfoWaveform::SampleAndHold;
    cfg.mode = ModulationMode::AutoPan;
    let mut dsp_a = StereoAutopanTremoloDsp::new(cfg)?;
    let mut dsp_b = StereoAutopanTremoloDsp::new(cfg)?;
    let hz_a = dsp_a.sync_rate_to_tempo(120.0, TempoDivision::Eighth);
    let hz_b = dsp_b.sync_rate_to_tempo(120.0, TempoDivision::Eighth);
    assert_eq!(hz_a, Ok(4.0));
    assert_eq!(hz_b, Ok(4.0));

    for _ in 0..2_048 {
        assert_eq!(
            dsp_a.process_frame(0.7, -0.7),
            dsp_b.process_frame(0.7, -0.7)
        );
    }

    assert_eq!(
        dsp_a.sync_rate_to_tempo(500.0, TempoDivision::Quarter),
        Err(AutopanTremoloError::InvalidTempoBpm)
    );
    Ok(())
}

#[test]
fn bypass_and_block_validation_work_correctly() -> Result<(), AutopanTremoloError> {
    let mut cfg = AutopanTremoloConfig::default();
    cfg.bypass = true;
    cfg.smooth_ms = 0.2;
    let mut dsp = StereoAutopanTremoloDsp::new(cfg)?;
    let mut left = [0.25_f32; 64];
    let mut right = [-0.5_f32; 64];
    assert_eq!(dsp.process_block_in_place(&mut left, &mut right), Ok(()));
    for (l, r) in left.iter().zip(right.iter()) {
        assert!((*l - 0.25).abs() < 1.0e-5);
        assert!((*r + 0.5).abs() < 1.0e-5);
    }

    let mut bad_right = [0.0_f32; 32];
    assert_eq!(
        dsp.process_block_in_place(&mut left, &mut bad_right),
        Err(AutopanTremoloError::InvalidBlockLength)
    );

    let mut nan_left = [0.0_f32, f32::NAN];
    let mut nan_right = [0.0_f32, 0.0_f32];
    assert_eq!(
        dsp.process_block_checked(&mut nan_left, &mut nan_right),
        Err(AutopanTremoloError::NonFiniteSample)
    );
    Ok(())
}

#[test]
fn reset_restores_initial_state() -> Result<(), AutopanTremoloError> {
    let cfg = AutopanTremoloConfig::default();
    let mut dsp = StereoAutopanTremoloDsp::new(cfg)?;
    let first = dsp.process_frame(0.5, 0.5);
    for _ in 0..500 {
        let _ = dsp.process_frame(0.5, 0.5);
    }
    assert!(dsp.telemetry().processed_frames > 0);
    dsp.reset();
    assert_eq!(dsp.telemetry().processed_frames, 0);
    assert_eq!(dsp.telemetry().lfo_phase_left, 0.0);
    let after_reset = dsp.process_frame(0.5, 0.5);
    assert_eq!(first, after_reset);
    Ok(())
}

#[test]
fn pan_laws_and_waveforms_produce_finite_outputs() -> Result<(), AutopanTremoloError> {
    let laws = [PanLaw::EqualPower, PanLaw::Linear, PanLaw::Minus3dB];
    let waves = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::Square,
        LfoWaveform::SawUp,
        LfoWaveform::SawDown,
        LfoWaveform::SampleAndHold,
    ];
    for law in laws {
        for wave in waves {
            let cfg = AutopanTremoloConfig {
                sample_rate_hz: 44_100.0,
                mode: ModulationMode::AutoPan,
                waveform: wave,
                pan_law: law,
                rate_hz: 5.0,
                depth: 0.8,
                stereo_phase_deg: 90.0,
                shape: -0.35,
                smooth_ms: 1.0,
                mix: 0.85,
                crossover_hz: 600.0,
                bypass: false,
            };
            let mut dsp = StereoAutopanTremoloDsp::new(cfg)?;
            for _ in 0..256 {
                let (l, r) = dsp.process_frame(0.8, -0.6);
                assert!(l.is_finite());
                assert!(r.is_finite());
            }
        }
    }
    Ok(())
}
