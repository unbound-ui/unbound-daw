use std::collections::BTreeSet;
use std::f64::consts::TAU;

use super::yin_mpm::hz_to_midi_cents;
use super::{
    BlobSegmentConfig, HarmonyVoicePlanRule, MultitrackAlignRule, PitchAnalysisConfig,
    PlannedPitchBlob, PlannerError, ScalePlanConfig, VocalTrackAnalysis,
    extract_pitch_contour_yin_mpm, plan_multitrack_vocal_alignment, plan_scale_and_harmony,
    segment_pitch_blobs,
};

fn synth_sine(freq_hz: f64, sr: u32, duration_sec: f64, amp: f64) -> Vec<f32> {
    let n = (sr as f64 * duration_sec).round() as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / sr as f64;
        out.push((amp * (TAU * freq_hz * t).sin()) as f32);
    }
    out
}

fn synth_bandlimited_saw(freq_hz: f64, sr: u32, duration_sec: f64, amp: f64) -> Vec<f32> {
    let n = (sr as f64 * duration_sec).round() as usize;
    let max_h = ((sr as f64 * 0.42) / freq_hz).floor().clamp(1.0, 8.0) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / sr as f64;
        let mut s = 0.0_f64;
        for h in 1..=max_h {
            s += (TAU * freq_hz * h as f64 * t).sin() / (h as f64);
        }
        out.push((amp * 0.6 * s) as f32);
    }
    out
}

fn synth_vibrato_tone(
    base_hz: f64,
    depth_cents: f64,
    rate_hz: f64,
    sr: u32,
    duration_sec: f64,
    amp: f64,
) -> Vec<f32> {
    let n = (sr as f64 * duration_sec).round() as usize;
    let mut out = Vec::with_capacity(n);
    let mut phase = 0.0_f64;
    for i in 0..n {
        let t = i as f64 / sr as f64;
        let cents_mod = depth_cents * (TAU * rate_hz * t).sin();
        let inst_hz = base_hz * 2.0_f64.powf(cents_mod / 1200.0);
        phase += TAU * inst_hz / sr as f64;
        let sample = 0.7 * phase.sin() + 0.25 * (2.0 * phase).sin() + 0.1 * (3.0 * phase).sin();
        out.push((amp * sample) as f32);
    }
    out
}

fn synth_deterministic_noise(len: usize, seed: u64, amp: f32) -> Vec<f32> {
    let mut state = seed;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let u = ((state >> 33) as f32) / ((1u64 << 31) as f32) - 1.0;
        out.push(u * amp);
    }
    out
}

#[test]
fn yin_mpm_accuracy_across_vocal_range() {
    let sr = 44_100u32;
    let cfg = PitchAnalysisConfig::default();
    let freqs = [80.0_f64, 220.0, 440.0, 880.0, 1000.0];

    for &f0 in &freqs {
        let expected_cents = hz_to_midi_cents(f0);

        let sine = synth_sine(f0, sr, 0.35, 0.6);
        let contour_sine = extract_pitch_contour_yin_mpm(&sine, sr, &cfg);
        assert!(contour_sine.is_ok());
        let Ok(contour_sine) = contour_sine else {
            return;
        };
        let voiced_sine: Vec<i32> = contour_sine
            .frames
            .iter()
            .filter(|f| f.is_voiced)
            .map(|f| f.midi_cents)
            .collect();
        assert!(
            voiced_sine.len() >= 10,
            "expected voiced frames for sine {f0} Hz, got {}",
            voiced_sine.len()
        );
        let mid_sine = &voiced_sine[2..voiced_sine.len() - 2];
        for &c in mid_sine {
            let err = (c - expected_cents).abs();
            assert!(
                err <= 3,
                "sine {f0} Hz error {err} cents exceeded 3 cents (got {c}, expected {expected_cents})"
            );
        }

        let saw = synth_bandlimited_saw(f0, sr, 0.35, 0.6);
        let contour_saw = extract_pitch_contour_yin_mpm(&saw, sr, &cfg);
        assert!(contour_saw.is_ok());
        let Ok(contour_saw) = contour_saw else {
            return;
        };
        let voiced_saw: Vec<i32> = contour_saw
            .frames
            .iter()
            .filter(|f| f.is_voiced)
            .map(|f| f.midi_cents)
            .collect();
        assert!(
            voiced_saw.len() >= 10,
            "expected voiced frames for saw {f0} Hz, got {}",
            voiced_saw.len()
        );
        let mid_saw = &voiced_saw[2..voiced_saw.len() - 2];
        for &c in mid_saw {
            let err = (c - expected_cents).abs();
            assert!(
                err <= 3,
                "saw {f0} Hz error {err} cents exceeded 3 cents (got {c}, expected {expected_cents})"
            );
        }
    }

    let vib = synth_vibrato_tone(220.0, 40.0, 5.5, sr, 0.8, 0.6);
    let contour_vib = extract_pitch_contour_yin_mpm(&vib, sr, &cfg);
    assert!(contour_vib.is_ok());
    let Ok(contour_vib) = contour_vib else {
        return;
    };
    let voiced_vib: Vec<i32> = contour_vib
        .frames
        .iter()
        .filter(|f| f.is_voiced)
        .map(|f| f.midi_cents)
        .collect();
    assert!(voiced_vib.len() >= 30);
    let mean_cents = voiced_vib.iter().map(|&c| c as f64).sum::<f64>() / voiced_vib.len() as f64;
    let expected_220 = hz_to_midi_cents(220.0) as f64;
    assert!(
        (mean_cents - expected_220).abs() <= 3.0,
        "vibrato mean pitch error too large: got {mean_cents}, expected {expected_220}"
    );
}

#[test]
fn silence_and_unvoiced_noise_rejection() {
    let sr = 44_100u32;
    let cfg = PitchAnalysisConfig::default();
    let seg_cfg = BlobSegmentConfig::default();

    let silence = vec![0.0_f32; sr as usize];
    let low_floor = synth_deterministic_noise(sr as usize, 101, 1e-4);
    let white_noise = synth_deterministic_noise(sr as usize, 202, 0.25);

    for (label, signal) in [
        ("silence", silence),
        ("low_floor", low_floor),
        ("white_noise", white_noise),
    ] {
        let contour = extract_pitch_contour_yin_mpm(&signal, sr, &cfg);
        assert!(contour.is_ok(), "{label} analysis failed");
        let Ok(contour) = contour else {
            return;
        };
        assert!(!contour.frames.is_empty());
        let unvoiced = contour.frames.iter().filter(|f| !f.is_voiced).count();
        let ratio = unvoiced as f64 / contour.frames.len() as f64;
        assert!(
            ratio >= 0.98,
            "{label} unvoiced ratio {ratio:.4} below 0.98"
        );
        let blobs = segment_pitch_blobs(&contour, &seg_cfg);
        assert!(
            blobs.is_empty(),
            "{label} produced unexpected voiced blobs: {}",
            blobs.len()
        );
    }
}

#[test]
fn blob_segmentation_step_notes_and_sibilance() {
    let sr = 44_100u32;
    let cfg = PitchAnalysisConfig::default();
    let seg_cfg = BlobSegmentConfig::default();

    let mut pcm = Vec::new();
    pcm.extend(synth_deterministic_noise(
        (sr as f64 * 0.12) as usize,
        777,
        0.18,
    ));
    let note_freqs = [261.625565_f64, 329.627557, 391.995436];
    for &f in &note_freqs {
        pcm.extend(synth_bandlimited_saw(f, sr, 0.28, 0.6));
    }
    pcm.extend(synth_deterministic_noise(
        (sr as f64 * 0.15) as usize,
        888,
        0.08,
    ));

    let contour = extract_pitch_contour_yin_mpm(&pcm, sr, &cfg);
    assert!(contour.is_ok());
    let Ok(contour) = contour else {
        return;
    };

    let blobs = segment_pitch_blobs(&contour, &seg_cfg);
    assert_eq!(
        blobs.len(),
        3,
        "expected exactly 3 blobs, got {}: {:?}",
        blobs.len(),
        blobs
    );

    let expected_cents = [
        hz_to_midi_cents(note_freqs[0]),
        hz_to_midi_cents(note_freqs[1]),
        hz_to_midi_cents(note_freqs[2]),
    ];
    for (i, blob) in blobs.iter().enumerate() {
        let err = (blob.center_midi_cents - expected_cents[i]).abs();
        assert!(
            err <= 5,
            "blob {i} center pitch error {err} > 5 cents (got {}, expected {})",
            blob.center_midi_cents,
            expected_cents[i]
        );
        assert!(blob.end_frame > blob.start_frame);
        assert!(blob.mean_confidence >= cfg.voiced_confidence_min);
    }

    assert!(
        blobs[0].leading_unvoiced_frames > 0,
        "expected leading sibilance/unvoiced frames on first blob"
    );
    assert!(
        blobs[2].trailing_breath_frames > 0,
        "expected trailing breath frames on last blob"
    );
}

#[test]
fn four_voice_harmony_in_scale_and_no_voice_crossing() {
    let scales = [
        (
            0u8,
            0x0AB5u16,
            [6000, 6200, 6400, 6500, 6700, 6900, 7100, 7200],
        ),
        (
            9u8,
            0x05ADu16,
            [5700, 5900, 6000, 6200, 6400, 6500, 6700, 6900],
        ),
    ];

    let voices = [
        HarmonyVoicePlanRule {
            enabled: true,
            scale_degree_offset: -4,
            fallback_semitones: -7,
            min_midi_note: 40,
            max_midi_note: 72,
        },
        HarmonyVoicePlanRule {
            enabled: true,
            scale_degree_offset: -2,
            fallback_semitones: -3,
            min_midi_note: 45,
            max_midi_note: 79,
        },
        HarmonyVoicePlanRule {
            enabled: true,
            scale_degree_offset: 2,
            fallback_semitones: 4,
            min_midi_note: 52,
            max_midi_note: 88,
        },
        HarmonyVoicePlanRule {
            enabled: true,
            scale_degree_offset: 4,
            fallback_semitones: 7,
            min_midi_note: 55,
            max_midi_note: 96,
        },
    ];

    for (root_pc, mask, melody) in scales {
        let blobs: Vec<PlannedPitchBlob> = melody
            .iter()
            .enumerate()
            .map(|(i, &c)| PlannedPitchBlob {
                blob_index: i as u32,
                start_frame: (i as u64) * 10_000,
                end_frame: ((i + 1) as u64) * 10_000,
                center_midi_cents: c + 17,
                drift_slope_cents: 0,
                vibrato_depth_cents: 10,
                vibrato_rate_mhz: 5500,
                leading_unvoiced_frames: 0,
                trailing_breath_frames: 0,
                mean_confidence: 0.95,
            })
            .collect();

        let scale_cfg = ScalePlanConfig {
            root_pc,
            scale_mask_12: mask,
            correction_strength: 1.0,
            retune_speed_ms: 15.0,
            vibrato_preserve: 0.5,
        };

        let plan = plan_scale_and_harmony(&blobs, &scale_cfg, &voices);
        assert_eq!(plan.lead_corrected_cents.len(), blobs.len());
        for track in &plan.voice_tracks {
            assert_eq!(track.len(), blobs.len());
        }

        for b_idx in 0..blobs.len() {
            let mut prev_cents = i32::MIN;
            for (v_idx, track) in plan.voice_tracks.iter().enumerate() {
                let hb = track[b_idx];
                assert_eq!(hb.source_blob_index, b_idx as u32);
                assert_eq!(hb.voice_index, v_idx as u8);
                assert_eq!(hb.target_midi_cents % 100, 0);
                let midi_note = hb.target_midi_cents / 100;
                let rel = (midi_note - root_pc as i32).rem_euclid(12) as u16;
                assert!(
                    (mask & (1u16 << rel)) != 0,
                    "voice {v_idx} blob {b_idx} note {midi_note} not in scale mask {mask:#06x}"
                );
                assert!(
                    hb.target_midi_cents >= prev_cents,
                    "voice crossing between voice {} ({}) and voice {} ({})",
                    v_idx.saturating_sub(1),
                    prev_cents,
                    v_idx,
                    hb.target_midi_cents
                );
                prev_cents = hb.target_midi_cents;
            }
        }
    }
}

#[test]
fn multitrack_dtw_alignment_error_under_15ms() {
    let sr = 44_100u32;
    let hop = 441usize;
    let total_frames = 220usize;

    let mut guide_energy = vec![0.02_f32; total_frames];
    let mut guide_cents = vec![0_i32; total_frames];
    let mut guide_voiced = vec![false; total_frames];

    let syllables = [
        (20usize, 55usize, 6000_i32),
        (70usize, 110usize, 6400_i32),
        (125usize, 165usize, 6700_i32),
        (175usize, 200usize, 6200_i32),
    ];
    for &(s, e, pitch) in &syllables {
        let len = (e - s) as f64;
        for t in s..e {
            let phase = (t - s) as f64 / len;
            let env = (std::f64::consts::PI * phase).sin().powf(0.6) as f32;
            guide_energy[t] = 0.05 + 0.9 * env;
            guide_cents[t] = pitch;
            guide_voiced[t] = true;
        }
    }

    let offset_frames_fn = |g_t: f64| -> f64 {
        let norm = g_t / (total_frames - 1) as f64;
        12.0 * (TAU * norm).sin()
    };

    let mut dub_energy = vec![0.02_f32; total_frames];
    let mut dub_cents = vec![0_i32; total_frames];
    let mut dub_voiced = vec![false; total_frames];

    for d_t in 0..total_frames {
        let mut g_est = d_t as f64;
        for _ in 0..8 {
            g_est = (d_t as f64 - offset_frames_fn(g_est)).clamp(0.0, (total_frames - 1) as f64);
        }
        let lo = g_est.floor() as usize;
        let hi = (lo + 1).min(total_frames - 1);
        let frac = g_est - lo as f64;
        dub_energy[d_t] =
            (guide_energy[lo] as f64 * (1.0 - frac) + guide_energy[hi] as f64 * frac) as f32;
        let nearest = g_est.round() as usize;
        dub_voiced[d_t] = guide_voiced[nearest];
        dub_cents[d_t] = if guide_voiced[nearest] {
            guide_cents[nearest] - 25
        } else {
            0
        };
    }

    let guide = VocalTrackAnalysis {
        sample_rate: sr,
        hop_frames: hop,
        energy_env: guide_energy,
        midi_cents: guide_cents,
        is_voiced: guide_voiced,
    };
    let dub = VocalTrackAnalysis {
        sample_rate: sr,
        hop_frames: hop,
        energy_env: dub_energy,
        midi_cents: dub_cents,
        is_voiced: dub_voiced,
    };

    let rule = MultitrackAlignRule {
        max_warp_ms: 250,
        time_tightness: 1.0,
        pitch_tightness: 1.0,
        anchor_step_ms: 10,
    };

    let plan = plan_multitrack_vocal_alignment(&guide, &dub, &rule);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };

    assert!(plan.anchors.len() >= 20);
    for w in plan.anchors.windows(2) {
        assert!(
            w[1].guide_frame > w[0].guide_frame,
            "guide_frame not strictly monotonic"
        );
        assert!(
            w[1].dub_frame > w[0].dub_frame,
            "dub_frame not strictly monotonic"
        );
    }

    let mut active_err_sum = 0.0_f64;
    let mut active_cnt = 0usize;
    for anchor in &plan.anchors {
        let g_idx = (anchor.guide_frame / hop as u64) as usize;
        if g_idx < guide.is_voiced.len() && guide.is_voiced[g_idx] {
            let expected_dub_frames = g_idx as f64 + offset_frames_fn(g_idx as f64);
            let actual_dub_frames = anchor.dub_frame as f64 / hop as f64;
            let err_ms = (actual_dub_frames - expected_dub_frames).abs() * 10.0;
            active_err_sum += err_ms;
            active_cnt += 1;
        }
    }
    assert!(active_cnt > 10);
    let mean_true_err_ms = active_err_sum / active_cnt as f64;
    assert!(
        mean_true_err_ms <= 15.0,
        "mean ground-truth alignment error {mean_true_err_ms:.2} ms exceeded 15 ms"
    );
    assert!(
        plan.mean_abs_time_error_ms <= 15.0,
        "reported mean_abs_time_error_ms {:.2} exceeded 15 ms",
        plan.mean_abs_time_error_ms
    );
}

#[test]
fn bit_exact_determinism_100_runs_and_error_guards() {
    let sr = 44_100u32;
    let cfg = PitchAnalysisConfig::default();
    let seg_cfg = BlobSegmentConfig::default();
    let scale_cfg = ScalePlanConfig::default();
    let voices = [
        HarmonyVoicePlanRule {
            enabled: true,
            scale_degree_offset: -2,
            fallback_semitones: -3,
            min_midi_note: 45,
            max_midi_note: 84,
        },
        HarmonyVoicePlanRule {
            enabled: true,
            scale_degree_offset: 2,
            fallback_semitones: 4,
            min_midi_note: 48,
            max_midi_note: 88,
        },
        HarmonyVoicePlanRule::default(),
        HarmonyVoicePlanRule::default(),
    ];

    assert_eq!(
        extract_pitch_contour_yin_mpm(&[0.1, 0.2], 0, &cfg),
        Err(PlannerError::InvalidSampleRate(0))
    );
    assert_eq!(
        extract_pitch_contour_yin_mpm(&[], sr, &cfg),
        Err(PlannerError::EmptyInput)
    );
    assert_eq!(
        extract_pitch_contour_yin_mpm(&[0.0, f32::NAN, 0.1], sr, &cfg),
        Err(PlannerError::NonFiniteInput { index: 1 })
    );
    assert_eq!(
        extract_pitch_contour_yin_mpm(&[0.0, f32::INFINITY, 0.1], sr, &cfg),
        Err(PlannerError::NonFiniteInput { index: 1 })
    );
    assert_eq!(
        extract_pitch_contour_yin_mpm(&[f32::NEG_INFINITY, 0.1], sr, &cfg),
        Err(PlannerError::NonFiniteInput { index: 0 })
    );

    let empty_track = VocalTrackAnalysis {
        sample_rate: sr,
        hop_frames: 256,
        energy_env: Vec::new(),
        midi_cents: Vec::new(),
        is_voiced: Vec::new(),
    };
    assert_eq!(
        plan_multitrack_vocal_alignment(
            &empty_track,
            &empty_track,
            &MultitrackAlignRule::default()
        ),
        Err(PlannerError::EmptyInput)
    );

    let nan_track = VocalTrackAnalysis {
        sample_rate: sr,
        hop_frames: 256,
        energy_env: vec![0.1, f32::NAN],
        midi_cents: vec![6000, 6000],
        is_voiced: vec![true, true],
    };
    assert_eq!(
        plan_multitrack_vocal_alignment(&nan_track, &nan_track, &MultitrackAlignRule::default()),
        Err(PlannerError::NonFiniteInput { index: 1 })
    );

    let signal = synth_vibrato_tone(330.0, 25.0, 5.0, sr, 0.25, 0.5);
    let baseline_contour = extract_pitch_contour_yin_mpm(&signal, sr, &cfg);
    assert!(baseline_contour.is_ok());
    let Ok(baseline_contour) = baseline_contour else {
        return;
    };
    let baseline_blobs = segment_pitch_blobs(&baseline_contour, &seg_cfg);
    let baseline_harmony = plan_scale_and_harmony(&baseline_blobs, &scale_cfg, &voices);
    let baseline_bytes =
        serde_json::to_vec(&(&baseline_contour, &baseline_blobs, &baseline_harmony));
    assert!(baseline_bytes.is_ok());
    let Ok(baseline_bytes) = baseline_bytes else {
        return;
    };

    for run in 0..100 {
        let c = extract_pitch_contour_yin_mpm(&signal, sr, &cfg);
        assert!(c.is_ok());
        let Ok(c) = c else {
            return;
        };
        let b = segment_pitch_blobs(&c, &seg_cfg);
        let h = plan_scale_and_harmony(&b, &scale_cfg, &voices);
        let bytes = serde_json::to_vec(&(&c, &b, &h));
        assert!(bytes.is_ok());
        let Ok(bytes) = bytes else {
            return;
        };
        assert_eq!(
            bytes, baseline_bytes,
            "non-deterministic output on run {run}"
        );
    }
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("vocal_harmony_align_planner");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else {
        return;
    };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        checked.insert(name.to_owned());
        let is_tests = name == "tests.rs";
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }

    for expected in [
        "mod.rs",
        "error.rs",
        "yin_mpm.rs",
        "blob_segmenter.rs",
        "scale_harmony.rs",
        "multitrack_align.rs",
        "tests.rs",
    ] {
        assert!(
            checked.contains(expected),
            "missing expected module file: {expected}"
        );
    }
}
