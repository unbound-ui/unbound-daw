use super::*;
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};
use assert_no_alloc::assert_no_alloc;
use std::f64::consts::PI;

fn rms_linear(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

fn rms_dbfs(samples: &[f32]) -> f64 {
    let r = rms_linear(samples);
    if r <= 1e-12 { -240.0 } else { 20.0 * r.log10() }
}

fn scale_to_rms_dbfs(samples: &mut [f32], target_dbfs: f64) {
    let cur = rms_linear(samples);
    if cur <= 1e-12 {
        return;
    }
    let target = 10.0_f64.powf(target_dbfs * 0.05);
    let gain = target / cur;
    for s in samples.iter_mut() {
        *s = (f64::from(*s) * gain) as f32;
    }
}

fn synth_vowel(sample_rate: u32, len: usize, f0_hz: f64, target_dbfs: f64) -> Vec<f32> {
    let sr = f64::from(sample_rate);
    let harmonics: [(f64, f64); 7] = [
        (1.0, 1.0),
        (2.0, 0.72),
        (3.0, 0.55),
        (4.0, 0.35),
        (5.0, 0.22),
        (6.0, 0.14),
        (7.0, 0.08),
    ];
    let mut out = Vec::with_capacity(len);
    for n in 0..len {
        let t = (n as f64) / sr;
        let mut v = 0.0_f64;
        for &(mult, amp) in &harmonics {
            v += amp * (2.0 * PI * f0_hz * mult * t).sin();
        }
        out.push(v as f32);
    }
    scale_to_rms_dbfs(&mut out, target_dbfs);
    out
}

fn synth_breath_pink(sample_rate: u32, len: usize, seed: u64, target_dbfs: f64) -> Vec<f32> {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut b0 = 0.0_f64;
    let mut b1 = 0.0_f64;
    let mut b2 = 0.0_f64;
    let mut hp1 = BiquadStage::butterworth_highpass(sample_rate, 1_400.0);
    let mut hp2 = BiquadStage::butterworth_highpass(sample_rate, 1_400.0);
    let mut lp1 = BiquadStage::butterworth_lowpass(sample_rate, 6_000.0);
    let mut lp2 = BiquadStage::butterworth_lowpass(sample_rate, 6_000.0);
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        let white = rng.next_f64_bipolar();
        b0 = 0.99765 * b0 + white * 0.0990460;
        b1 = 0.96300 * b1 + white * 0.2965164;
        b2 = 0.57000 * b2 + white * 1.0526913;
        let pink = b0 + b1 + b2 + white * 0.1848;
        let shaped = lp2.process(lp1.process(hp2.process(hp1.process(pink))));
        out.push(shaped as f32);
    }
    scale_to_rms_dbfs(&mut out, target_dbfs);
    out
}

fn synth_sibilance(sample_rate: u32, len: usize, seed: u64, target_dbfs: f64) -> Vec<f32> {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut hp1 = BiquadStage::butterworth_highpass(sample_rate, 6_000.0);
    let mut hp2 = BiquadStage::butterworth_highpass(sample_rate, 6_000.0);
    let mut hp3 = BiquadStage::butterworth_highpass(sample_rate, 6_000.0);
    let mut lp1 = BiquadStage::butterworth_lowpass(sample_rate, 9_000.0);
    let mut lp2 = BiquadStage::butterworth_lowpass(sample_rate, 9_000.0);
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        let white = rng.next_f64_bipolar();
        let band = lp2.process(lp1.process(hp3.process(hp2.process(hp1.process(white)))));
        out.push(band as f32);
    }
    scale_to_rms_dbfs(&mut out, target_dbfs);
    out
}

fn compute_class_f1(
    truth: &[DetectedVocalClass],
    predicted: &[DetectedVocalClass],
    target: DetectedVocalClass,
) -> f64 {
    let mut tp = 0_u64;
    let mut fp = 0_u64;
    let mut fn_count = 0_u64;
    for (&t, &p) in truth.iter().zip(predicted.iter()) {
        match (t == target, p == target) {
            (true, true) => tp += 1,
            (false, true) => fp += 1,
            (true, false) => fn_count += 1,
            (false, false) => {}
        }
    }
    let denom = 2 * tp + fp + fn_count;
    if denom == 0 {
        1.0
    } else {
        (2.0 * (tp as f64)) / (denom as f64)
    }
}

#[test]
fn classifier_three_class_f1_and_zero_vowel_false_attenuation() {
    let sample_rate = 48_000_u32;
    let silence_len = 4_800_usize;
    let breath_len = 14_400_usize;
    let vowel_len = 24_000_usize;
    let sib_len = 9_600_usize;

    let mut signal = Vec::new();
    let mut truth = Vec::new();

    let push_region = |sig: &mut Vec<f32>,
                       labels: &mut Vec<DetectedVocalClass>,
                       samples: &[f32],
                       class: DetectedVocalClass| {
        sig.extend_from_slice(samples);
        labels.resize(labels.len() + samples.len(), class);
    };

    push_region(
        &mut signal,
        &mut truth,
        &vec![0.0_f32; silence_len],
        DetectedVocalClass::Silence,
    );
    push_region(
        &mut signal,
        &mut truth,
        &synth_breath_pink(sample_rate, breath_len, 101, -30.0),
        DetectedVocalClass::Breath,
    );
    push_region(
        &mut signal,
        &mut truth,
        &synth_vowel(sample_rate, vowel_len, 180.0, -12.0),
        DetectedVocalClass::Vowel,
    );
    push_region(
        &mut signal,
        &mut truth,
        &synth_sibilance(sample_rate, sib_len, 202, -18.0),
        DetectedVocalClass::Sibilance,
    );
    push_region(
        &mut signal,
        &mut truth,
        &synth_vowel(sample_rate, vowel_len, 220.0, -12.0),
        DetectedVocalClass::Vowel,
    );
    push_region(
        &mut signal,
        &mut truth,
        &synth_breath_pink(sample_rate, breath_len, 303, -28.0),
        DetectedVocalClass::Breath,
    );
    push_region(
        &mut signal,
        &mut truth,
        &synth_sibilance(sample_rate, sib_len, 404, -17.0),
        DetectedVocalClass::Sibilance,
    );
    push_region(
        &mut signal,
        &mut truth,
        &vec![0.0_f32; silence_len],
        DetectedVocalClass::Silence,
    );

    let analyzer_res = VocalCleanAnalyzer::new(sample_rate, VocalCleanDetectConfig::default());
    assert!(analyzer_res.is_ok());
    let mut analyzer = match analyzer_res {
        Ok(a) => a,
        Err(_) => return,
    };

    let segments = analyzer.analyze(&signal);
    assert!(!segments.is_empty());

    let mut predicted = vec![DetectedVocalClass::Silence; signal.len()];
    for seg in &segments {
        let start = (seg.start_frame as usize).min(signal.len());
        let end = (seg.end_frame as usize).min(signal.len());
        for slot in &mut predicted[start..end] {
            *slot = seg.class;
        }
    }

    let vowel_f1 = compute_class_f1(&truth, &predicted, DetectedVocalClass::Vowel);
    let breath_f1 = compute_class_f1(&truth, &predicted, DetectedVocalClass::Breath);
    let sib_f1 = compute_class_f1(&truth, &predicted, DetectedVocalClass::Sibilance);

    assert!(
        vowel_f1 >= 0.92,
        "expected vowel F1 >= 0.92, got {vowel_f1:.4}"
    );
    assert!(
        breath_f1 >= 0.92,
        "expected breath F1 >= 0.92, got {breath_f1:.4}"
    );
    assert!(
        sib_f1 >= 0.92,
        "expected sibilance F1 >= 0.92, got {sib_f1:.4}"
    );

    let instructions = analyzer.build_default_instructions(&segments, -12.0, -6.0, true);
    let mut processor = VocalCleanProcessor::new();
    processor.prepare(sample_rate, BLOCK_FRAMES);
    let mut output = vec![0.0_f32; signal.len()];
    processor.process_clean_offline(&signal, &instructions, &mut output);

    let vowel1_start = silence_len + breath_len + 1_024;
    let vowel1_end = silence_len + breath_len + vowel_len - 1_024;
    let in_vowel_db = rms_dbfs(&signal[vowel1_start..vowel1_end]);
    let out_vowel_db = rms_dbfs(&output[vowel1_start..vowel1_end]);
    assert!(
        (in_vowel_db - out_vowel_db).abs() <= 0.05,
        "expected vowel attenuation <= 0.05 dB, got {:.4} dB",
        (in_vowel_db - out_vowel_db).abs()
    );
}

#[test]
fn non_destructive_de_breath_and_split_band_de_ess_accuracy() {
    let sample_rate = 48_000_u32;
    let seg_len = 16_000_usize;
    let breath = synth_breath_pink(sample_rate, seg_len, 77, -28.0);
    let sibilance = synth_sibilance(sample_rate, seg_len, 88, -18.0);
    let vowel_body = synth_vowel(sample_rate, seg_len, 200.0, -14.0);

    let mut combined = Vec::with_capacity(seg_len * 3);
    combined.extend_from_slice(&breath);
    let sib_start = combined.len();
    combined.extend_from_slice(&sibilance);
    let mix_start = combined.len();
    for i in 0..seg_len {
        combined.push(vowel_body[i] + sibilance[i] * 0.5);
    }

    let instructions = [
        SegmentGainInstruction {
            start_frame: 0,
            end_frame: seg_len as u64,
            class: DetectedVocalClass::Breath,
            gain_linear: db_to_linear(-12.0),
            split_band_only: false,
        },
        SegmentGainInstruction {
            start_frame: sib_start as u64,
            end_frame: (sib_start + seg_len) as u64,
            class: DetectedVocalClass::Sibilance,
            gain_linear: db_to_linear(-6.0),
            split_band_only: true,
        },
        SegmentGainInstruction {
            start_frame: mix_start as u64,
            end_frame: (mix_start + seg_len) as u64,
            class: DetectedVocalClass::Sibilance,
            gain_linear: db_to_linear(-12.0),
            split_band_only: true,
        },
    ];

    let mut processor = VocalCleanProcessor::new();
    processor.prepare(sample_rate, BLOCK_FRAMES);
    let mut output = vec![0.0_f32; combined.len()];
    processor.process_clean_offline(&combined, &instructions, &mut output);

    let margin = 1_024_usize;
    let breath_in_db = rms_dbfs(&combined[margin..(seg_len - margin)]);
    let breath_out_db = rms_dbfs(&output[margin..(seg_len - margin)]);
    let breath_delta = breath_out_db - breath_in_db;
    assert!(
        (breath_delta - (-12.0)).abs() <= 0.5,
        "expected breath attenuation -12.0 +/- 0.5 dB, got {breath_delta:.3} dB"
    );

    let sib_in_db = rms_dbfs(&combined[(sib_start + margin)..(sib_start + seg_len - margin)]);
    let sib_out_db = rms_dbfs(&output[(sib_start + margin)..(sib_start + seg_len - margin)]);
    let sib_delta = sib_out_db - sib_in_db;
    assert!(
        (sib_delta - (-6.0)).abs() <= 0.5,
        "expected sibilance attenuation -6.0 +/- 0.5 dB, got {sib_delta:.3} dB"
    );

    let mix_in_db = rms_dbfs(&combined[(mix_start + margin)..(mix_start + seg_len - margin)]);
    let mix_out_db = rms_dbfs(&output[(mix_start + margin)..(mix_start + seg_len - margin)]);
    assert!(
        (mix_in_db - mix_out_db).abs() < 3.0,
        "split-band de-ess should preserve low-frequency vowel body"
    );

    let mut dc_input = vec![0.5_f32; 4_800];
    let dc_inst = [SegmentGainInstruction {
        start_frame: 1_200,
        end_frame: 3_600,
        class: DetectedVocalClass::Breath,
        gain_linear: db_to_linear(-12.0),
        split_band_only: false,
    }];
    let mut dc_out = vec![0.0_f32; dc_input.len()];
    processor.process_clean_offline(&dc_input, &dc_inst, &mut dc_out);
    let mut max_step = 0.0_f32;
    for i in 1..dc_out.len() {
        let step = (dc_out[i] - dc_out[i - 1]).abs();
        if step > max_step {
            max_step = step;
        }
    }
    assert!(
        max_step < 0.005,
        "8ms cosine ramp should avoid boundary impulse spikes, got max_step={max_step}"
    );
    dc_input.clear();
}

#[test]
fn equal_power_crossfade_constant_power_and_clickless_boundaries() {
    let sample_rate = 48_000_u32;
    let total_len = 8_000_usize;
    let fade_frames = crossfade_frames_for_ms(sample_rate, 10.0);
    assert_eq!(fade_frames, 480);

    let mut max_power_err = 0.0_f64;
    for pos in 0..u64::from(fade_frames) {
        let w_out = equal_power_fade_out(pos, fade_frames);
        let w_in = equal_power_fade_in(pos, fade_frames);
        let power = w_out * w_out + w_in * w_in;
        let err = (power - 1.0).abs();
        if err > max_power_err {
            max_power_err = err;
        }
    }
    assert!(
        max_power_err <= 1e-5,
        "expected equal-power error <= 1e-5, got {max_power_err}"
    );

    let freq = 440.0_f64;
    let sr = f64::from(sample_rate);
    let take_a: Vec<f32> = (0..total_len)
        .map(|n| (0.5 * (2.0 * PI * freq * (n as f64) / sr).sin()) as f32)
        .collect();
    let take_b = take_a.clone();
    let slices = build_symmetric_crossfade_slices(&[(0, 0, 4_000), (1, 4_000, 8_000)], fade_frames);
    assert_eq!(slices.len(), 2);

    let mut processor = VocalCleanProcessor::new();
    processor.prepare(sample_rate, BLOCK_FRAMES);
    let mut out = vec![0.0_f32; total_len];
    processor.render_comp_offline(&[&take_a, &take_b], &slices, &mut out);

    let xfade_start = slices[1].start_frame as usize;
    let xfade_end = slices[0].end_frame as usize;

    let left_boundary_jump = (out[xfade_start] - take_a[xfade_start]).abs();
    let right_boundary_jump = (out[xfade_end - 1] - take_b[xfade_end - 1]).abs();
    let threshold_linear = db_to_linear(-90.0);
    assert!(
        left_boundary_jump <= threshold_linear,
        "left boundary jump {left_boundary_jump} exceeded -90 dBFS ({threshold_linear})"
    );
    assert!(
        right_boundary_jump <= threshold_linear,
        "right boundary jump {right_boundary_jump} exceeded -90 dBFS ({threshold_linear})"
    );
}

#[test]
fn rt_zero_alloc_and_offline_consistency_under_1e_6() {
    let sample_rate = 48_000_u32;
    let num_blocks = 1_000_usize;
    let total_len = num_blocks * BLOCK_FRAMES;

    let mut input = Vec::with_capacity(total_len);
    let v = synth_vowel(sample_rate, 32_000, 190.0, -14.0);
    let b = synth_breath_pink(sample_rate, 32_000, 505, -28.0);
    let s = synth_sibilance(sample_rate, 32_000, 606, -18.0);
    let v2 = synth_vowel(sample_rate, 32_000, 210.0, -14.0);
    input.extend_from_slice(&v);
    input.extend_from_slice(&b);
    input.extend_from_slice(&s);
    input.extend_from_slice(&v2);
    assert_eq!(input.len(), total_len);

    let instructions = [
        SegmentGainInstruction {
            start_frame: 32_000,
            end_frame: 64_000,
            class: DetectedVocalClass::Breath,
            gain_linear: db_to_linear(-12.0),
            split_band_only: false,
        },
        SegmentGainInstruction {
            start_frame: 64_000,
            end_frame: 96_000,
            class: DetectedVocalClass::Sibilance,
            gain_linear: db_to_linear(-6.0),
            split_band_only: true,
        },
    ];

    let mut proc_offline = VocalCleanProcessor::new();
    proc_offline.prepare(sample_rate, BLOCK_FRAMES);
    let mut offline_clean = vec![0.0_f32; total_len];
    proc_offline.process_clean_offline(&input, &instructions, &mut offline_clean);

    let mut proc_rt = VocalCleanProcessor::new();
    proc_rt.prepare(sample_rate, BLOCK_FRAMES);
    let mut rt_clean = vec![0.0_f32; total_len];

    assert_no_alloc(|| {
        for block_idx in 0..num_blocks {
            let start = block_idx * BLOCK_FRAMES;
            let end = start + BLOCK_FRAMES;
            proc_rt.process_clean_block(
                &input[start..end],
                start as u64,
                &instructions,
                &mut rt_clean[start..end],
            );
        }
    });

    let mut max_clean_diff = 0.0_f32;
    for (&a, &b) in rt_clean.iter().zip(offline_clean.iter()) {
        assert!(a.is_finite() && b.is_finite());
        let diff = (a - b).abs();
        if diff > max_clean_diff {
            max_clean_diff = diff;
        }
    }
    assert!(
        max_clean_diff <= 1e-6,
        "expected clean RT vs offline diff <= 1e-6, got {max_clean_diff}"
    );

    let take_b: Vec<f32> = input.iter().map(|&x| x * 0.85).collect();
    let fade_frames = crossfade_frames_for_ms(sample_rate, 10.0);
    let slices = build_symmetric_crossfade_slices(
        &[
            (0, 0, 42_000),
            (1, 42_000, 84_000),
            (0, 84_000, total_len as u64),
        ],
        fade_frames,
    );
    let take_refs: [&[f32]; 2] = [&input, &take_b];

    let mut offline_comp = vec![0.0_f32; total_len];
    proc_offline.render_comp_offline(&take_refs, &slices, &mut offline_comp);

    let mut rt_comp = vec![0.0_f32; total_len];
    assert_no_alloc(|| {
        for block_idx in 0..num_blocks {
            let start = block_idx * BLOCK_FRAMES;
            let end = start + BLOCK_FRAMES;
            proc_rt.render_comp_block(&take_refs, &slices, start as u64, &mut rt_comp[start..end]);
        }
    });

    let mut max_comp_diff = 0.0_f32;
    for (&a, &b) in rt_comp.iter().zip(offline_comp.iter()) {
        assert!(a.is_finite() && b.is_finite());
        let diff = (a - b).abs();
        if diff > max_comp_diff {
            max_comp_diff = diff;
        }
    }
    assert!(
        max_comp_diff <= 1e-6,
        "expected comp RT vs offline diff <= 1e-6, got {max_comp_diff}"
    );
}

#[test]
fn dynamic_de_esser_attenuates_sibilance_zero_alloc_and_preserves_vowel() {
    let sample_rate = 48_000_u32;
    let len = BLOCK_FRAMES * 64;
    let sib = synth_sibilance(sample_rate, len, 909, -12.0);
    let vowel = synth_vowel(sample_rate, len, 180.0, -12.0);

    let mut de_esser = DynamicDeEsser::new(sample_rate, DynamicDeEsserConfig::default());
    let mut sib_out = vec![0.0_f32; len];
    assert_no_alloc(|| {
        for block_idx in 0..64 {
            let start = block_idx * BLOCK_FRAMES;
            let end = start + BLOCK_FRAMES;
            de_esser.process_block(&sib[start..end], &mut sib_out[start..end]);
        }
    });

    let sib_in_db = rms_dbfs(&sib[2_048..]);
    let sib_out_db = rms_dbfs(&sib_out[2_048..]);
    assert!(
        sib_in_db - sib_out_db >= 4.0,
        "expected dynamic de-esser to attenuate sibilance by >= 4 dB, got {:.2} dB",
        sib_in_db - sib_out_db
    );

    de_esser.reset();
    let mut vowel_out = vec![0.0_f32; len];
    assert_no_alloc(|| {
        for block_idx in 0..64 {
            let start = block_idx * BLOCK_FRAMES;
            let end = start + BLOCK_FRAMES;
            de_esser.process_block(&vowel[start..end], &mut vowel_out[start..end]);
        }
    });

    let vowel_in_db = rms_dbfs(&vowel[2_048..]);
    let vowel_out_db = rms_dbfs(&vowel_out[2_048..]);
    assert!(
        (vowel_in_db - vowel_out_db).abs() <= 0.1,
        "expected dynamic de-esser to preserve vowel within 0.1 dB, got {:.3} dB",
        (vowel_in_db - vowel_out_db).abs()
    );
}

#[test]
fn config_validation_and_nan_inf_sanitization() {
    assert!(VocalCleanAnalyzer::new(0, VocalCleanDetectConfig::default()).is_err());
    assert!(
        VocalCleanAnalyzer::new(
            48_000,
            VocalCleanDetectConfig {
                frame_size: 16,
                ..VocalCleanDetectConfig::default()
            }
        )
        .is_err()
    );
    assert!(
        VocalCleanAnalyzer::new(
            48_000,
            VocalCleanDetectConfig {
                hop_size: 0,
                ..VocalCleanDetectConfig::default()
            }
        )
        .is_err()
    );

    let mut processor = VocalCleanProcessor::new();
    processor.prepare(48_000, BLOCK_FRAMES);
    let dirty = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e-30_f32, 0.25];
    let mut out = [0.0_f32; 5];
    processor.process_clean_block(&dirty, 0, &[], &mut out);
    for &sample in &out {
        assert!(sample.is_finite());
    }
}
