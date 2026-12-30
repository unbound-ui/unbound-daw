use std::f64::consts::PI;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::broadcast_voice_dsp::{
    BroadcastVoiceChain, BroadcastVoiceConfig, BroadcastVoiceDspError, DuganAutoMixer,
    DynamicNarrowbandDeEsser, MAX_DUGAN_CHANNELS, MultiSpeakerAutoLeveler, PlosiveHighPassFilter,
    SPECTRAL_FFT_SIZE, SpectralNoiseReducer, VoiceMacroPreset,
};
use unbound_daw_dsp::{DeterministicRng, RenderSeed};

const SAMPLE_RATE_HZ: f64 = 48_000.0;

fn rms_dbfs(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return -120.0;
    }
    let mean_sq = samples
        .iter()
        .map(|&s| {
            let v = f64::from(s);
            v * v
        })
        .sum::<f64>()
        / samples.len() as f64;
    if mean_sq <= 1e-12 {
        -120.0
    } else {
        10.0 * mean_sq.log10()
    }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn synth_voice_harmonic(sample_rate_hz: f64, frames: usize, rms_db: f64, base_hz: f64) -> Vec<f32> {
    let mut buf = Vec::with_capacity(frames);
    let mut sum_sq = 0.0;
    for i in 0..frames {
        let t = i as f64 / sample_rate_hz;
        let v = 0.50 * (2.0 * PI * base_hz * t).sin()
            + 0.30 * (2.0 * PI * (base_hz * 2.0) * t).sin()
            + 0.20 * (2.0 * PI * (base_hz * 3.0) * t).sin()
            + 0.12 * (2.0 * PI * (base_hz * 5.0) * t).sin();
        sum_sq += v * v;
        buf.push(v);
    }
    let current_rms = (sum_sq / frames.max(1) as f64).sqrt().max(1e-12);
    let target_rms = db_to_linear(rms_db);
    let scale = target_rms / current_rms;
    buf.into_iter().map(|v| (v * scale) as f32).collect()
}

fn synth_broadband_noise(seed: u64, frames: usize, rms_db: f64) -> Vec<f32> {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut raw = Vec::with_capacity(frames);
    let mut sum_sq = 0.0;
    for _ in 0..frames {
        let v = rng.next_f64_bipolar();
        sum_sq += v * v;
        raw.push(v);
    }
    let current_rms = (sum_sq / frames.max(1) as f64).sqrt().max(1e-12);
    let target_rms = db_to_linear(rms_db);
    let scale = target_rms / current_rms;
    raw.into_iter().map(|v| (v * scale) as f32).collect()
}

#[test]
fn dugan_two_channel_crosstalk_suppression_and_unity_noise_sum() {
    let mut mixer = DuganAutoMixer::new(SAMPLE_RATE_HZ, 2).expect("create 2ch dugan mixer");
    let frames = 24_000;
    let mut ch_a = synth_voice_harmonic(SAMPLE_RATE_HZ, frames, -14.0, 180.0);
    let mut ch_b = synth_voice_harmonic(SAMPLE_RATE_HZ, frames, -26.0, 180.0);
    let ch_b_in_db = rms_dbfs(&ch_b[frames / 2..]);

    let mut gains_db = [0.0; MAX_DUGAN_CHANNELS];
    for start in (0..frames).step_by(128) {
        let end = (start + 128).min(frames);
        let mut refs: [&mut [f32]; 2] = [&mut ch_a[start..end], &mut ch_b[start..end]];
        gains_db = mixer
            .process_multichannel_block(&mut refs)
            .expect("process dugan block");
    }

    let ch_b_out_db = rms_dbfs(&ch_b[frames / 2..]);
    let ch_b_attenuation_db = ch_b_in_db - ch_b_out_db;
    assert!(
        ch_b_attenuation_db >= 10.0,
        "expected ch_b crosstalk attenuation >= 10 dB, got {ch_b_attenuation_db:.2} dB"
    );

    let gain_sum_linear = db_to_linear(gains_db[0]) + db_to_linear(gains_db[1]);
    let gain_sum_db = 20.0 * gain_sum_linear.log10();
    assert!(
        gain_sum_db.abs() <= 0.5,
        "expected Dugan total noise gain within +-0.5 dB, got {gain_sum_db:.3} dB"
    );

    let mut ch_a2 = synth_voice_harmonic(SAMPLE_RATE_HZ, frames, -26.0, 220.0);
    let mut ch_b2 = synth_voice_harmonic(SAMPLE_RATE_HZ, frames, -14.0, 220.0);
    let ch_a2_in_db = rms_dbfs(&ch_a2[frames / 2..]);
    for start in (0..frames).step_by(128) {
        let end = (start + 128).min(frames);
        let mut refs: [&mut [f32]; 2] = [&mut ch_a2[start..end], &mut ch_b2[start..end]];
        gains_db = mixer
            .process_multichannel_block(&mut refs)
            .expect("process swapped dugan block");
    }
    let ch_a2_attenuation_db = ch_a2_in_db - rms_dbfs(&ch_a2[frames / 2..]);
    assert!(
        ch_a2_attenuation_db >= 10.0,
        "expected ch_a crosstalk attenuation >= 10 dB, got {ch_a2_attenuation_db:.2} dB"
    );
    let swapped_sum_db = 20.0 * (db_to_linear(gains_db[0]) + db_to_linear(gains_db[1])).log10();
    assert!(
        swapped_sum_db.abs() <= 0.5,
        "expected swapped Dugan total noise gain within +-0.5 dB, got {swapped_sum_db:.3} dB"
    );
}

#[test]
fn dugan_eight_channel_roundtable_weights_and_zero_alloc() {
    let mut mixer =
        DuganAutoMixer::new(SAMPLE_RATE_HZ, MAX_DUGAN_CHANNELS).expect("create 8ch dugan mixer");
    mixer
        .set_channel_weight(0, 1.5)
        .expect("set host channel weight");
    mixer
        .set_channel_weight(3, 0.75)
        .expect("set guest channel weight");

    let frames = 128 * 32;
    let mut bufs: Vec<Vec<f32>> = (0..MAX_DUGAN_CHANNELS)
        .map(|ch| {
            let level = if ch == 0 { -14.0 } else { -30.0 };
            synth_voice_harmonic(SAMPLE_RATE_HZ, frames, level, 160.0 + ch as f64 * 25.0)
        })
        .collect();

    let mut last_gains = [0.0; MAX_DUGAN_CHANNELS];
    let mut scratch = [[0.0_f32; 128]; MAX_DUGAN_CHANNELS];

    assert_no_alloc(|| {
        for block in 0..(frames / 128) {
            let start = block * 128;
            for ch in 0..MAX_DUGAN_CHANNELS {
                scratch[ch].copy_from_slice(&bufs[ch][start..start + 128]);
            }
            let [s0, s1, s2, s3, s4, s5, s6, s7] = &mut scratch;
            let mut refs: [&mut [f32]; MAX_DUGAN_CHANNELS] = [s0, s1, s2, s3, s4, s5, s6, s7];
            last_gains = mixer
                .process_multichannel_block(&mut refs)
                .expect("8ch dugan block");
            for ch in 0..MAX_DUGAN_CHANNELS {
                bufs[ch][start..start + 128].copy_from_slice(&scratch[ch]);
            }
        }
    });

    assert!(
        last_gains[0] > -2.0,
        "active speaker should stay near unity, got {:.2} dB",
        last_gains[0]
    );
    for (ch, &gain_db) in last_gains.iter().enumerate().skip(1) {
        assert!(
            gain_db <= -10.0,
            "inactive channel {ch} should be attenuated >= 10 dB, got {gain_db:.2} dB"
        );
    }

    let linear_sum: f64 = last_gains.iter().map(|&db| db_to_linear(db)).sum();
    let total_db = 20.0 * linear_sum.log10();
    assert!(
        total_db.abs() <= 0.5,
        "8ch Dugan total gain deviation exceeded +-0.5 dB: {total_db:.3} dB"
    );
}

#[test]
fn auto_leveler_converges_loud_and_quiet_speakers_without_lifting_silence() {
    let seg_frames = 48_000;
    let quiet_speech = synth_voice_harmonic(SAMPLE_RATE_HZ, seg_frames, -28.0, 200.0);
    let silence_noise = synth_broadband_noise(42, seg_frames, -56.0);
    let loud_speech = synth_voice_harmonic(SAMPLE_RATE_HZ, seg_frames, -12.0, 230.0);

    let silence_in_db = rms_dbfs(&silence_noise[seg_frames / 2..]);

    let mut leveler = MultiSpeakerAutoLeveler::new(SAMPLE_RATE_HZ, -16.0, 18.0);
    let mut out_quiet = Vec::with_capacity(seg_frames);
    let mut out_silence = Vec::with_capacity(seg_frames);
    let mut out_loud = Vec::with_capacity(seg_frames);

    for &s in &quiet_speech {
        let (y, _) = leveler.process_sample(f64::from(s));
        out_quiet.push(y as f32);
    }
    for &s in &silence_noise {
        let (y, _) = leveler.process_sample(f64::from(s));
        out_silence.push(y as f32);
    }
    for &s in &loud_speech {
        let (y, _) = leveler.process_sample(f64::from(s));
        out_loud.push(y as f32);
    }

    let quiet_out_db = rms_dbfs(&out_quiet[seg_frames / 2..]);
    let loud_out_db = rms_dbfs(&out_loud[seg_frames / 2..]);
    let silence_out_db = rms_dbfs(&out_silence[seg_frames / 2..]);

    let rms_diff = (quiet_out_db - loud_out_db).abs();
    assert!(
        rms_diff <= 3.0,
        "expected leveled RMS diff <= 3.0 dB, got {rms_diff:.2} dB (quiet={quiet_out_db:.2}, loud={loud_out_db:.2})"
    );
    let silence_lift = silence_out_db - silence_in_db;
    assert!(
        silence_lift <= 2.0,
        "expected silence noise lift <= 2.0 dB, got {silence_lift:.2} dB"
    );
}

#[test]
fn de_esser_and_plosive_hpf_attenuate_artifacts_while_preserving_midband() {
    let frames = 24_000;
    let body_sig = synth_voice_harmonic(SAMPLE_RATE_HZ, frames, -18.0, 500.0);
    let sib_sig: Vec<f32> = (0..frames)
        .map(|i| {
            let t = i as f64 / SAMPLE_RATE_HZ;
            (db_to_linear(-10.0) * std::f64::consts::SQRT_2 * (2.0 * PI * 7_000.0 * t).sin()) as f32
        })
        .collect();
    let plosive_sig: Vec<f32> = (0..frames)
        .map(|i| {
            let t = i as f64 / SAMPLE_RATE_HZ;
            (db_to_linear(-8.0) * std::f64::consts::SQRT_2 * (2.0 * PI * 75.0 * t).sin()) as f32
        })
        .collect();

    let mut de_esser = DynamicNarrowbandDeEsser::new(SAMPLE_RATE_HZ, 7_000.0, -24.0, 12.0);
    let sib_out: Vec<f32> = sib_sig
        .iter()
        .map(|&s| de_esser.process_sample(f64::from(s)).0 as f32)
        .collect();
    let sib_attenuation = rms_dbfs(&sib_sig[frames / 2..]) - rms_dbfs(&sib_out[frames / 2..]);
    assert!(
        sib_attenuation >= 6.0,
        "expected 7 kHz sibilance attenuation >= 6.0 dB, got {sib_attenuation:.2} dB"
    );

    let mut de_esser_body = DynamicNarrowbandDeEsser::new(SAMPLE_RATE_HZ, 7_000.0, -24.0, 12.0);
    let body_de_out: Vec<f32> = body_sig
        .iter()
        .map(|&s| de_esser_body.process_sample(f64::from(s)).0 as f32)
        .collect();
    let body_de_dev =
        (rms_dbfs(&body_sig[frames / 2..]) - rms_dbfs(&body_de_out[frames / 2..])).abs();
    assert!(
        body_de_dev <= 0.5,
        "expected 500-2000 Hz body deviation <= 0.5 dB through de-esser, got {body_de_dev:.3} dB"
    );

    let mut hpf = PlosiveHighPassFilter::new(SAMPLE_RATE_HZ, 100.0, 0.70);
    let plosive_out: Vec<f32> = plosive_sig
        .iter()
        .map(|&s| hpf.process_sample(f64::from(s)).0 as f32)
        .collect();
    let plosive_attenuation =
        rms_dbfs(&plosive_sig[frames / 2..]) - rms_dbfs(&plosive_out[frames / 2..]);
    assert!(
        plosive_attenuation >= 8.0,
        "expected 75 Hz plosive attenuation >= 8.0 dB, got {plosive_attenuation:.2} dB"
    );

    let mut hpf_body = PlosiveHighPassFilter::new(SAMPLE_RATE_HZ, 100.0, 0.70);
    let body_hpf_out: Vec<f32> = body_sig
        .iter()
        .map(|&s| hpf_body.process_sample(f64::from(s)).0 as f32)
        .collect();
    let body_hpf_dev =
        (rms_dbfs(&body_sig[frames / 2..]) - rms_dbfs(&body_hpf_out[frames / 2..])).abs();
    assert!(
        body_hpf_dev <= 0.5,
        "expected 500-2000 Hz body deviation <= 0.5 dB through plosive HPF, got {body_hpf_dev:.3} dB"
    );
}

#[test]
fn spectral_denoise_ola_reconstruction_and_broadband_snr_improvement() {
    let frames = 4_096;
    let src = synth_voice_harmonic(SAMPLE_RATE_HZ, frames, -16.0, 320.0);
    let mut unity = SpectralNoiseReducer::new(0.0, 0.08);
    assert_eq!(unity.latency_samples(), SPECTRAL_FFT_SIZE);
    let out: Vec<f32> = src
        .iter()
        .map(|&s| unity.process_sample(f64::from(s)) as f32)
        .collect();

    let mut max_err = 0.0_f32;
    for i in SPECTRAL_FFT_SIZE..frames {
        let err = (out[i] - src[i - SPECTRAL_FFT_SIZE]).abs();
        max_err = max_err.max(err);
    }
    assert!(
        max_err <= 1e-5,
        "4x Hann OLA unity reconstruction error too large: {max_err}"
    );

    let noise_lead_frames = 24_000;
    let speech_frames = 24_000;
    let total = noise_lead_frames + speech_frames;
    let noise = synth_broadband_noise(2026, total, -42.0);
    let speech = synth_voice_harmonic(SAMPLE_RATE_HZ, speech_frames, -16.0, 260.0);

    let mut noisy = noise.clone();
    for i in 0..speech_frames {
        noisy[noise_lead_frames + i] += speech[i];
    }

    let mut reducer = SpectralNoiseReducer::new(0.75, 0.06);
    let denoised: Vec<f32> = noisy
        .iter()
        .map(|&s| reducer.process_sample(f64::from(s)) as f32)
        .collect();

    let noise_in_db =
        rms_dbfs(&noise[noise_lead_frames / 2..noise_lead_frames - SPECTRAL_FFT_SIZE]);
    let noise_out_db =
        rms_dbfs(&denoised[noise_lead_frames / 2 + SPECTRAL_FFT_SIZE..noise_lead_frames]);
    let noise_reduction_db = noise_in_db - noise_out_db;
    assert!(
        noise_reduction_db >= 10.0,
        "expected stationary -42 dBFS noise reduction >= 10.0 dB, got {noise_reduction_db:.2} dB"
    );

    let speech_in_db =
        rms_dbfs(&noisy[noise_lead_frames + speech_frames / 2..total - SPECTRAL_FFT_SIZE]);
    let speech_out_db =
        rms_dbfs(&denoised[noise_lead_frames + speech_frames / 2 + SPECTRAL_FFT_SIZE..total]);
    let snr_in = speech_in_db - noise_in_db;
    let snr_out = speech_out_db - noise_out_db;
    let snr_gain = snr_out - snr_in;
    assert!(
        snr_gain >= 8.0,
        "expected net speech SNR improvement >= 8.0 dB, got {snr_gain:.2} dB (in={snr_in:.2}, out={snr_out:.2})"
    );
}

#[test]
fn broadcast_chain_rt_zero_alloc_parity_across_block_sizes_and_nan_immunity() {
    let config = BroadcastVoiceConfig::from_macro_preset(VoiceMacroPreset::ClearVoice);
    let total_frames = 4_096;
    let voice = synth_voice_harmonic(SAMPLE_RATE_HZ, total_frames, -20.0, 210.0);
    let noise = synth_broadband_noise(99, total_frames, -44.0);
    let input: Vec<f32> = voice.iter().zip(noise.iter()).map(|(v, n)| v + n).collect();

    let (offline_out, offline_telemetry) =
        BroadcastVoiceChain::render_offline_mono(SAMPLE_RATE_HZ, config, &input)
            .expect("offline mono render");
    assert_eq!(offline_out.len(), total_frames);
    assert!(offline_telemetry.denoise_floor_dbfs.is_finite());

    for &block_size in &[64_usize, 128, 256, 512] {
        let mut chain =
            BroadcastVoiceChain::new(SAMPLE_RATE_HZ, config).expect("create broadcast chain");
        assert_eq!(chain.latency_samples(), SPECTRAL_FFT_SIZE);
        let mut rt_out = input.clone();

        assert_no_alloc(|| {
            for start in (0..total_frames).step_by(block_size) {
                let end = (start + block_size).min(total_frames);
                let _ = chain
                    .process_mono_block(&mut rt_out[start..end])
                    .expect("process mono block");
            }
        });

        let mut max_diff = 0.0_f32;
        for i in 0..total_frames {
            max_diff = max_diff.max((rt_out[i] - offline_out[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "RT block_size={block_size} vs offline diff exceeded 1e-6: {max_diff}"
        );
    }

    let mut chain =
        BroadcastVoiceChain::new(SAMPLE_RATE_HZ, config).expect("create chain for nan test");
    let mut dirty = [0.1_f32; 256];
    dirty[0] = f32::NAN;
    dirty[17] = f32::INFINITY;
    dirty[63] = f32::NEG_INFINITY;
    dirty[129] = 1e-40_f32;
    let tel = chain
        .process_mono_block(&mut dirty)
        .expect("process dirty samples");
    assert!(dirty.iter().all(|s| s.is_finite()));
    assert!(tel.plosive_gr_db.is_finite());
    assert!(tel.denoise_floor_dbfs.is_finite());
    assert!(tel.de_esser_gr_db.is_finite());
    assert!(tel.gate_gr_db.is_finite());
    assert!(tel.leveler_gain_db.is_finite());
}

#[test]
fn macro_presets_bypass_and_validation_errors() {
    for preset in [
        VoiceMacroPreset::ClearVoice,
        VoiceMacroPreset::RadioWarmth,
        VoiceMacroPreset::RoundtableBalance,
    ] {
        let cfg = BroadcastVoiceConfig::from_macro_preset(preset);
        cfg.validate().expect("preset config must validate");
        let mut chain = BroadcastVoiceChain::new(SAMPLE_RATE_HZ, cfg).expect("create preset chain");
        let mut block = synth_voice_harmonic(SAMPLE_RATE_HZ, 512, -18.0, 240.0);
        let tel = chain.process_mono_block(&mut block).expect("run preset");
        assert!(tel.leveler_gain_db.is_finite());
    }

    let mut bypass_cfg = BroadcastVoiceConfig::from_macro_preset(VoiceMacroPreset::ClearVoice);
    bypass_cfg.bypass = true;
    let mut bypass_chain =
        BroadcastVoiceChain::new(SAMPLE_RATE_HZ, bypass_cfg).expect("create bypass chain");
    assert_eq!(bypass_chain.latency_samples(), SPECTRAL_FFT_SIZE);
    let src = synth_voice_harmonic(SAMPLE_RATE_HZ, 1024, -18.0, 300.0);
    let mut out = src.clone();
    bypass_chain
        .process_mono_block(&mut out)
        .expect("process bypass");
    for i in SPECTRAL_FFT_SIZE..1024 {
        assert!((out[i] - src[i - SPECTRAL_FFT_SIZE]).abs() <= 1e-6);
    }

    let bad_cfg = BroadcastVoiceConfig {
        denoise_floor_beta: 0.99,
        ..Default::default()
    };
    assert!(matches!(
        bad_cfg.validate(),
        Err(BroadcastVoiceDspError::InvalidParameter {
            name: "denoise_floor_beta",
            ..
        })
    ));
    assert!(matches!(
        BroadcastVoiceChain::new(0.0, BroadcastVoiceConfig::default()),
        Err(BroadcastVoiceDspError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        DuganAutoMixer::new(SAMPLE_RATE_HZ, 0),
        Err(BroadcastVoiceDspError::InvalidChannelCount { .. })
    ));
    assert!(matches!(
        DuganAutoMixer::new(SAMPLE_RATE_HZ, MAX_DUGAN_CHANNELS + 1),
        Err(BroadcastVoiceDspError::InvalidChannelCount { .. })
    ));

    let mut mixer = DuganAutoMixer::new(SAMPLE_RATE_HZ, 2).expect("create mixer");
    assert!(matches!(
        mixer.set_channel_weight(2, 1.0),
        Err(BroadcastVoiceDspError::ChannelOutOfRange { .. })
    ));
    assert!(matches!(
        mixer.set_channel_weight(0, 10.0),
        Err(BroadcastVoiceDspError::InvalidParameter { .. })
    ));
    let mut b0 = [0.0_f32; 64];
    let mut b1 = [0.0_f32; 32];
    let mut refs: [&mut [f32]; 2] = [&mut b0, &mut b1];
    assert!(matches!(
        mixer.process_multichannel_block(&mut refs),
        Err(BroadcastVoiceDspError::BufferLengthMismatch { .. })
    ));
}
