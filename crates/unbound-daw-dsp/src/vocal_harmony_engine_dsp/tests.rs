use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::fs;
use std::path::Path;
use std::time::Instant;

use assert_no_alloc::assert_no_alloc;

use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

use super::{
    BreathProtectionConfig, DepthHighShelf, FractionalDelayLine, HumanizeConfig,
    MAX_HARMONY_VOICES, SILENCE_FLOOR_DB, TELEMETRY_ENV_BINS, VocalHarmonyConfig,
    VocalHarmonyEngine, VocalHarmonyError, VoiceParams, equal_power_pan,
};

fn build_all_8_voices_config(sample_rate_hz: f64, seed: u64) -> VocalHarmonyConfig {
    let intervals = [-1200.0, -500.0, -300.0, 300.0, 400.0, 700.0, 1200.0, 1600.0];
    let formants = [-350.0, -200.0, -100.0, 0.0, 120.0, 240.0, 360.0, -150.0];
    let throats = [0.75, 0.85, 0.92, 1.0, 1.08, 1.18, 1.35, 0.90];
    let pans = [-0.9, -0.65, -0.4, -0.15, 0.15, 0.4, 0.65, 0.9];
    let depths = [0.15, 0.25, 0.35, 0.2, 0.3, 0.45, 0.6, 0.75];
    let delays = [2.5, 6.0, 11.5, 16.0, 21.5, 27.0, 33.5, 39.0];
    let midi_notes = [48, 55, 57, 63, 64, 67, 72, 76];

    let mut voices = [VoiceParams::default(); MAX_HARMONY_VOICES];
    for i in 0..MAX_HARMONY_VOICES {
        voices[i] = VoiceParams {
            enabled: true,
            mute: false,
            solo: false,
            pitch_shift_cents: intervals[i],
            formant_shift_cents: formants[i],
            throat_length_ratio: throats[i],
            pan: pans[i],
            depth: depths[i],
            gain_db: -6.0,
            micro_delay_ms: delays[i],
            target_midi_note: midi_notes[i],
        };
    }

    VocalHarmonyConfig {
        sample_rate_hz,
        max_block_frames: BLOCK_FRAMES,
        dry_mix: 0.75,
        wet_mix: 0.65,
        lead_dry_protect: true,
        lpc_order: 20,
        breath_protection: BreathProtectionConfig::default(),
        humanize: HumanizeConfig {
            pitch_cents_spread: 7.0,
            timing_ms_spread: 4.0,
            formant_drift_cents: 20.0,
            mod_rate_hz: 0.9,
            seed: RenderSeed::new(seed),
        },
        voices,
    }
}

fn generate_vocal_vowel_signal(sample_rate_hz: f64, frames: usize, f0_hz: f64) -> Vec<f64> {
    let mut out = vec![0.0_f64; frames];
    let formants = [(700.0_f64, 1.0_f64), (1220.0, 0.72), (2600.0, 0.35)];
    for (n, slot) in out.iter_mut().enumerate() {
        let t = (n as f64) / sample_rate_hz;
        let mut s = 0.0_f64;
        for h in 1..=14 {
            let freq = f0_hz * (h as f64);
            if freq >= sample_rate_hz * 0.45 {
                break;
            }
            let mut env = 0.08_f64;
            for &(fc, amp) in &formants {
                let bw = fc * 0.18;
                let d = (freq - fc) / bw;
                env += amp / (1.0 + d * d);
            }
            s += (env / (h as f64).powf(0.45)) * (2.0 * PI * freq * t).sin();
        }
        *slot = (s * 0.18).clamp(-0.9, 0.9);
    }
    out
}

fn generate_sibilance_signal(sample_rate_hz: f64, frames: usize, seed: u64) -> Vec<f64> {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut out = vec![0.0_f64; frames];
    let mut prev1 = 0.0_f64;
    let mut prev2 = 0.0_f64;
    for (n, slot) in out.iter_mut().enumerate() {
        let t = (n as f64) / sample_rate_hz;
        let white = rng.next_f64_bipolar();
        let hp = white - 1.4 * prev1 + 0.5 * prev2;
        prev2 = prev1;
        prev1 = white;
        let carrier = (2.0 * PI * 6_800.0 * t).sin() * 0.35;
        *slot = ((hp * 0.32 + carrier) * 0.55).clamp(-0.85, 0.85);
    }
    out
}

fn envelope_spectral_centroid(env: &[f32; TELEMETRY_ENV_BINS]) -> f64 {
    let mut weighted = 0.0_f64;
    let mut total = 1e-12_f64;
    for (i, &v) in env.iter().enumerate() {
        let w = f64::from(v.max(0.0));
        weighted += (i as f64) * w;
        total += w;
    }
    weighted / total
}

#[test]
fn rt_process_block_zero_allocations_under_assert_no_alloc() {
    let config = build_all_8_voices_config(48_000.0, 0x1122_3344_5566_7788);
    let mut engine = VocalHarmonyEngine::new(config).ok().unwrap();
    let input = generate_vocal_vowel_signal(48_000.0, BLOCK_FRAMES, 220.0);
    let mut out_l = vec![0.0_f64; BLOCK_FRAMES];
    let mut out_r = vec![0.0_f64; BLOCK_FRAMES];

    let input_f32: Vec<f32> = input.iter().map(|&v| v as f32).collect();
    let mut out_l_f32 = vec![0.0_f32; BLOCK_FRAMES];
    let mut out_r_f32 = vec![0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for block_idx in 0..1000 {
            let res = engine.process_block(&input, &mut out_l, &mut out_r);
            assert!(res.is_ok());
            if block_idx == 500 {
                engine.set_dry_wet_mix(0.6, 0.8);
            }
        }
        let res_f32 = engine.process_block_f32(&input_f32, &mut out_l_f32, &mut out_r_f32);
        assert!(res_f32.is_ok());
        let _snap = engine.telemetry_snapshot();
    });

    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
    assert!(out_l_f32.iter().all(|v| v.is_finite()));
    assert!(out_r_f32.iter().all(|v| v.is_finite()));
}

#[test]
fn rt_vs_offline_parity_within_1e_6() {
    let config = build_all_8_voices_config(48_000.0, 0xCAFE_BABE_1234_5678);
    let total_frames = BLOCK_FRAMES * 32;
    let input = generate_vocal_vowel_signal(48_000.0, total_frames, 196.0);

    let mut offline_engine = VocalHarmonyEngine::new(config.clone()).ok().unwrap();
    let (off_l, off_r, _) = offline_engine.render_offline(&input).ok().unwrap();

    let mut rt_fixed = VocalHarmonyEngine::new(config.clone()).ok().unwrap();
    let mut rt_fixed_l = vec![0.0_f64; total_frames];
    let mut rt_fixed_r = vec![0.0_f64; total_frames];
    for start in (0..total_frames).step_by(BLOCK_FRAMES) {
        let end = (start + BLOCK_FRAMES).min(total_frames);
        rt_fixed
            .process_block(
                &input[start..end],
                &mut rt_fixed_l[start..end],
                &mut rt_fixed_r[start..end],
            )
            .ok()
            .unwrap();
    }

    let mut rt_var = VocalHarmonyEngine::new(config).ok().unwrap();
    let mut rt_var_l = vec![0.0_f64; total_frames];
    let mut rt_var_r = vec![0.0_f64; total_frames];
    let chunk_sizes = [37usize, 64, 128, 91, 256, 19];
    let mut pos = 0usize;
    let mut ci = 0usize;
    while pos < total_frames {
        let len = chunk_sizes[ci % chunk_sizes.len()].min(total_frames - pos);
        rt_var
            .process_block(
                &input[pos..pos + len],
                &mut rt_var_l[pos..pos + len],
                &mut rt_var_r[pos..pos + len],
            )
            .ok()
            .unwrap();
        pos += len;
        ci += 1;
    }

    let mut max_diff_fixed = 0.0_f64;
    let mut max_diff_var = 0.0_f64;
    for i in 0..total_frames {
        max_diff_fixed = max_diff_fixed
            .max((off_l[i] - rt_fixed_l[i]).abs())
            .max((off_r[i] - rt_fixed_r[i]).abs());
        max_diff_var = max_diff_var
            .max((off_l[i] - rt_var_l[i]).abs())
            .max((off_r[i] - rt_var_r[i]).abs());
    }

    assert!(
        max_diff_fixed <= 1e-6,
        "fixed RT vs offline max_abs_diff={max_diff_fixed}"
    );
    assert!(
        max_diff_var <= 1e-6,
        "variable RT vs offline max_abs_diff={max_diff_var}"
    );
}

#[test]
fn sibilance_bypass_reduces_metallic_artifacts_by_at_least_6db() {
    let sr = 48_000.0;
    let frames = BLOCK_FRAMES * 48;
    let sibilant_input = generate_sibilance_signal(sr, frames, 0xABCD_EF01);

    let mut base_cfg = VocalHarmonyConfig {
        sample_rate_hz: sr,
        max_block_frames: BLOCK_FRAMES,
        dry_mix: 0.0,
        wet_mix: 1.0,
        lead_dry_protect: false,
        lpc_order: 20,
        breath_protection: BreathProtectionConfig {
            enabled: false,
            sibilance_bypass_amount: 0.95,
            sibilance_threshold: 0.25,
            breath_floor_dbfs: -42.0,
            unvoiced_dry_mix: 0.0,
        },
        humanize: HumanizeConfig {
            pitch_cents_spread: 0.0,
            timing_ms_spread: 0.0,
            formant_drift_cents: 0.0,
            mod_rate_hz: 0.5,
            seed: RenderSeed::new(77),
        },
        voices: [VoiceParams::default(); MAX_HARMONY_VOICES],
    };
    base_cfg.voices[0] = VoiceParams {
        enabled: true,
        pitch_shift_cents: 700.0,
        formant_shift_cents: 0.0,
        throat_length_ratio: 1.0,
        pan: 0.0,
        depth: 0.0,
        gain_db: 0.0,
        micro_delay_ms: 0.0,
        target_midi_note: 67,
        ..VoiceParams::default()
    };

    let mut bypass_cfg = base_cfg.clone();
    bypass_cfg.breath_protection.enabled = true;

    let mut baseline_engine = VocalHarmonyEngine::new(base_cfg).ok().unwrap();
    let (base_l, base_r, _) = baseline_engine
        .render_offline(&sibilant_input)
        .ok()
        .unwrap();

    let mut bypass_engine = VocalHarmonyEngine::new(bypass_cfg).ok().unwrap();
    let (byp_l, byp_r, byp_snap) = bypass_engine.render_offline(&sibilant_input).ok().unwrap();

    let settle = BLOCK_FRAMES * 12;
    let base_energy: f64 = base_l[settle..]
        .iter()
        .zip(base_r[settle..].iter())
        .map(|(&l, &r)| l * l + r * r)
        .sum();
    let byp_energy: f64 = byp_l[settle..]
        .iter()
        .zip(byp_r[settle..].iter())
        .map(|(&l, &r)| l * l + r * r)
        .sum();

    let reduction_db = 10.0 * (base_energy / byp_energy.max(1e-18)).log10();
    assert!(
        byp_snap.sibilance_bypass_active > 0.5,
        "expected sibilance detector active, got {}",
        byp_snap.sibilance_bypass_active
    );
    assert!(
        reduction_db >= 6.0,
        "expected >= 6 dB metallic artifact reduction on sibilance, got {reduction_db:.2} dB"
    );
}

#[test]
fn independent_pitch_shift_and_formant_throat_shaping() {
    let sr = 48_000.0;
    let frames = BLOCK_FRAMES * 24;
    let vowel = generate_vocal_vowel_signal(sr, frames, 220.0);

    let mut cfg_down = build_all_8_voices_config(sr, 42);
    cfg_down.humanize.formant_drift_cents = 0.0;
    cfg_down.voices[0].formant_shift_cents = -600.0;
    cfg_down.voices[0].throat_length_ratio = 0.65;

    let mut cfg_up = cfg_down.clone();
    cfg_up.voices[0].formant_shift_cents = 600.0;
    cfg_up.voices[0].throat_length_ratio = 1.55;

    let mut engine_down = VocalHarmonyEngine::new(cfg_down).ok().unwrap();
    engine_down.set_selected_telemetry_voice(0).ok().unwrap();
    let (dl, dr, snap_down) = engine_down.render_offline(&vowel).ok().unwrap();

    let mut engine_up = VocalHarmonyEngine::new(cfg_up).ok().unwrap();
    engine_up.set_selected_telemetry_voice(0).ok().unwrap();
    let (ul, ur, snap_up) = engine_up.render_offline(&vowel).ok().unwrap();

    let centroid_down = envelope_spectral_centroid(&snap_down.shifted_formant_env);
    let centroid_up = envelope_spectral_centroid(&snap_up.shifted_formant_env);
    assert!(
        centroid_up > centroid_down + 2.0,
        "expected higher formant/throat warp to shift centroid up: down={centroid_down}, up={centroid_up}"
    );

    let peak = dl
        .iter()
        .chain(dr.iter())
        .chain(ul.iter())
        .chain(ur.iter())
        .fold(0.0_f64, |acc, &v| acc.max(v.abs()));
    assert!(peak > 0.05 && peak <= 1.0, "unexpected output peak {peak}");
}

#[test]
fn fractional_delay_lagrange3_humanize_and_2d_spatial() {
    let mut line = FractionalDelayLine::new(256);
    let sr = 48_000.0;
    let freq = 440.0;
    let target_delay = 17.35_f64;
    let mut max_err = 0.0_f64;
    for n in 0..300 {
        let x = (2.0 * PI * freq * (n as f64) / sr).sin();
        line.push(x);
        if n >= 64 {
            let y = line.read_lagrange3(target_delay);
            let expected = (2.0 * PI * freq * ((n as f64) - target_delay) / sr).sin();
            max_err = max_err.max((y - expected).abs());
        }
    }
    assert!(
        max_err < 1e-4,
        "Lagrange3 fractional delay interpolation error too high: {max_err}"
    );

    let (pl, pr) = equal_power_pan(0.0);
    assert!(((pl * pl + pr * pr) - 1.0).abs() < 1e-12);
    let (left_l, left_r) = equal_power_pan(-1.0);
    assert!(left_l > 0.999 && left_r.abs() < 1e-12);
    let (right_l, right_r) = equal_power_pan(1.0);
    assert!(right_r > 0.999 && right_l.abs() < 1e-12);

    let mut shelf_near = DepthHighShelf::new(sr);
    let mut shelf_far = DepthHighShelf::new(sr);
    let mut energy_near = 0.0_f64;
    let mut energy_far = 0.0_f64;
    for n in 0..1024 {
        let hf = (2.0 * PI * 8_000.0 * (n as f64) / sr).sin();
        let yn = shelf_near.process(hf, 0.0);
        let yf = shelf_far.process(hf, 1.0);
        if n >= 128 {
            energy_near += yn * yn;
            energy_far += yf * yf;
        }
    }
    assert!(
        energy_far < energy_near * 0.25,
        "expected depth high-shelf to attenuate HF significantly: near={energy_near}, far={energy_far}"
    );

    let vowel = generate_vocal_vowel_signal(sr, BLOCK_FRAMES * 16, 220.0);
    let cfg_a = build_all_8_voices_config(sr, 1001);
    let cfg_a_dup = build_all_8_voices_config(sr, 1001);
    let cfg_b = build_all_8_voices_config(sr, 2002);

    let (al, ar, _) = VocalHarmonyEngine::new(cfg_a)
        .ok()
        .unwrap()
        .render_offline(&vowel)
        .ok()
        .unwrap();
    let (dl, dr, _) = VocalHarmonyEngine::new(cfg_a_dup)
        .ok()
        .unwrap()
        .render_offline(&vowel)
        .ok()
        .unwrap();
    let (bl, br, _) = VocalHarmonyEngine::new(cfg_b)
        .ok()
        .unwrap()
        .render_offline(&vowel)
        .ok()
        .unwrap();

    assert_eq!(al, dl);
    assert_eq!(ar, dr);
    let diff_seeds: f64 = al
        .iter()
        .zip(bl.iter())
        .chain(ar.iter().zip(br.iter()))
        .map(|(&a, &b)| (a - b).abs())
        .fold(0.0_f64, f64::max);
    assert!(diff_seeds > 1e-4, "expected distinct RenderSeed outputs");
}

#[test]
fn numerical_stability_44k1_48k_nan_inf_denormal_and_realtime_budget() {
    for sr in [44_100.0, 48_000.0] {
        let cfg = build_all_8_voices_config(sr, 0x9988_7766);
        let mut engine = VocalHarmonyEngine::new(cfg).ok().unwrap();
        let mut input = generate_vocal_vowel_signal(sr, BLOCK_FRAMES * 16, 240.0);
        input[10] = f64::NAN;
        input[42] = f64::INFINITY;
        input[77] = f64::NEG_INFINITY;
        input[129] = 1e-35;
        for slot in &mut input[BLOCK_FRAMES * 8..] {
            *slot = 0.0;
        }

        let mut out_l = vec![0.0_f64; BLOCK_FRAMES];
        let mut out_r = vec![0.0_f64; BLOCK_FRAMES];
        let start = Instant::now();
        for chunk_start in (0..input.len()).step_by(BLOCK_FRAMES) {
            engine
                .process_block(
                    &input[chunk_start..chunk_start + BLOCK_FRAMES],
                    &mut out_l,
                    &mut out_r,
                )
                .ok()
                .unwrap();
            for (&l, &r) in out_l.iter().zip(out_r.iter()) {
                assert!(l.is_finite() && r.is_finite());
                assert!(!l.is_subnormal() && !r.is_subnormal());
            }
        }
        let elapsed = start.elapsed();
        let avg_block_us = elapsed.as_secs_f64() * 1e6 / 16.0;
        let realtime_budget_us = (BLOCK_FRAMES as f64 / sr) * 1e6;
        assert!(
            avg_block_us < realtime_budget_us * 15.0,
            "unexpectedly slow block time at {sr} Hz: {avg_block_us:.1} us"
        );
    }
}

#[test]
fn telemetry_snapshot_solo_mute_and_active_midi_notes() {
    let sr = 48_000.0;
    let mut cfg = build_all_8_voices_config(sr, 777);
    cfg.voices[1].mute = true;
    let mut engine = VocalHarmonyEngine::new(cfg).ok().unwrap();
    let vowel = generate_vocal_vowel_signal(sr, BLOCK_FRAMES * 20, 220.0);
    let (_, _, snap) = engine.render_offline(&vowel).ok().unwrap();

    assert_eq!(snap.active_midi_notes[0], 48);
    assert_eq!(snap.active_midi_notes[1], 0);
    assert!(snap.voice_rms_db[0] > -60.0);
    assert!(snap.voice_rms_db[1] <= SILENCE_FLOOR_DB + 1.0);
    assert!(snap.dry_formant_env.iter().any(|&v| v > 0.1));
    assert!(snap.shifted_formant_env.iter().any(|&v| v > 0.1));

    let mut solo_voice = engine.config().voices[2];
    solo_voice.solo = true;
    engine.set_voice_params(2, solo_voice).ok().unwrap();
    let snap_solo = engine.telemetry_snapshot();
    assert_eq!(snap_solo.active_midi_notes[2], 57);
    assert_eq!(snap_solo.active_midi_notes[0], 0);
}

#[test]
fn validation_rejects_invalid_configs_and_buffers() {
    assert!(matches!(
        VocalHarmonyEngine::new(VocalHarmonyConfig {
            sample_rate_hz: 0.0,
            ..VocalHarmonyConfig::default()
        }),
        Err(VocalHarmonyError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        VocalHarmonyEngine::new(VocalHarmonyConfig {
            max_block_frames: 0,
            ..VocalHarmonyConfig::default()
        }),
        Err(VocalHarmonyError::InvalidMaxBlockFrames { .. })
    ));
    assert!(matches!(
        VocalHarmonyEngine::new(VocalHarmonyConfig {
            lpc_order: 8,
            ..VocalHarmonyConfig::default()
        }),
        Err(VocalHarmonyError::InvalidLpcOrder { .. })
    ));

    let mut engine = VocalHarmonyEngine::new(VocalHarmonyConfig::default())
        .ok()
        .unwrap();
    assert!(matches!(
        engine.set_voice_params(MAX_HARMONY_VOICES, VoiceParams::default()),
        Err(VocalHarmonyError::InvalidVoiceIndex { .. })
    ));
    assert!(matches!(
        engine.set_selected_telemetry_voice(MAX_HARMONY_VOICES),
        Err(VocalHarmonyError::InvalidVoiceIndex { .. })
    ));

    let input = vec![0.0_f64; 16];
    let mut out_l = vec![0.0_f64; 8];
    let mut out_r = vec![0.0_f64; 16];
    assert!(matches!(
        engine.process_block(&input, &mut out_l, &mut out_r),
        Err(VocalHarmonyError::BufferLengthMismatch { .. })
    ));
    assert!(engine.latency_samples() > 0);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/vocal_harmony_engine_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).ok().unwrap();
        assert!(
            !content.contains(concat!("/", "/")),
            "line comment found in {name}"
        );
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment found in {name}"
        );
        if name != "tests.rs" {
            for forbidden in [
                "unsafe",
                "extern ",
                "HashMap",
                "HashSet",
                ".unwrap(",
                ".expect(",
                "panic!(",
                "todo!(",
                "unimplemented!(",
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token '{forbidden}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    assert!(checked_files.len() >= 9);
    assert!(checked_files.contains("mod.rs"));
    assert!(checked_files.contains("config.rs"));
    assert!(checked_files.contains("error.rs"));
    assert!(checked_files.contains("fft.rs"));
    assert!(checked_files.contains("sibilance.rs"));
    assert!(checked_files.contains("formant.rs"));
    assert!(checked_files.contains("delay_spatial.rs"));
    assert!(checked_files.contains("voice.rs"));
    assert!(checked_files.contains("engine.rs"));
    assert!(checked_files.contains("tests.rs"));
}
