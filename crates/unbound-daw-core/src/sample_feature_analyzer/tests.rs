use super::{
    FeatureAnalysisConfig, FeatureAnalyzerError, SILENCE_FLOOR_DB, analyze_interleaved_pcm,
    estimate_true_peak_dbfs, measure_loudness,
};
use std::f64::consts::PI;

fn synth_pulse_track(bpm: f64, duration_sec: f64, sample_rate_hz: u32) -> Vec<f32> {
    let total_frames = (duration_sec * f64::from(sample_rate_hz)).round() as usize;
    let beat_period = (60.0 / bpm) * f64::from(sample_rate_hz);
    let mut pcm = vec![0.0_f32; total_frames];
    let mut beat_idx = 0_usize;
    loop {
        let start = ((beat_idx as f64) * beat_period).round() as usize;
        if start >= total_frames {
            break;
        }
        let burst_len =
            ((0.06 * f64::from(sample_rate_hz)).round() as usize).min(total_frames - start);
        for i in 0..burst_len {
            let t = (i as f64) / f64::from(sample_rate_hz);
            let env = (-t * 55.0).exp();
            let tone = (2.0 * PI * 140.0 * t).sin() + 0.35 * (2.0 * PI * 1_800.0 * t).sin();
            pcm[start + i] += (0.7 * env * tone) as f32;
        }
        beat_idx += 1;
    }
    pcm
}

fn synth_chord(midi_notes: &[i32], duration_sec: f64, sample_rate_hz: u32) -> Vec<f32> {
    let total_frames = (duration_sec * f64::from(sample_rate_hz)).round() as usize;
    let mut pcm = vec![0.0_f32; total_frames];
    let amp = 0.7 / (midi_notes.len().max(1) as f64);
    for (i, slot) in pcm.iter_mut().enumerate() {
        let t = (i as f64) / f64::from(sample_rate_hz);
        let mut sum = 0.0_f64;
        for &midi in midi_notes {
            let freq = 440.0 * 2.0_f64.powf(f64::from(midi - 69) / 12.0);
            sum += (2.0 * PI * freq * t).sin()
                + 0.35 * (2.0 * PI * freq * 2.0 * t).sin()
                + 0.15 * (2.0 * PI * freq * 3.0 * t).sin();
        }
        *slot = (sum * amp) as f32;
    }
    pcm
}

fn synth_sine(freq_hz: f64, peak_linear: f64, duration_sec: f64, sample_rate_hz: u32) -> Vec<f32> {
    let total_frames = (duration_sec * f64::from(sample_rate_hz)).round() as usize;
    let mut pcm = Vec::with_capacity(total_frames);
    for i in 0..total_frames {
        let t = (i as f64) / f64::from(sample_rate_hz);
        pcm.push((peak_linear * (2.0 * PI * freq_hz * t).sin()) as f32);
    }
    pcm
}

fn synth_lcg_noise(duration_sec: f64, sample_rate_hz: u32) -> Vec<f32> {
    let total_frames = (duration_sec * f64::from(sample_rate_hz)).round() as usize;
    let mut state = 0x1234_5678_9abc_def0_u64;
    let mut pcm = Vec::with_capacity(total_frames);
    for _ in 0..total_frames {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let norm = (((state >> 33) as f64) / (f64::from(u32::MAX) * 0.5)) - 1.0;
        pcm.push((norm * 0.4) as f32);
    }
    pcm
}

#[test]
fn detects_bpm_within_one_bpm_for_standard_tempos() -> Result<(), String> {
    let sr = 44_100;
    let config = FeatureAnalysisConfig::new(sr, 1);

    for &target_bpm in &[75.0_f64, 90.0_f64, 120.0_f64, 140.0_f64] {
        let pcm = synth_pulse_track(target_bpm, 4.0, sr);
        let features = analyze_interleaved_pcm(&pcm, &config).map_err(|e| e.to_string())?;
        let err = (f64::from(features.bpm) - target_bpm).abs();
        assert!(
            err <= 1.0,
            "expected BPM near {target_bpm}, got {} (err={err})",
            features.bpm
        );
        assert!(features.bpm_confidence >= 0.5);
        assert!(features.transients.len() >= 5);
    }
    Ok(())
}

#[test]
fn detects_c_major_and_a_minor_keys() -> Result<(), String> {
    let sr = 44_100;
    let config = FeatureAnalysisConfig::new(sr, 1);

    let c_major = synth_chord(&[48, 60, 64, 67, 72], 2.0, sr);
    let c_feat = analyze_interleaved_pcm(&c_major, &config).map_err(|e| e.to_string())?;
    assert_eq!(c_feat.key_pitch_class, 0);
    assert!(!c_feat.key_is_minor);
    assert!(c_feat.key_confidence >= 0.4);

    let a_minor = synth_chord(&[45, 57, 60, 64, 69], 2.0, sr);
    let a_feat = analyze_interleaved_pcm(&a_minor, &config).map_err(|e| e.to_string())?;
    assert_eq!(a_feat.key_pitch_class, 9);
    assert!(a_feat.key_is_minor);
    assert!(a_feat.key_confidence >= 0.4);
    Ok(())
}

#[test]
fn measures_peak_dbfs_lufs_and_true_peak_accurately() -> Result<(), String> {
    let sr = 48_000;
    let amp = 10.0_f64.powf(-6.0 / 20.0);
    let pcm = synth_sine(1_000.0, amp, 2.0, sr);
    let config = FeatureAnalysisConfig::new(sr, 1);

    let features = analyze_interleaved_pcm(&pcm, &config).map_err(|e| e.to_string())?;
    let peak_err = (features.peak_dbfs - (-6.0)).abs();
    assert!(
        peak_err <= 0.05,
        "expected peak near -6.0 dBFS, got {}",
        features.peak_dbfs
    );
    assert!(features.integrated_lufs.is_finite());
    assert!(features.integrated_lufs > -13.0 && features.integrated_lufs < -7.0);

    let stereo_ch = vec![pcm.iter().map(|&v| f64::from(v)).collect::<Vec<f64>>()];
    let loud = measure_loudness(&stereo_ch, sr);
    assert!((loud.true_peak_dbfs - (-6.0)).abs() <= 0.15);

    let quarter_rate: Vec<f64> = (0..128)
        .map(|i| {
            let phase = (i as f64) * PI * 0.5 + PI * 0.25;
            0.5 * phase.sin()
        })
        .collect();
    let sample_peak_db = 20.0 * (0.5 * (PI * 0.25).sin()).log10();
    let tp_db = estimate_true_peak_dbfs(&[quarter_rate]);
    assert!(
        f64::from(tp_db) > sample_peak_db + 1.5,
        "expected true peak ({tp_db}) above sample peak ({sample_peak_db})"
    );
    Ok(())
}

#[test]
fn classifies_one_shot_vs_loop() -> Result<(), String> {
    let sr = 44_100;
    let config = FeatureAnalysisConfig::new(sr, 1);

    let hit_frames = (0.35 * f64::from(sr)) as usize;
    let mut one_shot = vec![0.0_f32; hit_frames];
    for (i, slot) in one_shot.iter_mut().enumerate() {
        let t = (i as f64) / f64::from(sr);
        let env = (-t * 28.0).exp();
        *slot = (0.85 * env * (2.0 * PI * 80.0 * t).sin()) as f32;
    }
    let os_feat = analyze_interleaved_pcm(&one_shot, &config).map_err(|e| e.to_string())?;
    assert!(!os_feat.is_loop);
    assert!(os_feat.auto_tags.contains("one-shot"));

    let loop_pcm = synth_pulse_track(120.0, 4.0, sr);
    let loop_feat = analyze_interleaved_pcm(&loop_pcm, &config).map_err(|e| e.to_string())?;
    assert!(loop_feat.is_loop);
    assert!(loop_feat.loop_confidence >= 0.5);
    assert!(loop_feat.auto_tags.contains("loop"));
    Ok(())
}

#[test]
fn extracts_spectral_brightness_and_flatness() -> Result<(), String> {
    let sr = 44_100;
    let config = FeatureAnalysisConfig::new(sr, 1);

    let low_sine = synth_sine(150.0, 0.5, 1.0, sr);
    let high_sine = synth_sine(6_000.0, 0.5, 1.0, sr);
    let noise = synth_lcg_noise(1.0, sr);

    let low_f = analyze_interleaved_pcm(&low_sine, &config).map_err(|e| e.to_string())?;
    let high_f = analyze_interleaved_pcm(&high_sine, &config).map_err(|e| e.to_string())?;
    let noise_f = analyze_interleaved_pcm(&noise, &config).map_err(|e| e.to_string())?;

    assert!(high_f.brightness_norm > low_f.brightness_norm + 0.5);
    assert!(noise_f.spectral_flatness > low_f.spectral_flatness + 0.4);
    assert!(low_f.auto_tags.contains("low-end"));
    assert!(high_f.auto_tags.contains("bright"));
    Ok(())
}

#[test]
fn handles_silence_dc_short_and_non_finite_safely() -> Result<(), String> {
    let sr = 44_100;
    let config = FeatureAnalysisConfig::new(sr, 1);

    let silence = vec![0.0_f32; sr as usize];
    let sil_f = analyze_interleaved_pcm(&silence, &config).map_err(|e| e.to_string())?;
    assert_eq!(sil_f.integrated_lufs, SILENCE_FLOOR_DB);
    assert_eq!(sil_f.peak_dbfs, SILENCE_FLOOR_DB);
    assert_eq!(sil_f.bpm, 0.0);
    assert!(!sil_f.is_loop);
    assert!(sil_f.auto_tags.contains("silent"));

    let dc = vec![0.5_f32; sr as usize];
    let dc_f = analyze_interleaved_pcm(&dc, &config).map_err(|e| e.to_string())?;
    assert!(dc_f.integrated_lufs.is_finite());
    assert!(dc_f.peak_dbfs.is_finite());
    assert_eq!(dc_f.bpm, 0.0);

    let tiny = vec![0.25_f32; 8];
    let tiny_f = analyze_interleaved_pcm(&tiny, &config).map_err(|e| e.to_string())?;
    assert!(tiny_f.peak_dbfs.is_finite());
    assert!(tiny_f.integrated_lufs.is_finite());
    assert!(!tiny_f.is_loop);

    let with_nan = vec![0.0_f32, 0.1, f32::NAN, 0.2];
    assert_eq!(
        analyze_interleaved_pcm(&with_nan, &config),
        Err(FeatureAnalyzerError::NonFiniteInput { index: 2 })
    );

    let with_inf = vec![0.0_f32, f32::INFINITY, 0.1];
    assert_eq!(
        analyze_interleaved_pcm(&with_inf, &config),
        Err(FeatureAnalyzerError::NonFiniteInput { index: 1 })
    );

    let with_neg_inf = vec![f32::NEG_INFINITY];
    assert_eq!(
        analyze_interleaved_pcm(&with_neg_inf, &config),
        Err(FeatureAnalyzerError::NonFiniteInput { index: 0 })
    );

    assert_eq!(
        analyze_interleaved_pcm(&[], &config),
        Err(FeatureAnalyzerError::EmptyInput)
    );

    let stereo_cfg = FeatureAnalysisConfig::new(sr, 2);
    assert_eq!(
        analyze_interleaved_pcm(&[0.1_f32, 0.2, 0.3], &stereo_cfg),
        Err(FeatureAnalyzerError::MisalignedInterleavedBuffer {
            samples: 3,
            channels: 2,
        })
    );
    Ok(())
}

#[test]
fn output_is_byte_identical_across_hundred_runs() -> Result<(), String> {
    let sr = 44_100;
    let mono = synth_pulse_track(124.0, 2.0, sr);
    let mut stereo = Vec::with_capacity(mono.len() * 2);
    for &s in &mono {
        stereo.push(s);
        stereo.push(s * 0.9);
    }
    let config = FeatureAnalysisConfig::new(sr, 2);
    let baseline = analyze_interleaved_pcm(&stereo, &config).map_err(|e| e.to_string())?;
    let baseline_bytes = serde_json::to_vec(&baseline).map_err(|e| e.to_string())?;

    for _ in 0..100 {
        let current = analyze_interleaved_pcm(&stereo, &config).map_err(|e| e.to_string())?;
        let current_bytes = serde_json::to_vec(&current).map_err(|e| e.to_string())?;
        assert_eq!(current_bytes, baseline_bytes);
    }
    Ok(())
}
