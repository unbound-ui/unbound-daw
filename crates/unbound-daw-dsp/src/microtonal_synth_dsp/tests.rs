use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;

use super::{
    AdaptiveJustConfig, AdaptiveJustMode, AuditionTimbre, MAX_MICROTONAL_VOICES,
    MicrotonalAuditionSynth, pair_beat_freq_hz, render_offline_reference, standard_12tet_table_hz,
};

fn find_voice_telemetry(
    synth: &MicrotonalAuditionSynth,
    midi_key: u8,
) -> Option<super::VoicePullTelemetry> {
    let snap = synth.telemetry();
    snap.voices
        .iter()
        .copied()
        .find(|v| v.active && v.midi_key == midi_key)
}

#[test]
fn rt_hot_paths_zero_allocations_under_assert_no_alloc() {
    let mut synth = MicrotonalAuditionSynth::new(48_000.0);
    let table_440 = standard_12tet_table_hz(440.0);
    let table_432 = standard_12tet_table_hz(432.0);
    let cfg_classic = AdaptiveJustConfig {
        mode: AdaptiveJustMode::ClassicTriads,
        depth: 1.0,
        smooth_ms: 20.0,
        anchor_root_hz_drift_limit_cents: 15.0,
    };
    let cfg_seven = AdaptiveJustConfig {
        mode: AdaptiveJustMode::SevenLimitNatural,
        depth: 0.85,
        smooth_ms: 30.0,
        anchor_root_hz_drift_limit_cents: 12.0,
    };
    let mut left = [0.0_f32; BLOCK_FRAMES];
    let mut right = [0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        synth.set_tuning_table_hz(&table_440);
        synth.set_timbre(AuditionTimbre::HarmonicOrgan);
        synth.set_master_gain(0.6);
        synth.set_adaptive_config(cfg_classic);
        synth.note_on(60, 0.9);
        synth.note_on(64, 0.85);
        synth.note_on(67, 0.8);

        for block_idx in 0..256usize {
            if block_idx == 64 {
                synth.set_adaptive_config(cfg_seven);
                synth.note_on(70, 0.75);
            } else if block_idx == 128 {
                synth.set_tuning_table_hz(&table_432);
                synth.note_off(70);
            } else if block_idx == 192 {
                synth.note_off(60);
                synth.note_off(64);
                synth.note_off(67);
            }
            synth.process_block(&mut left, &mut right);
            let _snap = synth.telemetry();
        }
    });
}

#[test]
fn hermode_classic_triads_c_major_pulls_third_and_fifth_and_eliminates_beating() {
    let table = standard_12tet_table_hz(440.0);
    let baseline_beat_c_e = pair_beat_freq_hz(table[60], table[64]);
    assert!(
        baseline_beat_c_e > 9.5 && baseline_beat_c_e < 11.2,
        "expected ~10.38 Hz baseline beat, got {baseline_beat_c_e}"
    );

    let mut synth = MicrotonalAuditionSynth::new(48_000.0);
    synth.set_tuning_table_hz(&table);
    synth.set_timbre(AuditionTimbre::PureSine);
    synth.set_adaptive_config(AdaptiveJustConfig {
        mode: AdaptiveJustMode::ClassicTriads,
        depth: 1.0,
        smooth_ms: 15.0,
        anchor_root_hz_drift_limit_cents: 20.0,
    });

    synth.note_on(60, 0.8);
    synth.note_on(64, 0.8);
    synth.note_on(67, 0.8);

    let mut left = [0.0_f32; BLOCK_FRAMES];
    let mut right = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..160 {
        synth.process_block(&mut left, &mut right);
    }

    let c4 = find_voice_telemetry(&synth, 60);
    let e4 = find_voice_telemetry(&synth, 64);
    let g4 = find_voice_telemetry(&synth, 67);
    assert!(c4.is_some() && e4.is_some() && g4.is_some());

    if let (Some(c4), Some(e4), Some(g4)) = (c4, e4, g4) {
        assert!(
            c4.adaptive_offset_cents.abs() <= 0.05,
            "C4 offset {}",
            c4.adaptive_offset_cents
        );
        assert!(
            (e4.adaptive_offset_cents - (-13.686_f32)).abs() <= 0.05,
            "E4 offset {}",
            e4.adaptive_offset_cents
        );
        assert!(
            (g4.adaptive_offset_cents - 1.955_f32).abs() <= 0.05,
            "G4 offset {}",
            g4.adaptive_offset_cents
        );

        let pulled_beat_c_e = pair_beat_freq_hz(c4.pulled_freq_hz, e4.pulled_freq_hz);
        assert!(
            pulled_beat_c_e <= 0.1,
            "pulled C4-E4 beat {pulled_beat_c_e} Hz exceeds 0.1 Hz"
        );
    }

    let snap = synth.telemetry();
    assert_eq!(snap.active_voice_count, 3);
    assert!(
        snap.max_beat_freq_hz <= 0.1,
        "max beat {} Hz exceeds 0.1 Hz",
        snap.max_beat_freq_hz
    );
    assert!(
        snap.mean_purity_score >= 0.97,
        "mean purity {} below 0.97",
        snap.mean_purity_score
    );
}

#[test]
fn hermode_full_five_limit_and_seven_limit_modes_match_exact_ratios() {
    let table = standard_12tet_table_hz(440.0);
    let mut synth = MicrotonalAuditionSynth::new(48_000.0);
    synth.set_tuning_table_hz(&table);
    synth.set_adaptive_config(AdaptiveJustConfig {
        mode: AdaptiveJustMode::SevenLimitNatural,
        depth: 1.0,
        smooth_ms: 12.0,
        anchor_root_hz_drift_limit_cents: 20.0,
    });

    synth.note_on(60, 0.8);
    synth.note_on(64, 0.8);
    synth.note_on(67, 0.8);
    synth.note_on(70, 0.8);

    let mut left = [0.0_f32; BLOCK_FRAMES];
    let mut right = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..160 {
        synth.process_block(&mut left, &mut right);
    }

    let bb4 = find_voice_telemetry(&synth, 70);
    assert!(bb4.is_some());
    if let Some(bb4) = bb4 {
        assert!(
            (bb4.adaptive_offset_cents - (-31.174_f32)).abs() <= 0.05,
            "Bb4 natural seventh offset {}",
            bb4.adaptive_offset_cents
        );
    }

    synth.set_adaptive_config(AdaptiveJustConfig {
        mode: AdaptiveJustMode::ClassicTriads,
        depth: 0.5,
        smooth_ms: 12.0,
        anchor_root_hz_drift_limit_cents: 20.0,
    });
    for _ in 0..160 {
        synth.process_block(&mut left, &mut right);
    }
    if let Some(e4) = find_voice_telemetry(&synth, 64) {
        assert!(
            (e4.adaptive_offset_cents - (-6.843_f32)).abs() <= 0.08,
            "half-depth E4 offset {}",
            e4.adaptive_offset_cents
        );
    }
}

#[test]
fn hermode_anti_drift_anchor_limits_root_pitch_drift_across_progressions() {
    let table = standard_12tet_table_hz(440.0);
    let drift_limit = 6.0_f32;
    let mut synth = MicrotonalAuditionSynth::new(48_000.0);
    synth.set_tuning_table_hz(&table);
    synth.set_adaptive_config(AdaptiveJustConfig {
        mode: AdaptiveJustMode::FullFiveLimit,
        depth: 1.0,
        smooth_ms: 10.0,
        anchor_root_hz_drift_limit_cents: drift_limit,
    });

    let mut left = [0.0_f32; BLOCK_FRAMES];
    let mut right = [0.0_f32; BLOCK_FRAMES];

    synth.note_on(60, 0.8);
    synth.note_on(64, 0.8);
    synth.note_on(67, 0.8);
    for _ in 0..120 {
        synth.process_block(&mut left, &mut right);
    }

    synth.note_off(60);
    synth.note_on(71, 0.8);
    for _ in 0..160 {
        synth.process_block(&mut left, &mut right);
    }

    if let Some(e4) = find_voice_telemetry(&synth, 64) {
        assert!(
            e4.adaptive_offset_cents.abs() <= drift_limit + 0.1,
            "root E4 drifted to {} beyond limit {}",
            e4.adaptive_offset_cents,
            drift_limit
        );
    }
}

#[test]
fn rt_chunked_processing_matches_offline_reference_within_1e6_without_denormals() {
    let sample_rate = 48_000.0;
    let table = standard_12tet_table_hz(440.0);
    let adaptive_cfg = AdaptiveJustConfig {
        mode: AdaptiveJustMode::ClassicTriads,
        depth: 1.0,
        smooth_ms: 20.0,
        anchor_root_hz_drift_limit_cents: 20.0,
    };
    let events: [(usize, bool, u8, f32); 7] = [
        (0, true, 60, 0.9),
        (128, true, 64, 0.85),
        (256, true, 67, 0.8),
        (1024, true, 72, 0.7),
        (2048, false, 64, 0.0),
        (2560, true, 63, 0.85),
        (3584, false, 60, 0.0),
    ];
    let total_frames = BLOCK_FRAMES * 40;

    let (off_l, off_r) = render_offline_reference(
        sample_rate,
        &table,
        AuditionTimbre::WarmEpiano,
        adaptive_cfg,
        &events,
        total_frames,
    );

    let mut rt_synth = MicrotonalAuditionSynth::new(sample_rate);
    rt_synth.set_tuning_table_hz(&table);
    rt_synth.set_timbre(AuditionTimbre::WarmEpiano);
    rt_synth.set_adaptive_config(adaptive_cfg);

    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];

    let mut offset = 0usize;
    while offset < total_frames {
        for &(ev_frame, is_on, key, vel) in &events {
            if ev_frame == offset {
                if is_on {
                    rt_synth.note_on(key, vel);
                } else {
                    rt_synth.note_off(key);
                }
            }
        }
        let end = (offset + BLOCK_FRAMES).min(total_frames);
        rt_synth.process_block(&mut rt_l[offset..end], &mut rt_r[offset..end]);
        offset = end;
    }

    let mut max_abs_err = 0.0_f32;
    let mut i = 0usize;
    while i < total_frames {
        assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
        assert!(off_l[i].is_finite() && off_r[i].is_finite());
        assert!(!rt_l[i].is_subnormal() && !rt_r[i].is_subnormal());
        assert!(!off_l[i].is_subnormal() && !off_r[i].is_subnormal());

        let err_l = (rt_l[i] - off_l[i]).abs();
        let err_r = (rt_r[i] - off_r[i]).abs();
        if err_l > max_abs_err {
            max_abs_err = err_l;
        }
        if err_r > max_abs_err {
            max_abs_err = err_r;
        }
        i += 1;
    }

    assert!(
        max_abs_err <= 1e-6,
        "max RT vs offline error {max_abs_err} exceeded 1e-6"
    );
}

#[test]
fn all_four_timbres_render_distinct_finite_audio() {
    let table = standard_12tet_table_hz(440.0);
    let timbres = [
        AuditionTimbre::PureSine,
        AuditionTimbre::HarmonicOrgan,
        AuditionTimbre::PluckedHarp,
        AuditionTimbre::WarmEpiano,
    ];
    let events = [(0usize, true, 60u8, 0.85_f32), (0, true, 67, 0.8)];
    let mut renders: Vec<Vec<f32>> = Vec::new();

    for timbre in timbres {
        let (left, right) = render_offline_reference(
            48_000.0,
            &table,
            timbre,
            AdaptiveJustConfig::default(),
            &events,
            2048,
        );
        let energy: f32 = left.iter().chain(right.iter()).map(|s| s * s).sum();
        assert!(energy > 1.0, "timbre {timbre:?} produced silent output");
        for &s in left.iter().chain(right.iter()) {
            assert!(s.is_finite() && !s.is_subnormal());
        }
        renders.push(left);
    }

    for i in 0..renders.len() {
        for j in (i + 1)..renders.len() {
            let diff: f32 = renders[i]
                .iter()
                .zip(renders[j].iter())
                .map(|(a, b)| (a - b).abs())
                .sum();
            assert!(diff > 1.0, "timbres {i} and {j} were not distinct");
        }
    }
}

#[test]
fn polyphony_caps_at_16_voices_and_all_notes_off_decays_cleanly() {
    let mut synth = MicrotonalAuditionSynth::new(48_000.0);
    for k in 48u8..68u8 {
        synth.note_on(k, 0.7);
    }
    assert_eq!(
        usize::from(synth.telemetry().active_voice_count),
        MAX_MICROTONAL_VOICES
    );

    synth.all_notes_off();
    let mut left = [0.0_f32; BLOCK_FRAMES];
    let mut right = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..256 {
        synth.process_block(&mut left, &mut right);
    }

    assert_eq!(synth.telemetry().active_voice_count, 0);
    for &s in left.iter().chain(right.iter()) {
        assert_eq!(s, 0.0);
    }
}

#[test]
fn invalid_inputs_and_edge_slices_never_produce_nan_or_panic() {
    let mut synth = MicrotonalAuditionSynth::new(f64::NAN);
    let mut bad_table = [f64::NAN; 128];
    bad_table[60] = -100.0;
    bad_table[64] = f64::INFINITY;
    synth.set_tuning_table_hz(&bad_table);
    synth.set_master_gain(f32::NAN);
    synth.set_adaptive_config(AdaptiveJustConfig {
        mode: AdaptiveJustMode::FullFiveLimit,
        depth: f32::INFINITY,
        smooth_ms: f32::NAN,
        anchor_root_hz_drift_limit_cents: -5.0,
    });
    synth.note_on(255, f32::NAN);
    synth.note_on(60, 1.5);
    synth.note_on(64, 0.8);

    let mut left = [0.0_f32; 64];
    let mut right = [0.0_f32; 32];
    synth.process_block(&mut left, &mut right);
    for &s in left.iter().chain(right.iter()) {
        assert!(s.is_finite() && !s.is_subnormal());
    }
}
