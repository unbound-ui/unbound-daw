use std::collections::BTreeSet;
use std::f32::consts::TAU;
use std::fs;
use std::path::PathBuf;

use assert_no_alloc::assert_no_alloc;

use super::{
    DspEpnoModel, DspPickupSwitch, DspTremoloMode, EPNO_DSP_HARMONIC_BINS, EPNO_DSP_MAX_VOICES,
    ElectricPianoDspEngine, ElectricPianoMeterSnapshot, ElectricPianoRtParams,
};

const SAMPLE_RATE: f32 = 48_000.0;
const BLOCK_SIZE: usize = 256;

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0_f32, |acc, &s| acc.max(s.abs()))
}

fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b.iter())
        .fold(0.0_f32, |acc, (&x, &y)| acc.max((x - y).abs()))
}

fn dft_spectral_metrics(samples: &[f32], sample_rate: f32) -> (f32, f32) {
    let n = samples.len().min(2_048);
    if n < 64 || sample_rate <= 0.0 {
        return (0.0, 0.0);
    }
    let slice = &samples[..n];
    let n_f = n as f32;
    let max_bin = (n / 2).min(((6_000.0 * n_f) / sample_rate) as usize);
    let mut weighted_sum = 0.0_f32;
    let mut power_sum = 0.0_f32;
    let mut low_power = 0.0_f32;
    let mut high_power = 0.0_f32;

    for bin in 2..=max_bin {
        let freq = (bin as f32) * sample_rate / n_f;
        let step = TAU * (bin as f32) / n_f;
        let mut re = 0.0_f32;
        let mut im = 0.0_f32;
        for (i, &s) in slice.iter().enumerate() {
            let w = 0.5 * (1.0 - (TAU * (i as f32) / (n_f - 1.0)).cos());
            let angle = step * (i as f32);
            re += s * w * angle.cos();
            im -= s * w * angle.sin();
        }
        let p = re * re + im * im;
        weighted_sum += freq * p;
        power_sum += p;
        if freq < 600.0 {
            low_power += p;
        } else {
            high_power += p;
        }
    }

    let centroid = if power_sum > 1e-12 {
        weighted_sum / power_sum
    } else {
        0.0
    };
    let ratio = high_power / (low_power + 1e-12);
    (centroid, ratio)
}

fn render_note_stereo(
    params: ElectricPianoRtParams,
    midi_note: u8,
    velocity: f32,
    frames: usize,
) -> (Vec<f32>, Vec<f32>) {
    let mut engine = ElectricPianoDspEngine::new(SAMPLE_RATE);
    engine.set_params(params);
    engine.note_on(midi_note, velocity);
    let mut left = vec![0.0_f32; frames];
    let mut right = vec![0.0_f32; frames];
    let mut offset = 0_usize;
    while offset < frames {
        let end = (offset + BLOCK_SIZE).min(frames);
        engine.process_block(&mut left[offset..end], &mut right[offset..end]);
        offset = end;
    }
    (left, right)
}

fn assert_samples_clean(samples: &[f32]) {
    for &s in samples {
        assert!(s.is_finite());
        assert!(!s.is_subnormal());
    }
}

fn assert_meter_clean(meter: &ElectricPianoMeterSnapshot) {
    assert!(meter.tine_displacement.is_finite());
    assert!(!meter.tine_displacement.is_subnormal());
    assert!(meter.tremolo_phase_rad.is_finite());
    assert!(!meter.tremolo_phase_rad.is_subnormal());
    assert!(meter.bark_intensity.is_finite());
    assert!(!meter.bark_intensity.is_subnormal());
    assert!(meter.output_peak_l.is_finite());
    assert!(!meter.output_peak_l.is_subnormal());
    assert!(meter.output_peak_r.is_finite());
    assert!(!meter.output_peak_r.is_subnormal());
    assert_eq!(meter.harmonic_levels.len(), EPNO_DSP_HARMONIC_BINS);
    for &bin in &meter.harmonic_levels {
        assert!(bin.is_finite());
        assert!(!bin.is_subnormal());
    }
}

#[test]
fn note_on_produces_clean_nonzero_signal_and_decays_smoothly() {
    let params = ElectricPianoRtParams::default();
    let total_frames = (SAMPLE_RATE as usize) * 2;
    let (left, right) = render_note_stereo(params, 60, 0.75, total_frames);

    assert_samples_clean(&left);
    assert_samples_clean(&right);

    let early_end = (SAMPLE_RATE as usize) / 4;
    let late_start = (SAMPLE_RATE as usize) * 3 / 2;

    let early_rms = rms(&left[..early_end]);
    let late_rms = rms(&left[late_start..]);
    let overall_peak = peak(&left).max(peak(&right));

    assert!(early_rms > 1e-4);
    assert!(overall_peak > 1e-3 && overall_peak <= 4.0);
    assert!(late_rms < early_rms);
}

#[test]
fn all_four_models_produce_distinct_spectral_profiles() {
    let models = [
        DspEpnoModel::Stage1973Tine,
        DspEpnoModel::MarkI1978Bark,
        DspEpnoModel::Reed200AClassic,
        DspEpnoModel::ClavinetD6Funk,
    ];
    let frames = 16_384_usize;
    let mut profiles = [(0.0_f32, 0.0_f32); 4];

    for (idx, &model) in models.iter().enumerate() {
        let params = ElectricPianoRtParams {
            model,
            ..ElectricPianoRtParams::default()
        };
        let (left, _) = render_note_stereo(params, 57, 0.85, frames);
        assert_samples_clean(&left);
        let (centroid, ratio) = dft_spectral_metrics(&left[256..], SAMPLE_RATE);
        assert!(centroid > 50.0);
        profiles[idx] = (centroid, ratio);
    }

    for i in 0..profiles.len() {
        for j in (i + 1)..profiles.len() {
            let centroid_diff = (profiles[i].0 - profiles[j].0).abs();
            let ratio_diff = (profiles[i].1 - profiles[j].1).abs();
            assert!(
                centroid_diff > 15.0 || ratio_diff > 0.02,
                "models {i} and {j} too close: {:?} vs {:?}",
                profiles[i],
                profiles[j]
            );
        }
    }
}

#[test]
fn high_velocity_generates_stronger_bark_intensity_than_soft() {
    let mut soft_engine = ElectricPianoDspEngine::new(SAMPLE_RATE);
    let mut hard_engine = ElectricPianoDspEngine::new(SAMPLE_RATE);
    let params = ElectricPianoRtParams {
        model: DspEpnoModel::MarkI1978Bark,
        ..ElectricPianoRtParams::default()
    };

    soft_engine.set_params(params);
    hard_engine.set_params(params);

    soft_engine.note_on(48, 0.2);
    hard_engine.note_on(48, 0.98);

    let mut soft_l = vec![0.0_f32; 4_096];
    let mut soft_r = vec![0.0_f32; 4_096];
    let mut hard_l = vec![0.0_f32; 4_096];
    let mut hard_r = vec![0.0_f32; 4_096];

    soft_engine.process_block(&mut soft_l, &mut soft_r);
    hard_engine.process_block(&mut hard_l, &mut hard_r);

    let soft_meter = soft_engine.meter_snapshot();
    let hard_meter = hard_engine.meter_snapshot();

    assert_meter_clean(&soft_meter);
    assert_meter_clean(&hard_meter);
    assert!(hard_meter.bark_intensity > soft_meter.bark_intensity);
    assert!(rms(&hard_l) > rms(&soft_l));
}

#[test]
fn sustain_pedal_holds_voices_until_release() {
    let params = ElectricPianoRtParams::default();
    let mut engine_sustained = ElectricPianoDspEngine::new(SAMPLE_RATE);
    let mut engine_released = ElectricPianoDspEngine::new(SAMPLE_RATE);

    engine_sustained.set_params(params);
    engine_released.set_params(params);

    engine_sustained.set_sustain_pedal(true);
    engine_sustained.note_on(60, 0.8);
    engine_sustained.note_off(60);

    engine_released.set_sustain_pedal(false);
    engine_released.note_on(60, 0.8);
    engine_released.note_off(60);

    let frames = 24_000_usize;
    let mut sus_l = vec![0.0_f32; frames];
    let mut sus_r = vec![0.0_f32; frames];
    let mut rel_l = vec![0.0_f32; frames];
    let mut rel_r = vec![0.0_f32; frames];

    engine_sustained.process_block(&mut sus_l, &mut sus_r);
    engine_released.process_block(&mut rel_l, &mut rel_r);

    let tail_start = frames / 2;
    assert!(rms(&sus_l[tail_start..]) > rms(&rel_l[tail_start..]) * 1.5);
    assert!(engine_sustained.meter_snapshot().active_voices >= 1);

    engine_sustained.set_sustain_pedal(false);
    let mut after_l = vec![0.0_f32; frames];
    let mut after_r = vec![0.0_f32; frames];
    engine_sustained.process_block(&mut after_l, &mut after_r);
    assert!(rms(&after_l[tail_start..]) < rms(&sus_l[tail_start..]));
}

#[test]
fn damper_noise_adds_release_transient_when_enabled() {
    let quiet_params = ElectricPianoRtParams {
        damper_noise_level: 0.0,
        ..ElectricPianoRtParams::default()
    };
    let loud_params = ElectricPianoRtParams {
        damper_noise_level: 0.9,
        ..ElectricPianoRtParams::default()
    };

    let mut quiet_engine = ElectricPianoDspEngine::new(SAMPLE_RATE);
    let mut loud_engine = ElectricPianoDspEngine::new(SAMPLE_RATE);
    quiet_engine.set_params(quiet_params);
    loud_engine.set_params(loud_params);

    quiet_engine.note_on(64, 0.8);
    loud_engine.note_on(64, 0.8);

    let hold_frames = 4_096_usize;
    let mut hold_l = vec![0.0_f32; hold_frames];
    let mut hold_r = vec![0.0_f32; hold_frames];
    quiet_engine.process_block(&mut hold_l, &mut hold_r);
    loud_engine.process_block(&mut hold_l, &mut hold_r);

    quiet_engine.note_off(64);
    loud_engine.note_off(64);

    let rel_frames = 2_048_usize;
    let mut quiet_l = vec![0.0_f32; rel_frames];
    let mut quiet_r = vec![0.0_f32; rel_frames];
    let mut loud_l = vec![0.0_f32; rel_frames];
    let mut loud_r = vec![0.0_f32; rel_frames];

    quiet_engine.process_block(&mut quiet_l, &mut quiet_r);
    loud_engine.process_block(&mut loud_l, &mut loud_r);

    assert_samples_clean(&quiet_l);
    assert_samples_clean(&loud_l);
    assert!(max_abs_diff(&quiet_l, &loud_l) > 1e-4);
}

#[test]
fn stereo_autopan_and_harmonic_tremolo_modulate_lr_energy() {
    let modes = [
        DspTremoloMode::StereoAutoPan,
        DspTremoloMode::HarmonicTremolo,
    ];

    for mode in modes {
        let params = ElectricPianoRtParams {
            tremolo_mode: mode,
            tremolo_rate_hz: 4.0,
            tremolo_depth: 0.9,
            ..ElectricPianoRtParams::default()
        };

        let frames = (SAMPLE_RATE as usize) / 2;
        let (left, right) = render_note_stereo(params, 60, 0.8, frames);
        assert_samples_clean(&left);
        assert_samples_clean(&right);

        let window = (SAMPLE_RATE as usize) / 16;
        let mut saw_left_louder = false;
        let mut saw_right_louder = false;
        let mut min_balance = f32::MAX;
        let mut max_balance = f32::MIN;

        let mut start = 0_usize;
        while start + window <= frames {
            let l_rms = rms(&left[start..start + window]);
            let r_rms = rms(&right[start..start + window]);
            let total = l_rms + r_rms + 1e-12;
            let balance = (l_rms - r_rms) / total;
            min_balance = min_balance.min(balance);
            max_balance = max_balance.max(balance);
            if balance > 0.05 {
                saw_left_louder = true;
            }
            if balance < -0.05 {
                saw_right_louder = true;
            }
            start += window;
        }

        assert!(max_balance - min_balance > 0.15);
        assert!(saw_left_louder || saw_right_louder);
    }
}

#[test]
fn zero_heap_allocations_in_process_block() {
    let mut engine = ElectricPianoDspEngine::new(SAMPLE_RATE);
    let params = ElectricPianoRtParams::default();
    let mut left = [0.0_f32; BLOCK_SIZE];
    let mut right = [0.0_f32; BLOCK_SIZE];

    let max_voices = EPNO_DSP_MAX_VOICES as u8;
    assert_no_alloc(|| {
        engine.set_params(params);
        engine.note_on(60, 0.8);
        engine.process_block(&mut left, &mut right);
        engine.set_sustain_pedal(true);
        engine.note_off(60);
        engine.process_block(&mut left, &mut right);
        engine.set_sustain_pedal(false);
        engine.process_block(&mut left, &mut right);
        let meter = engine.meter_snapshot();
        assert!(meter.active_voices <= max_voices);
    });
}

#[test]
fn rt_block_and_offline_render_match_within_1e_6() {
    let params = ElectricPianoRtParams {
        tremolo_mode: DspTremoloMode::HarmonicTremolo,
        tremolo_depth: 0.65,
        drive_db: 9.0,
        ..ElectricPianoRtParams::default()
    };
    let chunks = [128_usize, 256, 64, 17, 128, 256, 64, 17, 300, 1];
    let total_frames: usize = chunks.iter().sum();

    let mut rt_engine = ElectricPianoDspEngine::new(SAMPLE_RATE);
    rt_engine.set_params(params);
    rt_engine.note_on(60, 0.82);

    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    let mut offset = 0_usize;
    for &chunk in &chunks {
        rt_engine.process_block(
            &mut rt_l[offset..offset + chunk],
            &mut rt_r[offset..offset + chunk],
        );
        offset += chunk;
    }

    let mut offline_engine = ElectricPianoDspEngine::new(SAMPLE_RATE);
    offline_engine.set_params(params);
    offline_engine.note_on(60, 0.82);
    let mut off_l = vec![0.0_f32; total_frames];
    let mut off_r = vec![0.0_f32; total_frames];
    offline_engine.render_offline(total_frames, &mut off_l, &mut off_r);

    assert!(max_abs_diff(&rt_l, &off_l) <= 1e-6);
    assert!(max_abs_diff(&rt_r, &off_r) <= 1e-6);
}

#[test]
fn nan_inf_and_extreme_params_produce_finite_denormal_free_output() {
    let bad_values = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0e6, 1.0e6];

    for &bad in &bad_values {
        let mut engine = ElectricPianoDspEngine::new(bad);
        let params = ElectricPianoRtParams {
            model: DspEpnoModel::ClavinetD6Funk,
            horizontal_offset: bad,
            vertical_distance: bad,
            pickup_bias: bad,
            switch_mode: DspPickupSwitch::BrightBoost,
            hammer_hardness: bad,
            bell_mix: bad,
            damper_noise_level: bad,
            mechanical_click: bad,
            velocity_curve: bad,
            key_release_decay_ms: bad,
            drive_db: bad,
            bass_db: bad,
            treble_db: bad,
            tremolo_mode: DspTremoloMode::HarmonicTremolo,
            tremolo_rate_hz: bad,
            tremolo_depth: bad,
            stereo_spread: bad,
            decay_scale: bad,
            stereo_width: bad,
            tuning_cents: bad,
            output_trim_db: bad,
        };

        engine.set_params(params);
        engine.note_on(60, bad);
        engine.note_on(64, 0.9);
        engine.note_on(127, bad);

        let mut left = [0.0_f32; BLOCK_SIZE];
        let mut right = [0.0_f32; BLOCK_SIZE];
        engine.process_block(&mut left, &mut right);

        assert_samples_clean(&left);
        assert_samples_clean(&right);
        assert_meter_clean(&engine.meter_snapshot());
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("electric_piano_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    let forbidden_all = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let forbidden_prod = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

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
        for token in &forbidden_all {
            assert!(
                !content.contains(token),
                "forbidden token {token} found in {name}"
            );
        }
        if name != "tests.rs" {
            for token in &forbidden_prod {
                assert!(
                    !content.contains(token),
                    "forbidden prod token {token} found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    for expected in [
        "mod.rs",
        "tine_voice.rs",
        "pickup_stage.rs",
        "preamp_tremolo.rs",
        "engine.rs",
        "tests.rs",
    ] {
        assert!(checked_files.contains(expected), "missing {expected}");
    }
}

#[test]
fn polyphony_32_voice_stealing_stays_bounded() {
    let mut engine = ElectricPianoDspEngine::new(SAMPLE_RATE);
    engine.set_params(ElectricPianoRtParams::default());

    for idx in 0_u8..40 {
        engine.note_on(36 + idx, 0.7);
    }

    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];
    engine.process_block(&mut left, &mut right);

    let meter = engine.meter_snapshot();
    assert!(meter.active_voices <= EPNO_DSP_MAX_VOICES as u8);
    assert_samples_clean(&left);
    assert_samples_clean(&right);
    assert!(peak(&left).max(peak(&right)) <= 8.0);
    assert_meter_clean(&meter);
}

#[test]
fn pickup_switch_modes_alter_frequency_response() {
    let base_params = ElectricPianoRtParams {
        switch_mode: DspPickupSwitch::FullPass,
        ..ElectricPianoRtParams::default()
    };
    let frames = 8_192_usize;
    let (base_l, _) = render_note_stereo(base_params, 60, 0.85, frames);

    let alt_switches = [
        DspPickupSwitch::LowCut,
        DspPickupSwitch::MidScoop,
        DspPickupSwitch::BrightBoost,
    ];

    for switch in alt_switches {
        let params = ElectricPianoRtParams {
            switch_mode: switch,
            ..ElectricPianoRtParams::default()
        };
        let (alt_l, _) = render_note_stereo(params, 60, 0.85, frames);
        assert_samples_clean(&alt_l);
        assert!(max_abs_diff(&base_l, &alt_l) > 1e-4);
    }
}

#[test]
fn reset_restores_identical_deterministic_output() {
    let mut engine = ElectricPianoDspEngine::new(SAMPLE_RATE);
    let params = ElectricPianoRtParams::default();
    engine.set_params(params);

    let mut first_l = vec![0.0_f32; 2_048];
    let mut first_r = vec![0.0_f32; 2_048];
    engine.note_on(60, 0.8);
    engine.process_block(&mut first_l, &mut first_r);

    engine.reset();
    engine.set_params(params);

    let mut second_l = vec![0.0_f32; 2_048];
    let mut second_r = vec![0.0_f32; 2_048];
    engine.note_on(60, 0.8);
    engine.process_block(&mut second_l, &mut second_r);

    assert!(max_abs_diff(&first_l, &second_l) <= 1e-7);
    assert!(max_abs_diff(&first_r, &second_r) <= 1e-7);
}
