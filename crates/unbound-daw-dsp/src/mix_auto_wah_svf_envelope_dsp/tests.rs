use super::{
    AutoWahConfig, AutoWahError, AutoWahProcessor, AutoWahStereoProcessor, PeakEnvelopeFollower,
    SvfBandpass, SweepDirection, map_envelope_to_freq,
};

const SAMPLE_RATE: f32 = 48000.0;

fn generate_sine_sample(freq_hz: f32, sample_index: usize, sample_rate: f32) -> f32 {
    let phase = (sample_index as f32) * core::f32::consts::TAU * freq_hz / sample_rate;
    phase.sin()
}

#[test]
fn config_validation_rejects_invalid_parameters() {
    let valid = AutoWahConfig::default();
    assert_eq!(valid.validate(SAMPLE_RATE), Ok(()));

    assert_eq!(valid.validate(4000.0), Err(AutoWahError::InvalidSampleRate));
    assert_eq!(
        valid.validate(f32::NAN),
        Err(AutoWahError::InvalidSampleRate)
    );

    let mut bad = valid;
    bad.min_freq_hz = 10.0;
    assert_eq!(
        bad.validate(SAMPLE_RATE),
        Err(AutoWahError::InvalidFrequencyRange)
    );

    bad = valid;
    bad.max_freq_hz = 200.0;
    assert_eq!(
        bad.validate(SAMPLE_RATE),
        Err(AutoWahError::InvalidFrequencyRange)
    );

    bad = valid;
    bad.max_freq_hz = SAMPLE_RATE * 0.49;
    assert_eq!(
        bad.validate(SAMPLE_RATE),
        Err(AutoWahError::InvalidFrequencyRange)
    );

    bad = valid;
    bad.resonance_q = 0.2;
    assert_eq!(
        bad.validate(SAMPLE_RATE),
        Err(AutoWahError::InvalidResonance)
    );

    bad = valid;
    bad.attack_ms = 0.0;
    assert_eq!(
        bad.validate(SAMPLE_RATE),
        Err(AutoWahError::InvalidEnvelopeTime)
    );

    bad = valid;
    bad.release_ms = 5000.0;
    assert_eq!(
        bad.validate(SAMPLE_RATE),
        Err(AutoWahError::InvalidEnvelopeTime)
    );

    bad = valid;
    bad.sensitivity = -1.0;
    assert_eq!(
        bad.validate(SAMPLE_RATE),
        Err(AutoWahError::InvalidSensitivity)
    );

    bad = valid;
    bad.range_low_norm = 0.8;
    bad.range_high_norm = 0.4;
    assert_eq!(
        bad.validate(SAMPLE_RATE),
        Err(AutoWahError::InvalidRangeLimit)
    );

    bad = valid;
    bad.mix = 1.5;
    assert_eq!(bad.validate(SAMPLE_RATE), Err(AutoWahError::InvalidMix));

    bad = valid;
    bad.drive = 0.0;
    assert_eq!(bad.validate(SAMPLE_RATE), Err(AutoWahError::InvalidDrive));

    bad = valid;
    bad.output_gain = 10.0;
    assert_eq!(
        bad.validate(SAMPLE_RATE),
        Err(AutoWahError::InvalidOutputGain)
    );
}

#[test]
fn peak_envelope_follower_attacks_faster_than_release() {
    let mut env = PeakEnvelopeFollower::new(SAMPLE_RATE, 2.0, 120.0).ok();
    assert!(env.is_some());
    if let Some(ref mut follower) = env {
        for _ in 0..96 {
            follower.process_sample(1.0);
        }
        let peak_after_attack = follower.level();
        assert!(peak_after_attack > 0.55);

        for _ in 0..96 {
            follower.process_sample(0.0);
        }
        let level_after_short_release = follower.level();
        assert!(level_after_short_release < peak_after_attack);
        assert!(level_after_short_release > peak_after_attack * 0.85);

        follower.reset();
        assert_eq!(follower.level(), 0.0);
    }
}

#[test]
fn svf_bandpass_emphasizes_center_frequency() {
    let center = 1000.0;
    let q = 5.0;
    let mut bp_center = SvfBandpass::new(SAMPLE_RATE, center, q).ok();
    let mut bp_low = SvfBandpass::new(SAMPLE_RATE, center, q).ok();
    let mut bp_high = SvfBandpass::new(SAMPLE_RATE, center, q).ok();
    assert!(bp_center.is_some() && bp_low.is_some() && bp_high.is_some());

    if let (Some(fc), Some(fl), Some(fh)) = (&mut bp_center, &mut bp_low, &mut bp_high) {
        let mut energy_center = 0.0_f32;
        let mut energy_low = 0.0_f32;
        let mut energy_high = 0.0_f32;

        for idx in 0..2400 {
            let s_center = generate_sine_sample(1000.0, idx, SAMPLE_RATE);
            let s_low = generate_sine_sample(120.0, idx, SAMPLE_RATE);
            let s_high = generate_sine_sample(8000.0, idx, SAMPLE_RATE);

            let out_c = fc.process_sample(s_center);
            let out_l = fl.process_sample(s_low);
            let out_h = fh.process_sample(s_high);

            if idx >= 480 {
                energy_center += out_c * out_c;
                energy_low += out_l * out_l;
                energy_high += out_h * out_h;
            }
        }

        assert!(energy_center > energy_low * 10.0);
        assert!(energy_center > energy_high * 10.0);
    }
}

#[test]
fn sweep_range_limiter_clamps_cutoff_frequency() {
    let config = AutoWahConfig {
        min_freq_hz: 200.0,
        max_freq_hz: 4000.0,
        range_low_norm: 0.25,
        range_high_norm: 0.75,
        sensitivity: 4.0,
        sweep_direction: SweepDirection::Up,
        ..AutoWahConfig::default()
    };
    let nyquist_limit = SAMPLE_RATE * 0.45;
    let low_cut = map_envelope_to_freq(0.0, &config, nyquist_limit);
    let high_cut = map_envelope_to_freq(1.0, &config, nyquist_limit);

    assert!(low_cut > 380.0 && low_cut < 460.0);
    assert!(high_cut > 1750.0 && high_cut < 2050.0);
    assert!(high_cut > low_cut);

    let down_config = AutoWahConfig {
        sweep_direction: SweepDirection::Down,
        ..config
    };
    let down_low_env = map_envelope_to_freq(0.0, &down_config, nyquist_limit);
    let down_high_env = map_envelope_to_freq(1.0, &down_config, nyquist_limit);
    assert!(down_low_env > down_high_env);
}

#[test]
fn processor_sweeps_cutoff_and_stays_finite_on_bad_inputs() {
    let config = AutoWahConfig {
        min_freq_hz: 300.0,
        max_freq_hz: 3000.0,
        attack_ms: 4.0,
        release_ms: 80.0,
        sensitivity: 3.0,
        mix: 1.0,
        ..AutoWahConfig::default()
    };
    let mut proc = AutoWahProcessor::new(SAMPLE_RATE, config).ok();
    assert!(proc.is_some());

    if let Some(ref mut wah) = proc {
        let idle_cutoff = wah.current_cutoff_hz();
        let mut block = [0.0_f32; 256];
        for (idx, sample) in block.iter_mut().enumerate() {
            *sample = 0.8 * generate_sine_sample(440.0, idx, SAMPLE_RATE);
        }
        wah.process_block(&mut block);
        let active_cutoff = wah.current_cutoff_hz();
        assert!(active_cutoff > idle_cutoff * 1.5);
        assert!(block.iter().all(|v| v.is_finite()));

        let nan_out = wah.process_sample(f32::NAN);
        let inf_out = wah.process_sample(f32::INFINITY);
        let neg_inf_out = wah.process_sample(f32::NEG_INFINITY);
        assert!(nan_out.is_finite());
        assert!(inf_out.is_finite());
        assert!(neg_inf_out.is_finite());

        wah.reset();
        assert_eq!(wah.current_envelope(), 0.0);
        assert!(wah.current_cutoff_hz() <= config.min_freq_hz + 1.0);
    }
}

#[test]
fn stereo_processor_links_envelope_across_channels() {
    let config = AutoWahConfig {
        min_freq_hz: 250.0,
        max_freq_hz: 3200.0,
        sensitivity: 3.0,
        mix: 0.9,
        ..AutoWahConfig::default()
    };
    let mut stereo = AutoWahStereoProcessor::new(SAMPLE_RATE, config).ok();
    assert!(stereo.is_some());

    if let Some(ref mut wah) = stereo {
        let mut left = [0.0_f32; 128];
        let mut right = [0.0_f32; 128];
        for (idx, sample) in left.iter_mut().enumerate() {
            *sample = 0.7 * generate_sine_sample(330.0, idx, SAMPLE_RATE);
        }
        wah.process_block(&mut left, &mut right);
        assert!(wah.current_envelope() > 0.1);
        assert!(wah.current_cutoff_hz() > config.min_freq_hz * 1.5);
        assert!(left.iter().all(|v| v.is_finite()));
        assert!(right.iter().all(|v| v.is_finite()));
        assert!(right.iter().all(|v| *v == 0.0));
    }
}

#[test]
fn error_display_messages_are_non_empty_chinese() {
    let errors = [
        AutoWahError::InvalidSampleRate,
        AutoWahError::InvalidFrequencyRange,
        AutoWahError::InvalidResonance,
        AutoWahError::InvalidEnvelopeTime,
        AutoWahError::InvalidSensitivity,
        AutoWahError::InvalidRangeLimit,
        AutoWahError::InvalidMix,
        AutoWahError::InvalidDrive,
        AutoWahError::InvalidOutputGain,
    ];
    for err in errors {
        let mut buf = [0u8; 256];
        let mut writer = BufWriter {
            buf: &mut buf,
            len: 0,
        };
        let fmt_res = core::fmt::write(&mut writer, format_args!("{err}"));
        assert!(fmt_res.is_ok());
        let text = core::str::from_utf8(&writer.buf[..writer.len]).ok();
        assert!(text.is_some());
        if let Some(s) = text {
            assert!(!s.is_empty());
            assert!(s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        }
    }
}

struct BufWriter<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl core::fmt::Write for BufWriter<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        if self.len + bytes.len() > self.buf.len() {
            return Err(core::fmt::Error);
        }
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(())
    }
}
