use std::f32::consts::TAU;

use unbound_daw_dsp::forensic_enf_enhance_rt_dsp::{
    ForensicAuditionMode, ForensicEnfEnhanceRtConfig, ForensicEnfEnhanceRtProcessor,
    MAX_FORENSIC_RT_BLOCK_FRAMES,
};

fn default_config(audition_mode: ForensicAuditionMode) -> ForensicEnfEnhanceRtConfig {
    ForensicEnfEnhanceRtConfig {
        sample_rate_hz: 48_000.0,
        nominal_grid_hz: 50.0,
        notch_harmonics: 4,
        notch_q: 12.0,
        notch_enabled: true,
        speech_hpf_hz: 300.0,
        speech_lpf_hz: 3400.0,
        presence_boost_db: 2.5,
        limiter_enabled: true,
        audition_mode,
        ab_crossfade_ms: 0.0,
    }
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f32 = samples.iter().map(|sample| sample * sample).sum();
    (sum / samples.len() as f32).sqrt()
}

#[test]
fn rt_processor_matches_offline_reference_and_suppresses_50hz_hum() {
    let config = default_config(ForensicAuditionMode::EnhancedSpeech);
    let total_frames = MAX_FORENSIC_RT_BLOCK_FRAMES;
    let block_frames = 256_usize;
    let mut input = Vec::with_capacity(total_frames);
    for idx in 0..total_frames {
        let t = idx as f32 / config.sample_rate_hz;
        let hum = (TAU * 50.03 * t).sin() * 0.4;
        let speech = (TAU * 1000.0 * t).sin() * 0.25;
        input.push(hum + speech);
    }

    let offline_res = ForensicEnfEnhanceRtProcessor::render_offline_reference(config, &input);
    assert!(offline_res.is_ok());
    let (offline_out, offline_tel) = match offline_res {
        Ok(pair) => pair,
        Err(_) => return,
    };

    let mut proc = match ForensicEnfEnhanceRtProcessor::new(config) {
        Ok(instance) => instance,
        Err(_) => return,
    };
    let mut rt_out = vec![0.0_f32; total_frames];
    let mut last_tel = offline_tel;
    for offset in (0..total_frames).step_by(block_frames) {
        let end = (offset + block_frames).min(total_frames);
        let res = proc.process_mono_block_rt(&input[offset..end], &mut rt_out[offset..end]);
        assert!(res.is_ok());
        if let Ok(tel) = res {
            last_tel = tel;
        }
    }

    let max_err = rt_out
        .iter()
        .zip(offline_out.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_err <= 1.0e-6);
    assert_eq!(last_tel.processed_frames, total_frames as u64);
    assert!(last_tel.estimated_enf_hz.is_finite());

    let mut hum_only = Vec::with_capacity(total_frames * 4);
    for idx in 0..total_frames * 4 {
        let t = idx as f32 / config.sample_rate_hz;
        hum_only.push((TAU * 50.0 * t).sin() * 0.5);
    }
    let hum_res = ForensicEnfEnhanceRtProcessor::render_offline_reference(config, &hum_only);
    assert!(hum_res.is_ok());
    if let Ok((hum_out, _)) = hum_res {
        let tail_start = hum_out.len() / 2;
        let in_rms = rms(&hum_only[tail_start..]);
        let out_rms = rms(&hum_out[tail_start..]);
        assert!(out_rms < in_rms * 0.1);
    }
}

#[test]
fn original_read_only_mode_passthrough_and_nan_sanitization() {
    let config = default_config(ForensicAuditionMode::OriginalReadOnly);
    let mut proc = match ForensicEnfEnhanceRtProcessor::new(config) {
        Ok(instance) => instance,
        Err(_) => return,
    };
    let input = [0.2_f32, -0.35, f32::NAN, f32::INFINITY, 1.0e-30, 0.15];
    let mut output = [0.0_f32; 6];
    let res = proc.process_mono_block_rt(&input, &mut output);
    assert!(res.is_ok());
    if let Ok(tel) = res {
        assert_eq!(tel.sanitized_sample_count, 3);
        assert_eq!(tel.processed_frames, 6);
    }
    assert!(output.iter().all(|sample| sample.is_finite()));
    assert!((output[0] - 0.2).abs() <= 1.0e-6);
    assert!((output[1] + 0.35).abs() <= 1.0e-6);
    assert_eq!(output[2], 0.0);
    assert_eq!(output[3], 0.0);
    assert_eq!(output[4], 0.0);
    assert!((output[5] - 0.15).abs() <= 1.0e-6);
}
