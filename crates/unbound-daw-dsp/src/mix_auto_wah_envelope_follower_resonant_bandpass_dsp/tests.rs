use super::{
    AutoWahConfig, AutoWahError, AutoWahProcessor, DetectorMode, FilterTopology, SweepDirection,
    sin_cos_f64,
};
use core::f64::consts::PI;

fn make_sine(sample_rate: f64, freq_hz: f64, amp: f64, frames: usize) -> [f64; 2048] {
    let mut buf = [0.0; 2048];
    let mut i = 0;
    let limit = if frames < 2048 { frames } else { 2048 };
    while i < limit {
        let phase = 2.0 * PI * freq_hz * (i as f64) / sample_rate;
        let (s, _) = sin_cos_f64(phase);
        buf[i] = s * amp;
        i += 1;
    }
    buf
}

#[test]
fn rejects_invalid_configurations_with_chinese_messages() {
    let mut cfg = AutoWahConfig::default();
    cfg.sample_rate = 1_000.0;
    assert_eq!(
        AutoWahProcessor::new(cfg).err(),
        Some(AutoWahError::InvalidSampleRate)
    );

    cfg = AutoWahConfig::default();
    cfg.min_freq_hz = 2_000.0;
    cfg.max_freq_hz = 1_000.0;
    assert_eq!(
        AutoWahProcessor::new(cfg).err(),
        Some(AutoWahError::InvalidFrequencyRange)
    );

    cfg = AutoWahConfig::default();
    cfg.q = 50.0;
    assert_eq!(
        AutoWahProcessor::new(cfg).err(),
        Some(AutoWahError::InvalidResonance)
    );

    cfg = AutoWahConfig::default();
    cfg.attack_ms = 0.0;
    assert_eq!(
        AutoWahProcessor::new(cfg).err(),
        Some(AutoWahError::InvalidAttackRelease)
    );

    cfg = AutoWahConfig::default();
    cfg.sensitivity = -1.0;
    assert_eq!(
        AutoWahProcessor::new(cfg).err(),
        Some(AutoWahError::InvalidSensitivity)
    );

    cfg = AutoWahConfig::default();
    cfg.mix = 1.5;
    assert_eq!(
        AutoWahProcessor::new(cfg).err(),
        Some(AutoWahError::InvalidMix)
    );

    cfg = AutoWahConfig::default();
    cfg.drive_db = 30.0;
    assert_eq!(
        AutoWahProcessor::new(cfg).err(),
        Some(AutoWahError::InvalidDrive)
    );

    cfg = AutoWahConfig::default();
    cfg.output_gain_db = -30.0;
    assert_eq!(
        AutoWahProcessor::new(cfg).err(),
        Some(AutoWahError::InvalidOutputGain)
    );

    cfg = AutoWahConfig::default();
    cfg.curve_exponent = 0.1;
    assert_eq!(
        AutoWahProcessor::new(cfg).err(),
        Some(AutoWahError::InvalidCurveExponent)
    );
}

#[test]
fn up_sweep_raises_cutoff_with_loud_input() -> Result<(), AutoWahError> {
    let cfg = AutoWahConfig {
        direction: SweepDirection::Up,
        min_freq_hz: 250.0,
        max_freq_hz: 3_500.0,
        attack_ms: 2.0,
        release_ms: 80.0,
        sensitivity: 2.5,
        ..AutoWahConfig::default()
    };
    let mut proc = AutoWahProcessor::new(cfg)?;
    let initial_cutoff = proc.telemetry().cutoff_hz;
    let mut signal = make_sine(cfg.sample_rate, 600.0, 0.8, 1024);
    proc.process_mono_in_place(&mut signal[..1024])?;
    let active_cutoff = proc.telemetry().cutoff_hz;
    assert!(active_cutoff > initial_cutoff + 1_000.0);
    assert!(proc.telemetry().sweep_normalized > 0.6);
    Ok(())
}

#[test]
fn down_sweep_lowers_cutoff_with_loud_input() -> Result<(), AutoWahError> {
    let cfg = AutoWahConfig {
        direction: SweepDirection::Down,
        min_freq_hz: 250.0,
        max_freq_hz: 3_500.0,
        attack_ms: 2.0,
        release_ms: 80.0,
        sensitivity: 2.5,
        ..AutoWahConfig::default()
    };
    let mut proc = AutoWahProcessor::new(cfg)?;
    let initial_cutoff = proc.telemetry().cutoff_hz;
    let mut signal = make_sine(cfg.sample_rate, 600.0, 0.8, 1024);
    proc.process_mono_in_place(&mut signal[..1024])?;
    let active_cutoff = proc.telemetry().cutoff_hz;
    assert!(active_cutoff < initial_cutoff - 1_000.0);
    assert!(proc.telemetry().sweep_normalized < 0.4);
    Ok(())
}

#[test]
fn direction_switch_reverses_target_cutoff_smoothly() -> Result<(), AutoWahError> {
    let cfg = AutoWahConfig {
        direction: SweepDirection::Up,
        min_freq_hz: 300.0,
        max_freq_hz: 3_000.0,
        attack_ms: 2.0,
        release_ms: 100.0,
        sensitivity: 3.0,
        ..AutoWahConfig::default()
    };
    let mut proc = AutoWahProcessor::new(cfg)?;
    let mut loud = make_sine(cfg.sample_rate, 500.0, 0.9, 1024);
    proc.process_mono_in_place(&mut loud[..1024])?;
    let up_cutoff = proc.telemetry().cutoff_hz;

    proc.set_direction(SweepDirection::Down);
    let mut loud_after = make_sine(cfg.sample_rate, 500.0, 0.9, 1024);
    proc.process_mono_in_place(&mut loud_after[..1024])?;
    let down_cutoff = proc.telemetry().cutoff_hz;

    assert!(up_cutoff > 2_000.0);
    assert!(down_cutoff < 800.0);
    Ok(())
}

#[test]
fn rms_detector_and_biquad_topology_produce_finite_output() -> Result<(), AutoWahError> {
    let cfg = AutoWahConfig {
        topology: FilterTopology::BiquadRbj,
        detector_mode: DetectorMode::Rms,
        drive_db: 8.0,
        q: 6.0,
        mix: 0.85,
        ..AutoWahConfig::default()
    };
    let mut proc = AutoWahProcessor::new(cfg)?;
    let mut left = make_sine(cfg.sample_rate, 880.0, 0.6, 1024);
    let mut right = make_sine(cfg.sample_rate, 440.0, 0.4, 1024);
    proc.process_stereo_in_place(&mut left[..1024], &mut right[..1024])?;
    let mut peak = 0.0f64;
    for i in 0..1024 {
        assert!(left[i].is_finite());
        assert!(right[i].is_finite());
        let al = left[i].abs();
        let ar = right[i].abs();
        if al > peak {
            peak = al;
        }
        if ar > peak {
            peak = ar;
        }
    }
    assert!(peak > 0.01);
    assert!(peak < 4.0);
    Ok(())
}

#[test]
fn interleaved_stereo_and_non_finite_guards_work() -> Result<(), AutoWahError> {
    let mut proc = AutoWahProcessor::new(AutoWahConfig::default())?;
    let mut odd = [0.1, 0.2, 0.3];
    assert_eq!(
        proc.process_interleaved_stereo_in_place(&mut odd),
        Err(AutoWahError::InvalidBufferLength)
    );
    assert_eq!(
        proc.process_sample_mono(f64::NAN),
        Err(AutoWahError::NonFiniteSample)
    );
    assert_eq!(
        proc.process_sample_stereo(0.1, f64::INFINITY),
        Err(AutoWahError::NonFiniteSample)
    );
    let mut interleaved = [0.2, -0.2, 0.4, -0.4, 0.6, -0.6];
    proc.process_interleaved_stereo_in_place(&mut interleaved)?;
    for s in interleaved {
        assert!(s.is_finite());
    }
    Ok(())
}

#[test]
fn reset_returns_state_and_telemetry_to_rest() -> Result<(), AutoWahError> {
    let mut proc = AutoWahProcessor::new(AutoWahConfig::default())?;
    let mut signal = make_sine(48_000.0, 700.0, 0.85, 512);
    proc.process_mono_in_place(&mut signal[..512])?;
    assert!(proc.telemetry().envelope_level > 0.1);
    proc.reset();
    let t = proc.telemetry();
    assert_eq!(t.envelope_level, 0.0);
    assert_eq!(t.sweep_normalized, 0.0);
    assert!((t.cutoff_hz - 260.0).abs() < 1.0e-9);
    assert_eq!(t.peak_output_abs, 0.0);
    Ok(())
}
