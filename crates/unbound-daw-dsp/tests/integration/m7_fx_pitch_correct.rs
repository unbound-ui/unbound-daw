use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::fx_pitch_correct::{
    NoteRoot, PitchCorrectConfig, PitchCorrector, ScalePreset, ScaleQuantizer, YinConfig,
    YinPitchDetector, render_pitch_correct_offline,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DeterministicRng, RenderSeed, analyze_stereo_slices_detailed,
    compute_acoustic_delta,
};

fn synth_vocal_harmonic(
    sr_hz: u32,
    len: usize,
    fundamental_hz: f64,
    formants: &[(f64, f64)],
) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    let nyquist = f64::from(sr_hz) * 0.45;
    let max_h = ((nyquist / fundamental_hz).floor() as usize).clamp(1, 20);
    let mut weights = Vec::with_capacity(max_h);
    let mut weight_sum = 0.0;
    for h in 1..=max_h {
        let freq = fundamental_hz * (h as f64);
        let mut env = 0.15 / (h as f64).powf(0.8);
        for &(center, bw) in formants {
            let d = (freq - center) / bw;
            env += (-0.5 * d * d).exp();
        }
        weights.push(env);
        weight_sum += env;
    }
    let norm = 0.42 / weight_sum.max(1e-6);
    for i in 0..len {
        let t = (i as f64) / f64::from(sr_hz);
        let mut l = 0.0;
        let mut r = 0.0;
        for (idx, &w) in weights.iter().enumerate() {
            let h = (idx + 1) as f64;
            let phase = TAU * fundamental_hz * h * t;
            l += w * phase.sin();
            r += w * (phase + 0.08 * h).sin();
        }
        left.push((l * norm) as f32);
        right.push((r * norm) as f32);
    }
    (left, right)
}

fn synth_unvoiced_sibilance(len: usize, seed: u64) -> (Vec<f32>, Vec<f32>) {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    let mut prev_l = 0.0;
    let mut prev_r = 0.0;
    for _ in 0..len {
        let nl = rng.next_f64_bipolar() * 0.2;
        let nr = rng.next_f64_bipolar() * 0.2;
        let hp_l = nl - 0.85 * prev_l;
        let hp_r = nr - 0.85 * prev_r;
        prev_l = nl;
        prev_r = nr;
        left.push(hp_l as f32);
        right.push(hp_r as f32);
    }
    (left, right)
}

fn measure_pitch_hz(sr_hz: u32, samples: &[f32]) -> f64 {
    let mut yin = YinPitchDetector::new(YinConfig::new(f64::from(sr_hz)));
    let frame_len = yin.frame_len();
    let start = samples.len().saturating_sub(frame_len + 2048);
    let frame: Vec<f64> = samples[start..(start + frame_len)]
        .iter()
        .map(|&s| f64::from(s))
        .collect();
    let det = yin.analyze(&frame);
    assert!(det.is_voiced, "expected voiced pitch detection");
    det.fundamental_hz
}

#[test]
fn yin_detector_accuracy_unvoiced_gating_and_octave_hysteresis() {
    let sr_hz = 48_000_u32;
    let mut yin = YinPitchDetector::new(YinConfig::new(f64::from(sr_hz)));
    let frame_len = yin.frame_len();

    for &freq in &[110.0, 220.0, 329.627_56, 440.0, 587.33] {
        yin.reset();
        let mut frame = Vec::with_capacity(frame_len);
        for i in 0..frame_len {
            let t = (i as f64) / f64::from(sr_hz);
            let s = 0.45 * (TAU * freq * t).sin() + 0.18 * (TAU * 2.0 * freq * t).sin();
            frame.push(s);
        }
        let det = yin.analyze(&frame);
        assert!(det.is_voiced);
        assert!(det.confidence > 0.85, "low confidence: {}", det.confidence);
        let cents_err = 1_200.0 * (det.fundamental_hz / freq).log2().abs();
        assert!(
            cents_err < 2.0,
            "freq {freq} Hz detected {} Hz (err {cents_err} cents)",
            det.fundamental_hz
        );
    }

    let (noise_l, _) = synth_unvoiced_sibilance(frame_len, 0xCAFE_1234);
    let noise_frame: Vec<f64> = noise_l.iter().map(|&s| f64::from(s)).collect();
    let unvoiced = yin.analyze(&noise_frame);
    assert!(!unvoiced.is_voiced);
    assert_eq!(unvoiced.fundamental_hz, 0.0);
    assert_eq!(unvoiced.confidence, 0.0);

    let silence = vec![0.0_f64; frame_len];
    let silent = yin.analyze(&silence);
    assert!(!silent.is_voiced);

    yin.reset();
    let mut base_frame = Vec::with_capacity(frame_len);
    let mut oct_frame = Vec::with_capacity(frame_len);
    for i in 0..frame_len {
        let t = (i as f64) / f64::from(sr_hz);
        base_frame.push(0.45 * (TAU * 220.0 * t).sin() + 0.25 * (TAU * 440.0 * t).sin());
        oct_frame.push(0.22 * (TAU * 220.0 * t).sin() + 0.45 * (TAU * 440.0 * t).sin());
    }
    let d1 = yin.analyze(&base_frame);
    assert!((d1.fundamental_hz - 220.0).abs() < 2.0);
    let d2 = yin.analyze(&oct_frame);
    assert!(
        (d2.fundamental_hz - 220.0).abs() < 5.0,
        "single-frame octave glitch should be held by hysteresis, got {}",
        d2.fundamental_hz
    );
}

#[test]
fn scale_quantizer_masks_roots_and_custom_bitmask() {
    let q_major = ScaleQuantizer::new(NoteRoot::C, ScalePreset::Major, 440.0);
    let c_sharp_hz = q_major.midi_to_hz(61.0);
    let res = q_major.quantize(c_sharp_hz, 0.0, 0.0);
    assert_eq!(res.target_midi, 60.0);

    let q_minor = ScaleQuantizer::new(NoteRoot::A, ScalePreset::NaturalMinor, 440.0);
    let a4_sharp_35c = 440.0 * 2.0_f64.powf(35.0 / 1_200.0);
    let res_a = q_minor.quantize(a4_sharp_35c, 0.0, 0.0);
    assert!((res_a.target_hz - 440.0).abs() < 1e-6);
    assert!((res_a.cents_deviation - 35.0).abs() < 1e-4);

    let res_tr = q_minor.quantize(a4_sharp_35c, 2.0, 10.0);
    assert!((res_tr.target_midi - 71.1).abs() < 1e-6);

    let q_custom = ScaleQuantizer::new(NoteRoot::D, ScalePreset::Custom(0b0000_1000_0001), 440.0);
    let f4_hz = q_custom.midi_to_hz(65.0);
    let res_c = q_custom.quantize(f4_hz, 0.0, 0.0);
    assert_eq!(res_c.target_midi, 62.0);
}

#[test]
fn realtime_zero_alloc_dual_path_determinism_and_latency() {
    let sr_hz = 48_000_u32;
    let len = BLOCK_FRAMES * 128;
    let formants = [(700.0, 160.0), (1_800.0, 260.0), (2_900.0, 350.0)];
    let sharp_a4 = 440.0 * 2.0_f64.powf(35.0 / 1_200.0);
    let (src_l, src_r) = synth_vocal_harmonic(sr_hz, len, sharp_a4, &formants);

    let mut cfg = PitchCorrectConfig::new(sr_hz);
    cfg.root = NoteRoot::A;
    cfg.scale = ScalePreset::Major;
    cfg.retune_speed_ms = 5.0;
    cfg.preserve_formants = true;
    cfg.formant_shift_semitones = 2.0;

    let (off_l, off_r, _) = render_pitch_correct_offline(cfg, &src_l, &src_r).unwrap();

    let mut rt_block = PitchCorrector::new(cfg).unwrap();
    assert_eq!(rt_block.latency_samples(), 1024);
    let mut blk_l = src_l.clone();
    let mut blk_r = src_r.clone();

    assert_no_alloc(|| {
        let mut offset = 0usize;
        while offset < len {
            let end = (offset + BLOCK_FRAMES).min(len);
            rt_block.process_block_f32(&mut blk_l[offset..end], &mut blk_r[offset..end]);
            offset = end;
        }
    });

    let mut max_diff_block = 0.0_f32;
    for i in 0..len {
        assert_eq!(off_l[i].to_bits(), blk_l[i].to_bits());
        assert_eq!(off_r[i].to_bits(), blk_r[i].to_bits());
        max_diff_block = max_diff_block
            .max((off_l[i] - blk_l[i]).abs())
            .max((off_r[i] - blk_r[i]).abs());
    }
    assert_eq!(max_diff_block, 0.0);

    let mut rt_unaligned = PitchCorrector::new(cfg).unwrap();
    let mut una_l = src_l.clone();
    let mut una_r = src_r.clone();
    let chunks = [37usize, 53, 19, 211, 100, 7, 173];
    let mut offset = 0usize;
    let mut c_idx = 0usize;
    assert_no_alloc(|| {
        while offset < len {
            let step = chunks[c_idx % chunks.len()];
            c_idx += 1;
            let end = (offset + step).min(len);
            rt_unaligned.process_block_f32(&mut una_l[offset..end], &mut una_r[offset..end]);
            offset = end;
        }
    });
    for i in 0..len {
        assert_eq!(off_l[i].to_bits(), una_l[i].to_bits());
        assert_eq!(off_r[i].to_bits(), una_r[i].to_bits());
    }

    let mut bypass_cfg = PitchCorrectConfig::new(sr_hz);
    bypass_cfg.correction_amount = 0.0;
    bypass_cfg.preserve_formants = false;
    bypass_cfg.formant_shift_semitones = 0.0;
    let mut impulse_eng = PitchCorrector::new(bypass_cfg).unwrap();
    let lat = impulse_eng.latency_samples();
    let mut imp_l = vec![0.0_f64; lat + 512];
    let mut imp_r = vec![0.0_f64; lat + 512];
    imp_l[0] = 1.0;
    imp_r[0] = 1.0;
    impulse_eng.process_block(&mut imp_l, &mut imp_r);
    let (peak_idx, peak_val) =
        imp_l
            .iter()
            .enumerate()
            .fold((0usize, 0.0_f64), |acc, (idx, &v)| {
                if v.abs() > acc.1 { (idx, v.abs()) } else { acc }
            });
    assert_eq!(peak_idx, lat);
    assert!((peak_val - 1.0).abs() < 1e-3, "impulse peak {peak_val}");
}

#[test]
fn acoustic_gate_pitch_convergence_formant_shift_and_unvoiced_bypass() {
    let sr = SampleRate::new(48_000).unwrap();
    let sr_hz = sr.get();
    let len = 48_000usize;
    let formants = [(650.0, 140.0), (1_550.0, 220.0), (2_750.0, 320.0)];

    let detuned_hz = 440.0 * 2.0_f64.powf(35.0 / 1_200.0);
    let (detuned_l, detuned_r) = synth_vocal_harmonic(sr_hz, len, detuned_hz, &formants);

    let mut tune_cfg = PitchCorrectConfig::new(sr_hz);
    tune_cfg.root = NoteRoot::A;
    tune_cfg.scale = ScalePreset::Major;
    tune_cfg.retune_speed_ms = 2.0;
    tune_cfg.humanize = 0.0;
    tune_cfg.correction_amount = 1.0;
    tune_cfg.preserve_formants = true;

    let (tuned_l, tuned_r, telemetry) =
        render_pitch_correct_offline(tune_cfg, &detuned_l, &detuned_r).unwrap();
    assert!(telemetry.is_voiced);
    assert!(telemetry.confidence > 0.8);
    assert!((telemetry.target_hz - 440.0).abs() < 0.5);

    let measured_hz = measure_pitch_hz(sr_hz, &tuned_l);
    let residual_cents = 1_200.0 * (measured_hz / 440.0).log2().abs();
    assert!(
        residual_cents < 5.0,
        "expected convergence within 5 cents of 440 Hz, got {measured_hz} Hz ({residual_cents} cents)"
    );

    let base_report = analyze_stereo_slices_detailed(&detuned_l[4096..], &detuned_r[4096..], sr);
    let tuned_report = analyze_stereo_slices_detailed(&tuned_l[4096..], &tuned_r[4096..], sr);
    assert_eq!(tuned_report.core.clip_sample_count, 0);
    let tune_delta = compute_acoustic_delta(&base_report, &tuned_report);
    assert!(tune_delta.delta_true_peak_dbtp.is_finite());

    let (vocal_l, vocal_r) = synth_vocal_harmonic(sr_hz, len, 165.0, &formants);

    let mut base_f_cfg = PitchCorrectConfig::new(sr_hz);
    base_f_cfg.correction_amount = 0.0;
    base_f_cfg.preserve_formants = true;
    base_f_cfg.formant_shift_semitones = 0.0;
    let (f0_l, f0_r, _) = render_pitch_correct_offline(base_f_cfg, &vocal_l, &vocal_r).unwrap();

    let mut up_f_cfg = base_f_cfg;
    up_f_cfg.formant_shift_semitones = 6.0;
    let (f_up_l, f_up_r, _) = render_pitch_correct_offline(up_f_cfg, &vocal_l, &vocal_r).unwrap();

    let mut dn_f_cfg = base_f_cfg;
    dn_f_cfg.formant_shift_semitones = -6.0;
    let (f_dn_l, f_dn_r, _) = render_pitch_correct_offline(dn_f_cfg, &vocal_l, &vocal_r).unwrap();

    let rep_0 = analyze_stereo_slices_detailed(&f0_l[4096..], &f0_r[4096..], sr);
    let rep_up = analyze_stereo_slices_detailed(&f_up_l[4096..], &f_up_r[4096..], sr);
    let rep_dn = analyze_stereo_slices_detailed(&f_dn_l[4096..], &f_dn_r[4096..], sr);

    assert_eq!(rep_up.core.clip_sample_count, 0);
    assert_eq!(rep_dn.core.clip_sample_count, 0);

    let c0 = rep_0
        .acoustic_features
        .as_ref()
        .unwrap()
        .spectral_centroid_hz;
    let c_up = rep_up
        .acoustic_features
        .as_ref()
        .unwrap()
        .spectral_centroid_hz;
    let c_dn = rep_dn
        .acoustic_features
        .as_ref()
        .unwrap()
        .spectral_centroid_hz;

    assert!(
        c_up > c0 + 120.0,
        "expected +6st formant shift centroid {c_up} > baseline {c0}"
    );
    assert!(
        c_dn + 120.0 < c0,
        "expected -6st formant shift centroid {c_dn} < baseline {c0}"
    );

    let formant_delta = compute_acoustic_delta(&rep_0, &rep_up);
    assert!(
        formant_delta.delta_band_energies.high_dbfs.abs() > 0.5
            || formant_delta.delta_band_energies.mid_dbfs.abs() > 0.5
    );

    let (sib_l, sib_r) = synth_unvoiced_sibilance(24_000, 0x9988_7766);
    let mut unv_cfg = PitchCorrectConfig::new(sr_hz);
    unv_cfg.root = NoteRoot::A;
    unv_cfg.scale = ScalePreset::Major;
    unv_cfg.transpose_semitones = 5.0;
    unv_cfg.preserve_formants = false;
    let (sib_out_l, sib_out_r, sib_tel) =
        render_pitch_correct_offline(unv_cfg, &sib_l, &sib_r).unwrap();
    assert!(!sib_tel.is_voiced);
    assert!((sib_tel.applied_pitch_ratio - 1.0).abs() < 1e-3);
    let sib_rep = analyze_stereo_slices_detailed(&sib_out_l[2048..], &sib_out_r[2048..], sr);
    assert_eq!(sib_rep.core.clip_sample_count, 0);
    for (&l, &r) in sib_out_l.iter().zip(sib_out_r.iter()) {
        assert!(l.is_finite() && r.is_finite());
        assert!(l.abs() < 1.0 && r.abs() < 1.0);
    }
}
