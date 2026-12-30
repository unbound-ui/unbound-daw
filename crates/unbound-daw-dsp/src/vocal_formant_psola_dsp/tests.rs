use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::smoother::DENORMAL_FLUSH_THRESHOLD;
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

use super::fft_cepstrum::{CEPSTRUM_FFT_SIZE, CEPSTRUM_HALF_BINS, Radix2Fft1024};
use super::{
    FORMANT_ENVELOPE_BINS, HarmonyVoiceDspParams, VOCAL_PSOLA_VOICE_COUNT, VocalFormantPsolaEngine,
    VocalFormantPsolaParams,
};

fn synthesize_vowel(sample_rate: f64, frames: usize, f0_hz: f64) -> Vec<f32> {
    let formants = [
        (700.0_f64, 120.0_f64, 1.0_f64),
        (1250.0, 160.0, 0.7),
        (2600.0, 220.0, 0.35),
    ];
    let mut out = vec![0.0_f32; frames];
    let max_harmonic = ((sample_rate * 0.42) / f0_hz).floor() as usize;
    let mut weights = Vec::with_capacity(max_harmonic + 1);
    weights.push(0.0_f64);
    let mut norm = 0.0_f64;
    for h in 1..=max_harmonic {
        let freq = f0_hz * (h as f64);
        let mut amp = 0.0_f64;
        for &(fc, bw, gain) in &formants {
            let d = (freq - fc) / bw;
            amp += gain / (1.0 + d * d);
        }
        amp /= (h as f64).powf(0.35);
        weights.push(amp);
        norm += amp;
    }
    let scale = if norm > 1e-6 { 0.45 / norm } else { 0.2 };
    for (n, slot) in out.iter_mut().enumerate() {
        let t = (n as f64) / sample_rate;
        let mut acc = 0.0_f64;
        for (h, &w) in weights.iter().enumerate().skip(1) {
            let freq = f0_hz * (h as f64);
            acc += w * (2.0 * PI * freq * t).sin();
        }
        *slot = (acc * scale) as f32;
    }
    out
}

fn synthesize_sibilant_noise(sample_rate: f64, frames: usize, seed: RenderSeed) -> Vec<f32> {
    let mut rng = DeterministicRng::from_seed(seed);
    let mut out = vec![0.0_f32; frames];
    let mut prev1 = 0.0_f64;
    let mut prev2 = 0.0_f64;
    let _ = sample_rate;
    for slot in &mut out {
        let white = rng.next_f64_bipolar();
        let hp = white - 1.4 * prev1 + 0.55 * prev2;
        prev2 = prev1;
        prev1 = white;
        *slot = (hp * 0.22) as f32;
    }
    out
}

fn spectral_centroid_hz(signal: &[f32], sample_rate: f64) -> f64 {
    let fft = Radix2Fft1024::new();
    let hann = fft.hann_window();
    let mut re = vec![0.0_f64; CEPSTRUM_FFT_SIZE];
    let mut im = vec![0.0_f64; CEPSTRUM_FFT_SIZE];
    let mut mag_acc = vec![0.0_f64; CEPSTRUM_HALF_BINS];
    let mut hops = 0usize;
    let mut pos = 0usize;
    while pos + CEPSTRUM_FFT_SIZE <= signal.len() {
        for i in 0..CEPSTRUM_FFT_SIZE {
            re[i] = (signal[pos + i] as f64) * hann[i];
            im[i] = 0.0;
        }
        fft.forward(&mut re, &mut im);
        for k in 0..CEPSTRUM_HALF_BINS {
            mag_acc[k] += (re[k] * re[k] + im[k] * im[k]).sqrt();
        }
        hops += 1;
        pos += 256;
    }
    if hops == 0 {
        return 0.0;
    }
    let bin_hz = sample_rate / (CEPSTRUM_FFT_SIZE as f64);
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    for (k, &m) in mag_acc.iter().enumerate().skip(1) {
        let freq = (k as f64) * bin_hz;
        if freq <= 6000.0 {
            num += freq * m;
            den += m;
        }
    }
    if den > 1e-12 { num / den } else { 0.0 }
}

fn pearson_correlation(a: &[f32], b: &[f32]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let mut mean_a = 0.0_f64;
    let mut mean_b = 0.0_f64;
    for i in 0..n {
        mean_a += a[i] as f64;
        mean_b += b[i] as f64;
    }
    mean_a /= n as f64;
    mean_b /= n as f64;
    let mut cov = 0.0_f64;
    let mut var_a = 0.0_f64;
    let mut var_b = 0.0_f64;
    for i in 0..n {
        let da = (a[i] as f64) - mean_a;
        let db = (b[i] as f64) - mean_b;
        cov += da * db;
        var_a += da * da;
        var_b += db * db;
    }
    let denom = (var_a * var_b).sqrt();
    if denom > 1e-12 { cov / denom } else { 0.0 }
}

fn full_load_params() -> VocalFormantPsolaParams {
    VocalFormantPsolaParams {
        lead_pitch_shift_cents: 250.0,
        lead_formant_shift_cents: -120.0,
        formant_preserve_amount: 1.0,
        unvoiced_passthrough_amount: 0.9,
        sibilance_zcr_threshold: 0.16,
        sibilance_hfr_threshold: 0.32,
        lead_gain_linear: 0.9,
        dry_wet: 1.0,
        voices: [
            HarmonyVoiceDspParams {
                enabled: true,
                pitch_shift_cents: -1200.0,
                formant_shift_cents: -200.0,
                gain_linear: 0.35,
                pan: -0.85,
                micro_delay_ms: 4.0,
            },
            HarmonyVoiceDspParams {
                enabled: true,
                pitch_shift_cents: 400.0,
                formant_shift_cents: 0.0,
                gain_linear: 0.35,
                pan: -0.35,
                micro_delay_ms: 8.0,
            },
            HarmonyVoiceDspParams {
                enabled: true,
                pitch_shift_cents: 700.0,
                formant_shift_cents: 100.0,
                gain_linear: 0.35,
                pan: 0.45,
                micro_delay_ms: 12.0,
            },
            HarmonyVoiceDspParams {
                enabled: true,
                pitch_shift_cents: 1200.0,
                formant_shift_cents: 150.0,
                gain_linear: 0.30,
                pan: 0.9,
                micro_delay_ms: 17.0,
            },
        ],
    }
}

#[test]
fn rt_process_block_zero_heap_alloc_1000_blocks() {
    let sr = 48_000.0_f32;
    let seed = RenderSeed::new(842_001);
    let mut engine = VocalFormantPsolaEngine::new(sr, BLOCK_FRAMES, seed);
    engine.set_params(&full_load_params());

    let input = synthesize_vowel(sr as f64, BLOCK_FRAMES, 210.0);
    let mut out_l = vec![0.0_f32; BLOCK_FRAMES];
    let mut out_r = vec![0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for _ in 0..1000 {
            engine.process_block(&input, &mut out_l, &mut out_r);
        }
    });

    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    assert!(out_l.iter().any(|s| s.abs() > 1e-4));
    assert!(out_r.iter().any(|s| s.abs() > 1e-4));
}

#[test]
fn rt_chunked_matches_offline_within_1e6() {
    let sr = 48_000.0_f32;
    let seed = RenderSeed::new(842_002);
    let total_frames = 8192;
    let input = synthesize_vowel(sr as f64, total_frames, 196.0);
    let params = full_load_params();

    let mut offline_engine = VocalFormantPsolaEngine::new(sr, 256, seed);
    offline_engine.set_params(&params);
    let mut off_l = vec![0.0_f32; total_frames];
    let mut off_r = vec![0.0_f32; total_frames];
    offline_engine.process_offline(&input, &mut off_l, &mut off_r);

    for chunk_size in [32usize, 64, 128, 256] {
        let mut rt_engine = VocalFormantPsolaEngine::new(sr, chunk_size, seed);
        rt_engine.set_params(&params);
        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];

        let mut pos = 0usize;
        while pos < total_frames {
            let end = (pos + chunk_size).min(total_frames);
            rt_engine.process_block(&input[pos..end], &mut rt_l[pos..end], &mut rt_r[pos..end]);
            pos = end;
        }

        let mut max_diff = 0.0_f32;
        for i in 0..total_frames {
            let dl = (rt_l[i] - off_l[i]).abs();
            let dr = (rt_r[i] - off_r[i]).abs();
            max_diff = max_diff.max(dl).max(dr);
        }
        assert!(
            max_diff <= 1e-6,
            "chunk_size={chunk_size} exceeded parity tolerance: max_diff={max_diff}"
        );
    }
}

#[test]
fn nan_inf_denormal_and_silence_immunity() {
    let sr = 48_000.0_f32;
    let seed = RenderSeed::new(842_003);
    let mut engine = VocalFormantPsolaEngine::new(sr, BLOCK_FRAMES, seed);
    engine.set_params(&full_load_params());

    let mut hostile = vec![0.0_f32; 4096];
    for (i, sample) in hostile.iter_mut().enumerate() {
        *sample = match i % 8 {
            0 => f32::NAN,
            1 => f32::INFINITY,
            2 => f32::NEG_INFINITY,
            3 => 1e-38_f32,
            4 => -1e-38_f32,
            _ => 0.0_f32,
        };
    }

    let mut out_l = vec![0.0_f32; hostile.len()];
    let mut out_r = vec![0.0_f32; hostile.len()];
    engine.process_offline(&hostile, &mut out_l, &mut out_r);

    for &s in out_l.iter().chain(out_r.iter()) {
        assert!(s.is_finite());
        assert!(
            s.abs() == 0.0 || (s.abs() as f64) >= DENORMAL_FLUSH_THRESHOLD,
            "denormal leaked: {s:e}"
        );
    }

    let silence = vec![0.0_f32; 4096];
    let mut sil_l = vec![0.0_f32; silence.len()];
    let mut sil_r = vec![0.0_f32; silence.len()];
    engine.process_offline(&silence, &mut sil_l, &mut sil_r);
    for &s in sil_l.iter().chain(sil_r.iter()) {
        assert!(s.is_finite());
        assert!(s.abs() == 0.0 || (s.abs() as f64) >= DENORMAL_FLUSH_THRESHOLD);
    }

    let recovery = synthesize_vowel(sr as f64, 8192, 220.0);
    let mut rec_l = vec![0.0_f32; recovery.len()];
    let mut rec_r = vec![0.0_f32; recovery.len()];
    engine.process_offline(&recovery, &mut rec_l, &mut rec_r);

    assert!(rec_l.iter().all(|s| s.is_finite()));
    assert!(rec_r.iter().all(|s| s.is_finite()));
    let tail_energy: f32 = rec_l[4096..].iter().map(|s| s * s).sum();
    assert!(
        tail_energy > 1e-2,
        "engine failed to recover: {tail_energy}"
    );
}

#[test]
fn cepstral_formant_preservation_regression() {
    let sr = 48_000.0_f32;
    let seed = RenderSeed::new(842_004);
    let frames = 16_384;
    let vowel = synthesize_vowel(sr as f64, frames, 180.0);

    let mut params_preserved = VocalFormantPsolaParams {
        lead_pitch_shift_cents: 500.0,
        lead_formant_shift_cents: 0.0,
        formant_preserve_amount: 1.0,
        unvoiced_passthrough_amount: 0.0,
        dry_wet: 1.0,
        ..VocalFormantPsolaParams::default()
    };
    let mut engine_preserved = VocalFormantPsolaEngine::new(sr, BLOCK_FRAMES, seed);
    engine_preserved.set_params(&params_preserved);
    let mut pres_l = vec![0.0_f32; frames];
    let mut pres_r = vec![0.0_f32; frames];
    engine_preserved.process_offline(&vowel, &mut pres_l, &mut pres_r);

    params_preserved.formant_preserve_amount = 0.0;
    let mut engine_unpreserved = VocalFormantPsolaEngine::new(sr, BLOCK_FRAMES, seed);
    engine_unpreserved.set_params(&params_preserved);
    let mut unpres_l = vec![0.0_f32; frames];
    let mut unpres_r = vec![0.0_f32; frames];
    engine_unpreserved.process_offline(&vowel, &mut unpres_l, &mut unpres_r);

    let settle = engine_preserved.latency_frames() + 4096;
    let dry_centroid = spectral_centroid_hz(&vowel[settle..], sr as f64);
    let pres_centroid = spectral_centroid_hz(&pres_l[settle..], sr as f64);
    let unpres_centroid = spectral_centroid_hz(&unpres_l[settle..], sr as f64);

    let pres_shift = (pres_centroid - dry_centroid).abs();
    let unpres_shift = (unpres_centroid - dry_centroid).abs();

    assert!(
        pres_shift < unpres_shift * 0.65,
        "formant preservation did not reduce centroid shift: dry={dry_centroid:.1}Hz, pres={pres_centroid:.1}Hz (shift={pres_shift:.1}), unpres={unpres_centroid:.1}Hz (shift={unpres_shift:.1})"
    );
}

#[test]
fn unvoiced_sibilant_transparent_passthrough_regression() {
    let sr = 48_000.0_f32;
    let seed = RenderSeed::new(842_005);
    let frames = 16_384;
    let sibilant = synthesize_sibilant_noise(sr as f64, frames, seed);

    let mut params_on = VocalFormantPsolaParams {
        lead_pitch_shift_cents: 500.0,
        lead_formant_shift_cents: -300.0,
        formant_preserve_amount: 1.0,
        unvoiced_passthrough_amount: 1.0,
        sibilance_zcr_threshold: 0.16,
        sibilance_hfr_threshold: 0.30,
        lead_gain_linear: 1.0,
        dry_wet: 1.0,
        voices: [HarmonyVoiceDspParams::default(); VOCAL_PSOLA_VOICE_COUNT],
    };
    let mut engine_on = VocalFormantPsolaEngine::new(sr, BLOCK_FRAMES, seed);
    engine_on.set_params(&params_on);
    let mut on_l = vec![0.0_f32; frames];
    let mut on_r = vec![0.0_f32; frames];
    engine_on.process_offline(&sibilant, &mut on_l, &mut on_r);
    let snap_on = engine_on.telemetry_snapshot();

    params_on.unvoiced_passthrough_amount = 0.0;
    let mut engine_off = VocalFormantPsolaEngine::new(sr, BLOCK_FRAMES, seed);
    engine_off.set_params(&params_on);
    let mut off_l = vec![0.0_f32; frames];
    let mut off_r = vec![0.0_f32; frames];
    engine_off.process_offline(&sibilant, &mut off_l, &mut off_r);

    let lat = engine_on.latency_frames();
    let start = lat + 2048;
    let dry_aligned = &sibilant[start - lat..frames - lat];
    let corr_on = pearson_correlation(&on_l[start..frames], dry_aligned);
    let corr_off = pearson_correlation(&off_l[start..frames], dry_aligned);

    assert!(
        snap_on.unvoiced_passthrough_mask > 0.6,
        "expected unvoiced_passthrough_mask > 0.6, got {}",
        snap_on.unvoiced_passthrough_mask
    );
    assert!(
        corr_on > 0.75 && corr_on > corr_off + 0.35,
        "expected transparent passthrough correlation boost: corr_on={corr_on:.4}, corr_off={corr_off:.4}"
    );
}

#[test]
fn four_voice_harmony_pan_delay_and_telemetry_validity() {
    let sr = 48_000.0_f32;
    let seed = RenderSeed::new(842_006);
    let frames = 16_384;
    let vowel = synthesize_vowel(sr as f64, frames, 220.0);

    let mut engine = VocalFormantPsolaEngine::new(sr, BLOCK_FRAMES, seed);
    engine.set_params(&full_load_params());
    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];
    engine.process_offline(&vowel, &mut out_l, &mut out_r);

    let settle = engine.latency_frames() + 4096;
    let mut diff_energy = 0.0_f64;
    let mut sum_energy = 0.0_f64;
    for i in settle..frames {
        let l = out_l[i] as f64;
        let r = out_r[i] as f64;
        diff_energy += (l - r) * (l - r);
        sum_energy += (l + r) * (l + r);
    }
    assert!(sum_energy > 1e-2);
    assert!(
        diff_energy > 1e-3,
        "expected stereo separation across panned harmony voices, diff_energy={diff_energy}"
    );

    let snap = engine.telemetry_snapshot();
    assert!(snap.detected_f0_hz.is_finite() && snap.detected_f0_hz > 100.0);
    assert!(snap.target_f0_hz.is_finite() && snap.target_f0_hz > snap.detected_f0_hz);
    assert!(
        snap.unvoiced_passthrough_mask.is_finite()
            && (0.0..=1.0).contains(&snap.unvoiced_passthrough_mask)
    );
    assert!(snap.lead_rms.is_finite() && snap.lead_rms > 1e-4);
    for (idx, &v_rms) in snap.voice_rms.iter().enumerate() {
        assert!(
            v_rms.is_finite() && v_rms > 1e-4,
            "voice {idx} rms invalid: {v_rms}"
        );
    }
    assert_eq!(snap.formant_envelope.len(), FORMANT_ENVELOPE_BINS);
    assert!(
        snap.formant_envelope
            .iter()
            .all(|v| v.is_finite() && *v >= 0.0)
    );
    assert!(snap.formant_envelope.iter().any(|&v| v > 1e-3));

    engine.reset(seed);
    let snap_reset = engine.telemetry_snapshot();
    assert_eq!(snap_reset.lead_rms, 0.0);
    assert_eq!(snap_reset.detected_f0_hz, 0.0);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/vocal_formant_psola_dsp");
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

    for expected in [
        "mod.rs",
        "fft_cepstrum.rs",
        "psola_core.rs",
        "unvoiced_passthrough.rs",
        "harmony_engine.rs",
        "telemetry.rs",
        "tests.rs",
    ] {
        assert!(
            checked_files.contains(expected),
            "missing expected module file {expected}"
        );
    }
}
