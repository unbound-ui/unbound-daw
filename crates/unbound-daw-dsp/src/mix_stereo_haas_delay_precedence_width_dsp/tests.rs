use super::{
    HaasConfig, HaasError, HaasLeadChannel, HaasMode, HaasProcessor, MonoProtectionStrategy,
    analyze_mono_fold,
};

fn make_sine_pair(sample_rate: f32, freq_hz: f32, frames: usize, amp: f32) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let phase = 2.0 * core::f32::consts::PI * freq_hz * (i as f32) / sample_rate;
        let s = phase.sin() * amp;
        left.push(s);
        right.push(s);
    }
    (left, right)
}

#[test]
fn config_validation_rejects_out_of_range() {
    let base = HaasConfig::default_for_sample_rate(48000.0);
    assert!(base.is_ok());

    assert_eq!(
        HaasConfig::default_for_sample_rate(4000.0).err(),
        Some(HaasError::InvalidSampleRate)
    );
    assert_eq!(
        HaasConfig::default_for_sample_rate(256000.0).err(),
        Some(HaasError::InvalidSampleRate)
    );

    if let Ok(mut cfg) = base {
        cfg.delay_ms = 0.01;
        assert_eq!(cfg.validate().err(), Some(HaasError::InvalidDelayMs));
        cfg.delay_ms = 45.0;
        assert_eq!(cfg.validate().err(), Some(HaasError::InvalidDelayMs));
        cfg.delay_ms = 12.0;

        cfg.width = -0.1;
        assert_eq!(cfg.validate().err(), Some(HaasError::InvalidWidth));
        cfg.width = 2.5;
        assert_eq!(cfg.validate().err(), Some(HaasError::InvalidWidth));
        cfg.width = 1.0;

        cfg.mono_protection_amount = 1.2;
        assert_eq!(cfg.validate().err(), Some(HaasError::InvalidMonoProtection));
        cfg.mono_protection_amount = 0.7;

        cfg.mono_safe_highpass_hz = 20.0;
        assert_eq!(cfg.validate().err(), Some(HaasError::InvalidHighpassHz));
        cfg.mono_safe_highpass_hz = 180.0;

        cfg.delay_lowpass_hz = 500.0;
        assert_eq!(cfg.validate().err(), Some(HaasError::InvalidLowpassHz));
        cfg.delay_lowpass_hz = 9500.0;

        cfg.correlation_threshold = 1.5;
        assert_eq!(
            cfg.validate().err(),
            Some(HaasError::InvalidCorrelationThreshold)
        );
        cfg.correlation_threshold = 0.1;

        cfg.mix = -0.2;
        assert_eq!(cfg.validate().err(), Some(HaasError::InvalidMix));
        cfg.mix = 1.0;

        cfg.smoothing_ms = 0.1;
        assert_eq!(cfg.validate().err(), Some(HaasError::InvalidSmoothingMs));
        cfg.smoothing_ms = 15.0;

        cfg.delay_gain_compensation_db = 9.0;
        assert_eq!(cfg.validate().err(), Some(HaasError::InvalidCompensationDb));
    }
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        HaasError::InvalidSampleRate,
        HaasError::InvalidDelayMs,
        HaasError::InvalidWidth,
        HaasError::InvalidMonoProtection,
        HaasError::InvalidHighpassHz,
        HaasError::InvalidLowpassHz,
        HaasError::InvalidCorrelationThreshold,
        HaasError::InvalidMix,
        HaasError::InvalidSmoothingMs,
        HaasError::InvalidCompensationDb,
        HaasError::BufferLengthMismatch,
        HaasError::NonFiniteInput,
    ];
    for err in errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn presets_are_valid() {
    assert!(HaasConfig::subtle_vocal(44100.0).is_ok());
    assert!(HaasConfig::wide_guitar(48000.0).is_ok());
    assert!(HaasConfig::mono_safe_master(96000.0).is_ok());
}

#[test]
fn zero_mix_preserves_dry_signal() {
    let cfg_res = HaasConfig::default_for_sample_rate(48000.0);
    assert!(cfg_res.is_ok());
    if let Ok(mut cfg) = cfg_res {
        cfg.mix = 0.0;
        cfg.smoothing_ms = 0.5;
        let proc_res = HaasProcessor::new(cfg);
        assert!(proc_res.is_ok());
        if let Ok(mut proc) = proc_res {
            let (mut left, mut right) = make_sine_pair(48000.0, 440.0, 256, 0.5);
            let orig_l = left.clone();
            let orig_r = right.clone();
            let res = proc.process_block(&mut left, &mut right);
            assert!(res.is_ok());
            for i in 0..left.len() {
                assert!((left[i] - orig_l[i]).abs() < 1.0e-5);
                assert!((right[i] - orig_r[i]).abs() < 1.0e-5);
            }
        }
    }
}

#[test]
fn haas_creates_stereo_difference_from_mono_input() {
    let cfg_res = HaasConfig::default_for_sample_rate(48000.0);
    assert!(cfg_res.is_ok());
    if let Ok(mut cfg) = cfg_res {
        cfg.delay_ms = 10.0;
        cfg.width = 1.2;
        cfg.mode = HaasMode::Standard;
        cfg.lead_channel = HaasLeadChannel::Left;
        let proc_res = HaasProcessor::new(cfg);
        assert!(proc_res.is_ok());
        if let Ok(mut proc) = proc_res {
            let (mut left, mut right) = make_sine_pair(48000.0, 600.0, 2048, 0.6);
            let res = proc.process_block(&mut left, &mut right);
            assert!(res.is_ok());
            let mut side_energy = 0.0_f32;
            for i in 512..left.len() {
                let s = left[i] - right[i];
                side_energy += s * s;
            }
            assert!(side_energy > 1.0);
        }
    }
}

#[test]
fn lead_channel_swaps_precedence_bias() {
    let cfg_l = HaasConfig::default_for_sample_rate(48000.0);
    assert!(cfg_l.is_ok());
    if let Ok(mut cfg) = cfg_l {
        cfg.lead_channel = HaasLeadChannel::Left;
        cfg.delay_ms = 12.0;
        if let Ok(proc) = HaasProcessor::new(cfg) {
            assert!(proc.estimate_itd_bias_ms() > 0.0);
            assert!((proc.estimate_comb_notch_spacing_hz() - 1000.0 / 12.0).abs() < 0.01);
        }
        cfg.lead_channel = HaasLeadChannel::Right;
        if let Ok(proc) = HaasProcessor::new(cfg) {
            assert!(proc.estimate_itd_bias_ms() < 0.0);
        }
    }
}

#[test]
fn buffer_mismatch_and_non_finite_rejected() {
    let cfg_res = HaasConfig::default_for_sample_rate(48000.0);
    assert!(cfg_res.is_ok());
    if let Ok(cfg) = cfg_res {
        if let Ok(mut proc) = HaasProcessor::new(cfg) {
            let mut l = vec![0.0; 16];
            let mut r = vec![0.0; 12];
            assert_eq!(
                proc.process_block(&mut l, &mut r).err(),
                Some(HaasError::BufferLengthMismatch)
            );
            let mut r_nan = vec![0.0; 16];
            r_nan[4] = f32::NAN;
            assert_eq!(
                proc.process_block(&mut l, &mut r_nan).err(),
                Some(HaasError::NonFiniteInput)
            );
            assert_eq!(
                analyze_mono_fold(&l, &r).err(),
                Some(HaasError::BufferLengthMismatch)
            );
            assert_eq!(
                analyze_mono_fold(&l, &r_nan).err(),
                Some(HaasError::NonFiniteInput)
            );
        }
    }
}

#[test]
fn mono_fold_analysis_detects_phase_cancellation() {
    let (in_l, in_r) = make_sine_pair(48000.0, 500.0, 1024, 0.5);
    let same = analyze_mono_fold(&in_l, &in_r);
    assert!(same.is_ok());
    if let Ok(m) = same {
        assert!(m.correlation > 0.99);
        assert!(m.mono_energy_loss_db < 0.1);
    }

    let inverted_r: Vec<f32> = in_r.iter().map(|v| -*v).collect();
    let opposite = analyze_mono_fold(&in_l, &inverted_r);
    assert!(opposite.is_ok());
    if let Ok(m) = opposite {
        assert!(m.correlation < -0.99);
        assert!(m.mono_energy_loss_db > 20.0);
        assert!(m.comb_risk_score > 0.7);
    }
}

#[test]
fn band_protected_keeps_low_frequency_tighter_than_standard() {
    let cfg_res = HaasConfig::default_for_sample_rate(48000.0);
    assert!(cfg_res.is_ok());
    if let Ok(mut cfg) = cfg_res {
        cfg.delay_ms = 8.0;
        cfg.mono_safe_highpass_hz = 400.0;
        cfg.mono_protection = MonoProtectionStrategy::Bypass;
        cfg.mode = HaasMode::Standard;
        let std_proc = HaasProcessor::new(cfg);

        cfg.mode = HaasMode::BandProtected;
        let bp_proc = HaasProcessor::new(cfg);

        if let (Ok(mut p_std), Ok(mut p_bp)) = (std_proc, bp_proc) {
            let (mut l1, mut r1) = make_sine_pair(48000.0, 80.0, 4096, 0.5);
            let (mut l2, mut r2) = make_sine_pair(48000.0, 80.0, 4096, 0.5);
            assert!(p_std.process_block(&mut l1, &mut r1).is_ok());
            assert!(p_bp.process_block(&mut l2, &mut r2).is_ok());

            let m_std = analyze_mono_fold(&l1[2048..], &r1[2048..]);
            let m_bp = analyze_mono_fold(&l2[2048..], &r2[2048..]);
            if let (Ok(ms), Ok(mb)) = (m_std, m_bp) {
                assert!(mb.mono_energy_loss_db <= ms.mono_energy_loss_db + 0.05);
            }
        }
    }
}

#[test]
fn correlation_duck_reduces_out_of_phase_energy() {
    let cfg_res = HaasConfig::default_for_sample_rate(48000.0);
    assert!(cfg_res.is_ok());
    if let Ok(mut cfg) = cfg_res {
        cfg.mode = HaasMode::Standard;
        cfg.delay_ms = 10.0;
        cfg.correlation_threshold = 0.5;
        cfg.mono_protection = MonoProtectionStrategy::CorrelationDuck;
        cfg.mono_protection_amount = 1.0;
        cfg.smoothing_ms = 2.0;

        if let Ok(mut proc) = HaasProcessor::new(cfg) {
            let (mut l, r) = make_sine_pair(48000.0, 300.0, 4096, 0.5);
            let mut r_inv: Vec<f32> = r.iter().map(|v| -*v).collect();
            let res = proc.process_block(&mut l, &mut r_inv);
            assert!(res.is_ok());
            if let Ok(metrics) = res {
                assert!(metrics.protection_attenuation < 0.99);
            }
        }
    }
}

#[test]
fn reset_clears_processor_state() {
    let cfg_res = HaasConfig::default_for_sample_rate(48000.0);
    assert!(cfg_res.is_ok());
    if let Ok(cfg) = cfg_res {
        if let Ok(mut proc) = HaasProcessor::new(cfg) {
            let (mut l, mut r) = make_sine_pair(48000.0, 1000.0, 512, 0.8);
            assert!(proc.process_block(&mut l, &mut r).is_ok());
            assert!(proc.metrics().peak_left > 0.0);
            proc.reset();
            assert_eq!(proc.metrics().peak_left, 0.0);
            assert_eq!(proc.metrics().peak_right, 0.0);
            let (out_l, out_r) = proc.process_sample(0.0, 0.0);
            assert_eq!(out_l, 0.0);
            assert_eq!(out_r, 0.0);
        }
    }
}
