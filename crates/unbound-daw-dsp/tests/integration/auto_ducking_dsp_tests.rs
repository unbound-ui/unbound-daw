use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::auto_ducking_dsp::{
    AutoDuckingConfig, AutoDuckingDspError, DuckingPhase, OfflineSilenceDetector,
    SilenceDetectorConfig, SmartSidechainDucker, detect_silence_candidates_offline,
};
use unbound_daw_dsp::{DeterministicRng, RenderSeed};

fn sine_wave(sample_rate_hz: f64, freq_hz: f64, amplitude: f64, len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| (amplitude * (TAU * freq_hz * i as f64 / sample_rate_hz).sin()) as f32)
        .collect()
}

fn rms_dbfs(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return -240.0;
    }
    let sum_sq: f64 = samples
        .iter()
        .map(|&s| {
            let v = f64::from(s);
            v * v
        })
        .sum();
    let rms = (sum_sq / samples.len() as f64).sqrt();
    20.0 * rms.max(1e-12).log10()
}

fn db_to_amp(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}

#[test]
fn lookahead_pre_attenuates_and_hold_prevents_word_pause_pumping() {
    let sr = 48_000.0;
    let config = AutoDuckingConfig {
        threshold_dbfs: -30.0,
        duck_depth_db: -12.0,
        lookahead_ms: 15.0,
        attack_ms: 12.0,
        hold_ms: 350.0,
        release_ms: 200.0,
        low_band_weight: 1.0,
        voice_band_weight: 1.0,
        high_band_weight: 1.0,
        bypass: false,
    };

    let ms_to_frames = |ms: usize| (ms * 48_000) / 1000;
    let total_frames = ms_to_frames(1800);
    let music_l = sine_wave(sr, 1000.0, 0.5, total_frames);
    let music_r = music_l.clone();

    let word1_start = ms_to_frames(300);
    let word1_end = ms_to_frames(700);
    let word2_start = ms_to_frames(900);
    let word2_end = ms_to_frames(1300);

    let mut voice = vec![0.0_f32; total_frames];
    for (i, sample) in voice.iter_mut().enumerate() {
        if (word1_start..word1_end).contains(&i) || (word2_start..word2_end).contains(&i) {
            *sample = (0.35 * (TAU * 320.0 * i as f64 / sr).sin()) as f32;
        }
    }

    let mut ducker = SmartSidechainDucker::new(sr, config).expect("valid config");
    let lookahead_samples = ducker.latency_samples();
    assert_eq!(lookahead_samples, ms_to_frames(15));

    let block_size = 128;
    let mut out_l = music_l.clone();
    let mut out_r = music_r.clone();
    let mut duck_trace_db = Vec::new();
    let mut seen_attacking = false;
    let mut seen_holding = false;
    let mut seen_releasing = false;

    let mut offset = 0;
    while offset < total_frames {
        let end = (offset + block_size).min(total_frames);
        let telemetry = ducker
            .process_stereo_block(
                &mut out_l[offset..end],
                &mut out_r[offset..end],
                &voice[offset..end],
            )
            .expect("process block");
        match telemetry.phase {
            DuckingPhase::Attacking => seen_attacking = true,
            DuckingPhase::Holding => seen_holding = true,
            DuckingPhase::Releasing => seen_releasing = true,
            DuckingPhase::Idle => {}
        }
        duck_trace_db.push((offset, telemetry.total_duck_db));
        offset = end;
    }

    assert!(seen_attacking);
    assert!(seen_holding);
    assert!(seen_releasing);

    let mut min_pause_duck = 0.0_f64;
    let mut max_pause_duck = -100.0_f64;
    let pause_start = word1_end + ms_to_frames(10);
    let pause_end = word2_start - ms_to_frames(10);
    for &(pos, duck_db) in &duck_trace_db {
        if pos >= pause_start && pos <= pause_end {
            min_pause_duck = min_pause_duck.min(duck_db);
            max_pause_duck = max_pause_duck.max(duck_db);
        }
    }
    let pause_fluctuation_db = (max_pause_duck - min_pause_duck).abs();
    assert!(
        pause_fluctuation_db <= 0.25,
        "pause fluctuation {pause_fluctuation_db} dB exceeded 0.25 dB"
    );

    let baseline_rms_db = rms_dbfs(&out_l[ms_to_frames(100)..ms_to_frames(200)]);
    let pre_onset_window_start = word1_start + ms_to_frames(5);
    let pre_onset_window_end = word1_start + lookahead_samples;
    let pre_onset_rms_db = rms_dbfs(&out_l[pre_onset_window_start..pre_onset_window_end]);
    assert!(
        pre_onset_rms_db < baseline_rms_db - 2.0,
        "expected lookahead pre-attenuation before delayed onset: baseline={baseline_rms_db:.2} dB, pre_onset={pre_onset_rms_db:.2} dB"
    );
}

#[test]
fn multiband_lr4_carves_voice_band_deeper_than_low_band() {
    let sr = 48_000.0;
    let config = AutoDuckingConfig {
        threshold_dbfs: -30.0,
        duck_depth_db: -14.0,
        lookahead_ms: 10.0,
        attack_ms: 8.0,
        hold_ms: 200.0,
        release_ms: 200.0,
        low_band_weight: 0.25,
        voice_band_weight: 1.0,
        high_band_weight: 0.35,
        bypass: false,
    };

    let len = 48_000;
    let voice_active = sine_wave(sr, 400.0, 0.4, len);
    let voice_silent = vec![0.0_f32; len];

    let tone_80hz = sine_wave(sr, 80.0, 0.5, len);
    let tone_1khz = sine_wave(sr, 1000.0, 0.5, len);

    let (low_dry, _, _) = SmartSidechainDucker::render_offline_stereo(
        sr,
        config,
        &tone_80hz,
        &tone_80hz,
        &voice_silent,
    )
    .expect("low dry");
    let (low_ducked, _, _) = SmartSidechainDucker::render_offline_stereo(
        sr,
        config,
        &tone_80hz,
        &tone_80hz,
        &voice_active,
    )
    .expect("low ducked");

    let (mid_dry, _, _) = SmartSidechainDucker::render_offline_stereo(
        sr,
        config,
        &tone_1khz,
        &tone_1khz,
        &voice_silent,
    )
    .expect("mid dry");
    let (mid_ducked, _, telemetry) = SmartSidechainDucker::render_offline_stereo(
        sr,
        config,
        &tone_1khz,
        &tone_1khz,
        &voice_active,
    )
    .expect("mid ducked");

    let measure_slice = 24_000..44_000;
    let low_atten_db =
        rms_dbfs(&low_dry[measure_slice.clone()]) - rms_dbfs(&low_ducked[measure_slice.clone()]);
    let mid_atten_db =
        rms_dbfs(&mid_dry[measure_slice.clone()]) - rms_dbfs(&mid_ducked[measure_slice]);

    assert!(
        mid_atten_db - low_atten_db >= 6.0,
        "voice band attenuation ({mid_atten_db:.2} dB) must be >= 6.0 dB deeper than low band ({low_atten_db:.2} dB)"
    );
    assert!(telemetry.voice_band_duck_db <= -10.0);
    assert!(telemetry.speech_activity > 0.9);
}

#[test]
fn lr4_crossover_has_flat_magnitude_when_idle() {
    let sr = 48_000.0;
    let config = AutoDuckingConfig {
        lookahead_ms: 0.0,
        ..AutoDuckingConfig::default()
    };
    let len = 48_000;
    let voice_silent = vec![0.0_f32; len];

    for freq_hz in [80.0, 250.0, 1000.0, 4000.0, 10_000.0] {
        let tone = sine_wave(sr, freq_hz, 0.5, len);
        let (out_l, _, _) =
            SmartSidechainDucker::render_offline_stereo(sr, config, &tone, &tone, &voice_silent)
                .expect("idle render");
        let in_db = rms_dbfs(&tone[12_000..44_000]);
        let out_db = rms_dbfs(&out_l[12_000..44_000]);
        let diff_db = (out_db - in_db).abs();
        assert!(
            diff_db < 0.05,
            "LR4 idle magnitude ripple at {freq_hz} Hz was {diff_db:.4} dB"
        );
    }
}

#[test]
fn offline_vad_detects_four_known_silences_within_25ms_and_preserves_speech() {
    let sr = 48_000.0;
    let frames_per_ms = 48_usize;
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0x504F_4443_4153_5433));

    let noise_amp = db_to_amp(-55.0) * 3.0_f64.sqrt();
    let vowel_amp = db_to_amp(-18.0) * 2.0_f64.sqrt();
    let consonant_amp = db_to_amp(-34.0) * 2.0_f64.sqrt();

    let mut dialogue = Vec::new();
    let mut expected_silences: Vec<(u64, u64)> = Vec::new();

    let append_speech = |buf: &mut Vec<f32>,
                         rng: &mut DeterministicRng,
                         duration_ms: usize,
                         phase_offset: usize| {
        let count = duration_ms * frames_per_ms;
        let vowel_end = (count * 7) / 10;
        for i in 0..count {
            let t = (phase_offset + i) as f64 / sr;
            let noise = rng.next_f64_bipolar() * noise_amp;
            let sig = if i < vowel_end {
                vowel_amp * (0.65 * (TAU * 210.0 * t).sin() + 0.35 * (TAU * 420.0 * t).sin())
            } else {
                consonant_amp * (TAU * 5200.0 * t).sin()
            };
            buf.push((sig + noise) as f32);
        }
    };

    let mut append_silence =
        |buf: &mut Vec<f32>, rng: &mut DeterministicRng, duration_ms: usize, record: bool| {
            let start = buf.len() as u64;
            let count = duration_ms * frames_per_ms;
            for _ in 0..count {
                let noise = rng.next_f64_bipolar() * noise_amp;
                buf.push(noise as f32);
            }
            let end = buf.len() as u64;
            if record {
                expected_silences.push((start, end));
            }
        };

    append_speech(&mut dialogue, &mut rng, 600, 0);
    append_silence(&mut dialogue, &mut rng, 1200, true);
    append_speech(&mut dialogue, &mut rng, 450, 1000);
    append_silence(&mut dialogue, &mut rng, 220, false);
    append_speech(&mut dialogue, &mut rng, 500, 2000);
    append_silence(&mut dialogue, &mut rng, 1200, true);
    append_speech(&mut dialogue, &mut rng, 550, 3000);
    append_silence(&mut dialogue, &mut rng, 1200, true);
    append_speech(&mut dialogue, &mut rng, 480, 4000);
    append_silence(&mut dialogue, &mut rng, 1200, true);
    append_speech(&mut dialogue, &mut rng, 520, 5000);

    let config = SilenceDetectorConfig {
        silence_threshold_dbfs: -45.0,
        reopen_margin_db: 4.0,
        zcr_speech_min: 0.005,
        zcr_speech_max: 0.45,
        min_silence_ms: 500,
        keep_pause_ms: 200,
    };

    let candidates = detect_silence_candidates_offline(sr, &dialogue, config).expect("vad detect");
    assert_eq!(candidates.len(), 4);

    let detector = OfflineSilenceDetector::new(sr, config).expect("detector new");
    let repeated = detector.detect(&dialogue).expect("repeat detect");
    assert_eq!(candidates, repeated);

    let tolerance_frames = 25 * frames_per_ms as u64;
    for (idx, (cand, &(exp_start, exp_end))) in
        candidates.iter().zip(expected_silences.iter()).enumerate()
    {
        let start_err = cand.start_frame.abs_diff(exp_start);
        let end_err = cand.end_frame.abs_diff(exp_end);
        assert!(
            start_err <= tolerance_frames,
            "silence #{idx} start error {start_err} frames exceeded {tolerance_frames}"
        );
        assert!(
            end_err <= tolerance_frames,
            "silence #{idx} end error {end_err} frames exceeded {tolerance_frames}"
        );
        assert!(cand.start_frame < cand.trim_start_frame);
        assert!(cand.trim_start_frame < cand.trim_end_frame);
        assert!(cand.trim_end_frame < cand.end_frame);
        assert!((950..=1050).contains(&cand.saved_ms));
        assert!(cand.mean_energy_dbfs < -48.0);
        if idx > 0 {
            assert!(candidates[idx - 1].end_frame <= cand.start_frame);
        }
    }
}

#[test]
fn realtime_zero_alloc_and_chunked_vs_offline_parity_within_1e6() {
    let sr = 48_000.0;
    let config = AutoDuckingConfig {
        threshold_dbfs: -28.0,
        duck_depth_db: -15.0,
        lookahead_ms: 15.0,
        attack_ms: 10.0,
        hold_ms: 250.0,
        release_ms: 180.0,
        low_band_weight: 0.25,
        voice_band_weight: 1.0,
        high_band_weight: 0.35,
        bypass: false,
    };

    let len = 16_384;
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0xA070_D0CC));
    let music_l: Vec<f32> = (0..len)
        .map(|i| {
            let t = i as f64 / sr;
            (0.35 * (TAU * 90.0 * t).sin()
                + 0.35 * (TAU * 1100.0 * t).sin()
                + 0.2 * (TAU * 6500.0 * t).sin()) as f32
        })
        .collect();
    let music_r: Vec<f32> = (0..len)
        .map(|i| {
            let t = i as f64 / sr;
            (0.30 * (TAU * 110.0 * t).sin()
                + 0.35 * (TAU * 1400.0 * t).sin()
                + 0.15 * rng.next_f64_bipolar()) as f32
        })
        .collect();
    let voice: Vec<f32> = (0..len)
        .map(|i| {
            if (2000..6500).contains(&i) || (9000..13_000).contains(&i) {
                (0.4 * (TAU * 300.0 * i as f64 / sr).sin()) as f32
            } else {
                0.0
            }
        })
        .collect();

    let (off_l, off_r, off_telemetry) =
        SmartSidechainDucker::render_offline_stereo(sr, config, &music_l, &music_r, &voice)
            .expect("offline render");

    for block_size in [64_usize, 128, 256, 512] {
        let mut ducker = SmartSidechainDucker::new(sr, config).expect("ducker new");
        let mut rt_l = music_l.clone();
        let mut rt_r = music_r.clone();
        let mut last_telemetry = Default::default();

        assert_no_alloc(|| {
            ducker.set_config(config).expect("set_config rt");
            let mut offset = 0;
            while offset < len {
                let end = (offset + block_size).min(len);
                last_telemetry = ducker
                    .process_stereo_block(
                        &mut rt_l[offset..end],
                        &mut rt_r[offset..end],
                        &voice[offset..end],
                    )
                    .expect("rt block");
                offset = end;
            }
        });

        let mut max_err = 0.0_f64;
        for i in 0..len {
            max_err = max_err
                .max((f64::from(rt_l[i]) - f64::from(off_l[i])).abs())
                .max((f64::from(rt_r[i]) - f64::from(off_r[i])).abs());
        }
        assert!(
            max_err <= 1e-6,
            "block_size={block_size} parity error {max_err} exceeded 1e-6"
        );
        assert_eq!(last_telemetry.phase, off_telemetry.phase);
        assert!((last_telemetry.total_duck_db - off_telemetry.total_duck_db).abs() <= 1e-9);
    }
}

#[test]
fn handles_non_finite_inputs_bypass_and_validation_errors() {
    let sr = 48_000.0;
    let config = AutoDuckingConfig::default();
    let mut ducker = SmartSidechainDucker::new(sr, config).expect("valid");

    let mut music_l = vec![f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e-35_f32, 0.25];
    let mut music_r = vec![0.1, f32::NAN, -1e-36_f32, f32::INFINITY, -0.25];
    let voice = vec![f32::NAN, f32::INFINITY, 0.5, f32::NEG_INFINITY, 0.0];

    let telemetry = ducker
        .process_stereo_block(&mut music_l, &mut music_r, &voice)
        .expect("sanitize block");
    assert!(music_l.iter().all(|s| s.is_finite()));
    assert!(music_r.iter().all(|s| s.is_finite()));
    assert!(telemetry.total_duck_db.is_finite());
    assert!(telemetry.voice_band_duck_db.is_finite());
    assert!(telemetry.speech_activity.is_finite());

    let bypass_cfg = AutoDuckingConfig {
        lookahead_ms: 0.0,
        bypass: true,
        ..AutoDuckingConfig::default()
    };
    let tone = sine_wave(sr, 1000.0, 0.5, 512);
    let loud_voice = sine_wave(sr, 300.0, 0.8, 512);
    let (bypass_l, bypass_r, bypass_tel) =
        SmartSidechainDucker::render_offline_stereo(sr, bypass_cfg, &tone, &tone, &loud_voice)
            .expect("bypass");
    assert_eq!(bypass_l, tone);
    assert_eq!(bypass_r, tone);
    assert_eq!(bypass_tel.phase, DuckingPhase::Idle);
    assert_eq!(bypass_tel.total_duck_db, 0.0);

    assert!(matches!(
        SmartSidechainDucker::new(0.0, config),
        Err(AutoDuckingDspError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        SmartSidechainDucker::new(
            sr,
            AutoDuckingConfig {
                duck_depth_db: 6.0,
                ..config
            }
        ),
        Err(AutoDuckingDspError::InvalidParameterRange {
            param: "duck_depth_db",
            ..
        })
    ));
    assert!(matches!(
        ducker.process_stereo_block(&mut [0.0; 4], &mut [0.0; 3], &[0.0; 4]),
        Err(AutoDuckingDspError::BufferLengthMismatch { .. })
    ));
    assert!(matches!(
        detect_silence_candidates_offline(
            sr,
            &[0.0; 100],
            SilenceDetectorConfig {
                zcr_speech_min: 0.5,
                zcr_speech_max: 0.4,
                ..SilenceDetectorConfig::default()
            }
        ),
        Err(AutoDuckingDspError::InvalidParameterRelation { .. })
    ));
    assert!(matches!(
        detect_silence_candidates_offline(
            sr,
            &[0.0; 100],
            SilenceDetectorConfig {
                min_silence_ms: 200,
                keep_pause_ms: 300,
                ..SilenceDetectorConfig::default()
            }
        ),
        Err(AutoDuckingDspError::InvalidParameterRelation { .. })
    ));
}

#[test]
fn reset_empty_inputs_and_deterministic_repeatability() {
    let sr = 44_100.0;
    let config = AutoDuckingConfig {
        lookahead_ms: 0.0,
        ..AutoDuckingConfig::default()
    };
    let mut ducker = SmartSidechainDucker::new(sr, config).expect("valid");
    assert_eq!(ducker.latency_samples(), 0);
    assert_eq!(ducker.sample_rate_hz(), sr);
    assert_eq!(ducker.config(), config);

    let empty_tel = ducker
        .process_stereo_block(&mut [], &mut [], &[])
        .expect("empty block");
    assert_eq!(empty_tel.phase, DuckingPhase::Idle);
    assert_eq!(empty_tel.total_duck_db, 0.0);

    let empty_vad =
        detect_silence_candidates_offline(sr, &[], SilenceDetectorConfig::default()).expect("vad");
    assert!(empty_vad.is_empty());

    let music = sine_wave(sr, 1000.0, 0.5, 4096);
    let voice = sine_wave(sr, 300.0, 0.4, 4096);
    let mut run1_l = music.clone();
    let mut run1_r = music.clone();
    let tel1 = ducker
        .process_stereo_block(&mut run1_l, &mut run1_r, &voice)
        .expect("run1");

    ducker.reset();
    let mut run2_l = music.clone();
    let mut run2_r = music;
    let tel2 = ducker
        .process_stereo_block(&mut run2_l, &mut run2_r, &voice)
        .expect("run2");

    assert_eq!(run1_l, run2_l);
    assert_eq!(run1_r, run2_r);
    assert_eq!(tel1, tel2);
}
