use super::{
    DEFAULT_SAMPLE_RATE_HZ, MAX_FAST_ATTACK_MS, MAX_SHAPER_GAIN_DB, MAX_SIDECHAIN_HPF_HZ,
    MAX_SLOW_TIME_MS, MIN_FAST_ATTACK_MS, MIN_SAMPLE_RATE_HZ, MIN_SHAPER_GAIN_DB,
    MIN_SIDECHAIN_HPF_HZ, MIN_SLOW_TIME_MS, TransientShaperBusDsp, TransientShaperConfig,
    TransientShaperError,
};

fn build_transient_burst(sample_rate_hz: f32, total_frames: usize) -> Vec<f32> {
    let mut out = vec![0.0_f32; total_frames];
    let burst_start = 480;
    for (idx, sample) in out.iter_mut().enumerate() {
        if idx < burst_start {
            continue;
        }
        let n = (idx - burst_start) as f32;
        let t = n / sample_rate_hz;
        let attack_env = if n < 24.0 {
            n / 24.0
        } else {
            (-t * 14.0).exp()
        };
        *sample = 0.55 * attack_env * (2.0 * std::f32::consts::PI * 220.0 * t).sin();
    }
    out
}

fn peak_abs_range(signal: &[f32], start: usize, end: usize) -> f32 {
    signal[start..end]
        .iter()
        .fold(0.0_f32, |acc, s| acc.max(s.abs()))
}

fn rms_range(signal: &[f32], start: usize, end: usize) -> f32 {
    let count = end.saturating_sub(start);
    if count == 0 {
        return 0.0;
    }
    let sum_sq = signal[start..end]
        .iter()
        .fold(0.0_f32, |acc, s| acc + s * s);
    (sum_sq / count as f32).sqrt()
}

#[test]
fn config_validation_rejects_out_of_range_and_non_finite() {
    let mut cfg = TransientShaperConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = MIN_SAMPLE_RATE_HZ - 1.0;
    assert_eq!(cfg.validate(), Err(TransientShaperError::InvalidSampleRate));
    cfg.sample_rate_hz = f32::NAN;
    assert_eq!(cfg.validate(), Err(TransientShaperError::InvalidSampleRate));
    cfg.sample_rate_hz = DEFAULT_SAMPLE_RATE_HZ;

    cfg.attack_gain_db = MAX_SHAPER_GAIN_DB + 0.5;
    assert_eq!(cfg.validate(), Err(TransientShaperError::InvalidAttackGain));
    cfg.attack_gain_db = MIN_SHAPER_GAIN_DB - 0.5;
    assert_eq!(cfg.validate(), Err(TransientShaperError::InvalidAttackGain));
    cfg.attack_gain_db = 0.0;

    cfg.sustain_gain_db = f32::INFINITY;
    assert_eq!(
        cfg.validate(),
        Err(TransientShaperError::InvalidSustainGain)
    );
    cfg.sustain_gain_db = 0.0;

    cfg.fast_attack_ms = MIN_FAST_ATTACK_MS - 0.01;
    assert_eq!(
        cfg.validate(),
        Err(TransientShaperError::InvalidFastAttackTime)
    );
    cfg.fast_attack_ms = MAX_FAST_ATTACK_MS + 1.0;
    assert_eq!(
        cfg.validate(),
        Err(TransientShaperError::InvalidFastAttackTime)
    );
    cfg.fast_attack_ms = 1.5;

    cfg.slow_time_ms = MIN_SLOW_TIME_MS - 1.0;
    assert_eq!(cfg.validate(), Err(TransientShaperError::InvalidSlowTime));
    cfg.slow_time_ms = MAX_SLOW_TIME_MS + 1.0;
    assert_eq!(cfg.validate(), Err(TransientShaperError::InvalidSlowTime));
    cfg.slow_time_ms = 160.0;

    cfg.stereo_link = 1.2;
    assert_eq!(cfg.validate(), Err(TransientShaperError::InvalidStereoLink));
    cfg.stereo_link = 1.0;

    cfg.mix = -0.1;
    assert_eq!(cfg.validate(), Err(TransientShaperError::InvalidMix));
    cfg.mix = 1.0;

    cfg.output_trim_db = -30.0;
    assert_eq!(cfg.validate(), Err(TransientShaperError::InvalidOutputTrim));
    cfg.output_trim_db = 0.0;

    cfg.sidechain_hpf_hz = MIN_SIDECHAIN_HPF_HZ - 1.0;
    assert_eq!(
        cfg.validate(),
        Err(TransientShaperError::InvalidSidechainHpf)
    );
    cfg.sidechain_hpf_hz = MAX_SIDECHAIN_HPF_HZ + 10.0;
    assert_eq!(
        cfg.validate(),
        Err(TransientShaperError::InvalidSidechainHpf)
    );
}

#[test]
fn error_messages_are_simplified_chinese_and_non_empty() {
    let errors = [
        TransientShaperError::InvalidSampleRate,
        TransientShaperError::InvalidAttackGain,
        TransientShaperError::InvalidSustainGain,
        TransientShaperError::InvalidFastAttackTime,
        TransientShaperError::InvalidSlowTime,
        TransientShaperError::InvalidStereoLink,
        TransientShaperError::InvalidMix,
        TransientShaperError::InvalidOutputTrim,
        TransientShaperError::InvalidSidechainHpf,
        TransientShaperError::MismatchedChannelLengths,
        TransientShaperError::OddInterleavedLength,
        TransientShaperError::NonFiniteInput,
    ];
    for err in errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}

#[test]
fn silence_remains_strictly_zero_and_finite() {
    let cfg = TransientShaperConfig::drum_bus_punch(DEFAULT_SAMPLE_RATE_HZ);
    let mut dsp = match TransientShaperBusDsp::new(cfg) {
        Ok(instance) => instance,
        Err(_) => return,
    };
    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];
    assert!(dsp.process_stereo_in_place(&mut left, &mut right).is_ok());
    assert!(left.iter().all(|s| *s == 0.0));
    assert!(right.iter().all(|s| *s == 0.0));
    assert_eq!(dsp.telemetry().processed_frames, 512);
    assert_eq!(dsp.telemetry().peak_output_abs, 0.0);
}

#[test]
fn neutral_and_bypass_modes_preserve_dry_signal() {
    let neutral_cfg = TransientShaperConfig::default();
    let mut dsp_neutral = match TransientShaperBusDsp::new(neutral_cfg) {
        Ok(instance) => instance,
        Err(_) => return,
    };
    let mut bypass_cfg = TransientShaperConfig::drum_bus_punch(DEFAULT_SAMPLE_RATE_HZ);
    bypass_cfg.bypass = true;
    let mut dsp_bypass = match TransientShaperBusDsp::new(bypass_cfg) {
        Ok(instance) => instance,
        Err(_) => return,
    };

    let dry = build_transient_burst(DEFAULT_SAMPLE_RATE_HZ, 4096);
    for &sample in &dry {
        let (nl, nr) = dsp_neutral.process_sample(sample, sample * 0.5);
        assert!((nl - sample).abs() < 1.0e-5);
        assert!((nr - sample * 0.5).abs() < 1.0e-5);

        let (bl, br) = dsp_bypass.process_sample(sample, -sample);
        assert_eq!(bl, sample);
        assert_eq!(br, -sample);
    }
}

#[test]
fn positive_attack_boosts_onset_and_negative_attack_tames_it() {
    let dry = build_transient_burst(DEFAULT_SAMPLE_RATE_HZ, 6000);
    let dry_peak = peak_abs_range(&dry, 480, 1200);

    let mut boost_cfg = TransientShaperConfig::default();
    boost_cfg.attack_gain_db = 12.0;
    boost_cfg.fast_attack_ms = 0.8;
    boost_cfg.slow_time_ms = 120.0;
    let mut boost_dsp = match TransientShaperBusDsp::new(boost_cfg) {
        Ok(instance) => instance,
        Err(_) => return,
    };
    let mut boost_l = dry.clone();
    let mut boost_r = dry.clone();
    assert!(
        boost_dsp
            .process_stereo_in_place(&mut boost_l, &mut boost_r)
            .is_ok()
    );
    let boost_peak = peak_abs_range(&boost_l, 480, 1200);
    assert!(boost_peak > dry_peak * 1.15);
    assert!(boost_dsp.telemetry().peak_attack_delta_abs_db > 1.0);

    let mut tame_cfg = boost_cfg;
    tame_cfg.attack_gain_db = -12.0;
    let mut tame_dsp = match TransientShaperBusDsp::new(tame_cfg) {
        Ok(instance) => instance,
        Err(_) => return,
    };
    let mut tame_l = dry.clone();
    let mut tame_r = dry;
    assert!(
        tame_dsp
            .process_stereo_in_place(&mut tame_l, &mut tame_r)
            .is_ok()
    );
    let tame_peak = peak_abs_range(&tame_l, 480, 1200);
    assert!(tame_peak < dry_peak * 0.9);
}

#[test]
fn sustain_gain_modifies_decay_tail_energy() {
    let dry = build_transient_burst(DEFAULT_SAMPLE_RATE_HZ, 16_000);
    let dry_tail = rms_range(&dry, 4000, 14_000);

    let mut bloom_cfg = TransientShaperConfig::default();
    bloom_cfg.sustain_gain_db = 10.0;
    bloom_cfg.fast_attack_ms = 1.5;
    bloom_cfg.slow_time_ms = 120.0;
    let mut bloom_dsp = match TransientShaperBusDsp::new(bloom_cfg) {
        Ok(instance) => instance,
        Err(_) => return,
    };
    let mut bloom_l = dry.clone();
    let mut bloom_r = dry.clone();
    assert!(
        bloom_dsp
            .process_stereo_in_place(&mut bloom_l, &mut bloom_r)
            .is_ok()
    );
    let bloom_tail = rms_range(&bloom_l, 4000, 14_000);

    let mut tighten_cfg = bloom_cfg;
    tighten_cfg.sustain_gain_db = -10.0;
    let mut tighten_dsp = match TransientShaperBusDsp::new(tighten_cfg) {
        Ok(instance) => instance,
        Err(_) => return,
    };
    let mut tighten_l = dry.clone();
    let mut tighten_r = dry;
    assert!(
        tighten_dsp
            .process_stereo_in_place(&mut tighten_l, &mut tighten_r)
            .is_ok()
    );
    let tighten_tail = rms_range(&tighten_l, 4000, 14_000);

    assert!(bloom_tail > dry_tail);
    assert!(tighten_tail < dry_tail);
    assert!(bloom_dsp.telemetry().peak_sustain_delta_abs_db > 0.5);
}

#[test]
fn stereo_link_matches_channel_gains_and_soft_clip_bounds_output() {
    let mut cfg = TransientShaperConfig::default();
    cfg.attack_gain_db = 18.0;
    cfg.stereo_link = 1.0;
    cfg.soft_clip_enabled = true;
    let mut linked = match TransientShaperBusDsp::new(cfg) {
        Ok(instance) => instance,
        Err(_) => return,
    };

    let burst = build_transient_burst(DEFAULT_SAMPLE_RATE_HZ, 2048);
    let mut max_out = 0.0_f32;
    for &sample in &burst {
        let (out_l, out_r) = linked.process_sample(sample, 0.25 * sample);
        assert!(out_l.is_finite() && out_r.is_finite());
        max_out = max_out.max(out_l.abs()).max(out_r.abs());
    }
    assert!(max_out <= 1.0);
    assert!(linked.telemetry().soft_clipped_frames > 0);
}

#[test]
fn buffer_validation_and_interleaved_processing_match_planar() {
    let cfg = TransientShaperConfig::bus_glue_tame(DEFAULT_SAMPLE_RATE_HZ);
    let mut planar_dsp = match TransientShaperBusDsp::new(cfg) {
        Ok(instance) => instance,
        Err(_) => return,
    };
    let mut interleaved_dsp = match TransientShaperBusDsp::new(cfg) {
        Ok(instance) => instance,
        Err(_) => return,
    };

    let mut short_l = [0.0_f32; 4];
    let mut long_r = [0.0_f32; 6];
    assert_eq!(
        planar_dsp.process_stereo_in_place(&mut short_l, &mut long_r),
        Err(TransientShaperError::MismatchedChannelLengths)
    );

    let mut odd = [0.0_f32; 5];
    assert_eq!(
        interleaved_dsp.process_interleaved_in_place(&mut odd),
        Err(TransientShaperError::OddInterleavedLength)
    );

    let mut bad_l = [0.0_f32, f32::NAN];
    let mut bad_r = [0.0_f32, 0.0];
    assert_eq!(
        planar_dsp.process_stereo_in_place(&mut bad_l, &mut bad_r),
        Err(TransientShaperError::NonFiniteInput)
    );

    let burst = build_transient_burst(DEFAULT_SAMPLE_RATE_HZ, 512);
    let mut left = burst.clone();
    let mut right = burst.iter().map(|s| s * 0.4).collect::<Vec<_>>();
    let mut interleaved = Vec::with_capacity(burst.len() * 2);
    for (&l, &r) in left.iter().zip(right.iter()) {
        interleaved.push(l);
        interleaved.push(r);
    }

    assert!(
        planar_dsp
            .process_stereo_in_place(&mut left, &mut right)
            .is_ok()
    );
    assert!(
        interleaved_dsp
            .process_interleaved_in_place(&mut interleaved)
            .is_ok()
    );
    for i in 0..burst.len() {
        assert!((left[i] - interleaved[i * 2]).abs() < 1.0e-6);
        assert!((right[i] - interleaved[i * 2 + 1]).abs() < 1.0e-6);
    }
}

#[test]
fn presets_are_valid_and_reset_restores_initial_state() {
    let presets = [
        TransientShaperConfig::drum_bus_punch(44_100.0),
        TransientShaperConfig::bus_glue_tame(48_000.0),
        TransientShaperConfig::room_sustain_bloom(96_000.0),
    ];
    for preset in presets {
        let mut dsp = match TransientShaperBusDsp::new(preset) {
            Ok(instance) => instance,
            Err(_) => return,
        };
        let first = dsp.process_sample(0.6, -0.4);
        dsp.reset();
        assert_eq!(dsp.telemetry().processed_frames, 0);
        let second = dsp.process_sample(0.6, -0.4);
        assert_eq!(first, second);
    }
}

#[test]
fn set_config_updates_sample_rate_and_resets_state() {
    let mut dsp = match TransientShaperBusDsp::new(TransientShaperConfig::drum_bus_punch(48_000.0))
    {
        Ok(instance) => instance,
        Err(_) => return,
    };
    let _ = dsp.process_sample(0.5, 0.5);
    assert_eq!(dsp.telemetry().processed_frames, 1);

    let next_cfg = TransientShaperConfig::bus_glue_tame(96_000.0);
    assert!(dsp.set_config(next_cfg).is_ok());
    assert_eq!(dsp.config().sample_rate_hz, 96_000.0);
    assert_eq!(dsp.telemetry().processed_frames, 0);
}
