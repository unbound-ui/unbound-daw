use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::{BLOCK_FRAMES, RenderSeed};

use super::{
    ArticulationModulatorParams, BendControlPoint, BendCurve, GuitarStrumArticulationEngine,
    MAX_PENDING_STRUM_EVENTS, MAX_STRUM_STRINGS, PickDirection, ScheduledStringTrigger, SlideMode,
    StrumHumanizeParams,
};

#[test]
fn rt_hot_path_zero_allocations() {
    let mut engine = GuitarStrumArticulationEngine::new(48_000.0, RenderSeed::new(676));
    engine.set_strum_params(StrumHumanizeParams {
        strum_spread_ms: 28.0,
        acceleration_curve: 1.25,
        timing_jitter_ms: 1.5,
        velocity_jitter: 0.08,
        pick_angle_brightness: 0.65,
        pick_direction: PickDirection::Downstroke,
    });
    engine.set_articulation_params(ArticulationModulatorParams {
        sympathetic_resonance_mix: 0.25,
        sympathetic_decay_seconds: 1.6,
        palm_mute_depth: 0.35,
        bend_semitones: 1.0,
        vibrato_depth_cents: 25.0,
        vibrato_rate_hz: 5.5,
        slide_glide_ms: 40.0,
    });

    let frets = [
        Some(0),
        Some(2),
        Some(2),
        Some(1),
        Some(0),
        Some(0),
        None,
        None,
    ];
    let mut triggers = [ScheduledStringTrigger::default(); MAX_PENDING_STRUM_EVENTS];
    let mut in_l = [0.0_f32; BLOCK_FRAMES];
    let mut in_r = [0.0_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    for i in 0..BLOCK_FRAMES {
        let s = (TAU * 220.0 * (i as f64) / 48_000.0).sin() as f32 * 0.3;
        in_l[i] = s;
        in_r[i] = s * 0.9;
    }

    let (scheduled, popped, telemetry) = assert_no_alloc(|| {
        let scheduled = engine.trigger_chord_strum(frets, 6, 0.85, PickDirection::Downstroke);
        engine.trigger_bend_curve(BendCurve::full_step_bend(), 180.0);
        engine.trigger_slide(0.0, 2.0, SlideMode::ContinuousGlissando);
        let mut total_popped = 0_usize;
        let mut last_tel = engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
        for _ in 0..16 {
            total_popped += engine.pop_block_triggers(BLOCK_FRAMES, &mut triggers);
            last_tel = engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
        }
        (scheduled, total_popped, last_tel)
    });

    assert_eq!(scheduled, 6);
    assert_eq!(popped, 6);
    assert!(telemetry.peak_level.is_finite());
}

#[test]
fn rt_block_vs_offline_exact_equivalence() {
    let total_frames = BLOCK_FRAMES * 32;
    let sr = 48_000.0_f32;
    let seed = RenderSeed::new(0x6760_1234);

    let strum_params = StrumHumanizeParams {
        strum_spread_ms: 30.0,
        acceleration_curve: 1.3,
        timing_jitter_ms: 1.2,
        velocity_jitter: 0.06,
        pick_angle_brightness: 0.6,
        pick_direction: PickDirection::Downstroke,
    };
    let art_params = ArticulationModulatorParams {
        sympathetic_resonance_mix: 0.28,
        sympathetic_decay_seconds: 1.5,
        palm_mute_depth: 0.45,
        bend_semitones: 1.5,
        vibrato_depth_cents: 20.0,
        vibrato_rate_hz: 6.0,
        slide_glide_ms: 50.0,
    };
    let frets = [
        Some(0),
        Some(2),
        Some(2),
        Some(1),
        Some(0),
        Some(0),
        None,
        None,
    ];

    let mut in_l = vec![0.0_f32; total_frames];
    let mut in_r = vec![0.0_f32; total_frames];
    for i in 0..total_frames {
        let t = (i as f64) / f64::from(sr);
        let env = (-t * 2.5).exp();
        in_l[i] =
            ((TAU * 110.0 * t).sin() * 0.4 + (TAU * 330.0 * t).sin() * 0.2) as f32 * env as f32;
        in_r[i] =
            ((TAU * 110.0 * t).sin() * 0.35 + (TAU * 440.0 * t).sin() * 0.2) as f32 * env as f32;
    }

    let mut offline_engine = GuitarStrumArticulationEngine::new(sr, seed);
    offline_engine.set_strum_params(strum_params);
    offline_engine.set_articulation_params(art_params);
    offline_engine.trigger_chord_strum(frets, 6, 0.9, PickDirection::Downstroke);
    let mut offline_triggers = [ScheduledStringTrigger::default(); MAX_PENDING_STRUM_EVENTS];
    let offline_trig_count = offline_engine.pop_block_triggers(total_frames, &mut offline_triggers);
    let mut off_l = vec![0.0_f32; total_frames];
    let mut off_r = vec![0.0_f32; total_frames];
    let _ = offline_engine.process_block(&in_l, &in_r, &mut off_l, &mut off_r);

    let mut rt_engine = GuitarStrumArticulationEngine::new(sr, seed);
    rt_engine.set_strum_params(strum_params);
    rt_engine.set_articulation_params(art_params);
    rt_engine.trigger_chord_strum(frets, 6, 0.9, PickDirection::Downstroke);
    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    let mut rt_triggers = Vec::new();
    let mut block_buf = [ScheduledStringTrigger::default(); MAX_PENDING_STRUM_EVENTS];

    for block_start in (0..total_frames).step_by(BLOCK_FRAMES) {
        let block_end = (block_start + BLOCK_FRAMES).min(total_frames);
        let len = block_end - block_start;
        let popped = rt_engine.pop_block_triggers(len, &mut block_buf);
        for item in block_buf.iter().take(popped) {
            let mut abs_item = *item;
            abs_item.sample_offset_in_block += block_start as u32;
            rt_triggers.push(abs_item);
        }
        let _ = rt_engine.process_block(
            &in_l[block_start..block_end],
            &in_r[block_start..block_end],
            &mut rt_l[block_start..block_end],
            &mut rt_r[block_start..block_end],
        );
    }

    assert_eq!(offline_trig_count, rt_triggers.len());
    for i in 0..offline_trig_count {
        assert_eq!(offline_triggers[i], rt_triggers[i]);
    }

    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        let dl = (off_l[i] - rt_l[i]).abs();
        let dr = (off_r[i] - rt_r[i]).abs();
        max_abs_diff = max_abs_diff.max(dl).max(dr);
    }
    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline max_abs_diff exceeded 1e-6: {max_abs_diff}"
    );
}

#[test]
fn strum_direction_ordering_span_and_humanization() {
    let sr = 48_000.0_f32;
    let spread_ms = 25.0_f32;
    let expected_span_samples = (f64::from(spread_ms) * 0.001 * f64::from(sr)).round() as i64;
    let frets = [
        Some(0),
        Some(2),
        Some(2),
        Some(1),
        Some(0),
        Some(0),
        None,
        None,
    ];

    let mut engine = GuitarStrumArticulationEngine::new(sr, RenderSeed::new(42));
    engine.set_strum_params(StrumHumanizeParams {
        strum_spread_ms: spread_ms,
        acceleration_curve: 1.0,
        timing_jitter_ms: 0.0,
        velocity_jitter: 0.0,
        pick_angle_brightness: 0.5,
        pick_direction: PickDirection::Downstroke,
    });

    let count = engine.trigger_chord_strum(frets, 6, 0.8, PickDirection::Downstroke);
    assert_eq!(count, 6);
    let mut out = [ScheduledStringTrigger::default(); 16];
    let popped = engine.pop_block_triggers(4096, &mut out);
    assert_eq!(popped, 6);

    for i in 0..6 {
        assert_eq!(out[i].string_index, i as u8);
        assert_eq!(out[i].pick_direction, PickDirection::Downstroke);
        if i > 0 {
            assert!(out[i].sample_offset_in_block > out[i - 1].sample_offset_in_block);
        }
    }
    let down_span =
        i64::from(out[5].sample_offset_in_block) - i64::from(out[0].sample_offset_in_block);
    assert!((down_span - expected_span_samples).abs() <= 1);

    let count_up = engine.trigger_chord_strum(frets, 6, 0.8, PickDirection::Upstroke);
    assert_eq!(count_up, 6);
    let popped_up = engine.pop_block_triggers(4096, &mut out);
    assert_eq!(popped_up, 6);
    for (i, item) in out.iter().enumerate().take(6) {
        assert_eq!(item.string_index, (5 - i) as u8);
        assert_eq!(item.pick_direction, PickDirection::Upstroke);
    }
    let up_span =
        i64::from(out[5].sample_offset_in_block) - i64::from(out[0].sample_offset_in_block);
    assert!((up_span - expected_span_samples).abs() <= 1);

    let _ = engine.trigger_chord_strum(frets, 6, 0.8, PickDirection::Alternate);
    let p1 = engine.pop_block_triggers(4096, &mut out);
    assert_eq!(p1, 6);
    assert_eq!(out[0].string_index, 0);
    assert_eq!(out[0].pick_direction, PickDirection::Downstroke);

    let _ = engine.trigger_chord_strum(frets, 6, 0.8, PickDirection::Alternate);
    let p2 = engine.pop_block_triggers(4096, &mut out);
    assert_eq!(p2, 6);
    assert_eq!(out[0].string_index, 5);
    assert_eq!(out[0].pick_direction, PickDirection::Upstroke);

    let _ = engine.trigger_chord_strum(frets, 6, 0.8, PickDirection::Fingerstyle);
    let pf = engine.pop_block_triggers(4096, &mut out);
    assert_eq!(pf, 6);
    assert_eq!(out[0].pick_direction, PickDirection::Fingerstyle);
}

#[test]
fn strum_acceleration_curve_and_capacity_limit() {
    let sr = 48_000.0_f32;
    let frets = [
        Some(0),
        Some(2),
        Some(2),
        Some(1),
        Some(0),
        Some(0),
        None,
        None,
    ];
    let mut out_fast = [ScheduledStringTrigger::default(); 16];
    let mut out_slow = [ScheduledStringTrigger::default(); 16];

    let mut eng_fast = GuitarStrumArticulationEngine::new(sr, RenderSeed::new(7));
    eng_fast.set_strum_params(StrumHumanizeParams {
        strum_spread_ms: 40.0,
        acceleration_curve: 0.5,
        timing_jitter_ms: 0.0,
        velocity_jitter: 0.0,
        pick_angle_brightness: 0.5,
        pick_direction: PickDirection::Downstroke,
    });
    eng_fast.trigger_chord_strum(frets, 6, 0.8, PickDirection::Downstroke);
    eng_fast.pop_block_triggers(8192, &mut out_fast);

    let mut eng_slow = GuitarStrumArticulationEngine::new(sr, RenderSeed::new(7));
    eng_slow.set_strum_params(StrumHumanizeParams {
        strum_spread_ms: 40.0,
        acceleration_curve: 2.0,
        timing_jitter_ms: 0.0,
        velocity_jitter: 0.0,
        pick_angle_brightness: 0.5,
        pick_direction: PickDirection::Downstroke,
    });
    eng_slow.trigger_chord_strum(frets, 6, 0.8, PickDirection::Downstroke);
    eng_slow.pop_block_triggers(8192, &mut out_slow);

    assert!(out_fast[2].sample_offset_in_block > out_slow[2].sample_offset_in_block);

    let mut cap_engine = GuitarStrumArticulationEngine::new(sr, RenderSeed::new(9));
    let mut total_scheduled = 0_usize;
    for _ in 0..20 {
        total_scheduled += cap_engine.trigger_chord_strum(frets, 6, 0.8, PickDirection::Downstroke);
    }
    assert_eq!(total_scheduled, MAX_PENDING_STRUM_EVENTS);
}

#[test]
fn palm_mute_4khz_attenuation_at_least_12db() {
    let sr = 48_000.0_f32;
    let total_frames = 4096_usize;
    let probe_freq_hz = 4_500.0_f64;

    let mut in_l = vec![0.0_f32; total_frames];
    let mut in_r = vec![0.0_f32; total_frames];
    for i in 0..total_frames {
        let s = (TAU * probe_freq_hz * (i as f64) / f64::from(sr)).sin() as f32 * 0.5;
        in_l[i] = s;
        in_r[i] = s;
    }

    let mut open_engine = GuitarStrumArticulationEngine::new(sr, RenderSeed::new(100));
    open_engine.set_articulation_params(ArticulationModulatorParams {
        sympathetic_resonance_mix: 0.0,
        palm_mute_depth: 0.0,
        ..ArticulationModulatorParams::default()
    });
    let mut open_l = vec![0.0_f32; total_frames];
    let mut open_r = vec![0.0_f32; total_frames];
    let _ = open_engine.process_block(&in_l, &in_r, &mut open_l, &mut open_r);

    let mut muted_engine = GuitarStrumArticulationEngine::new(sr, RenderSeed::new(100));
    muted_engine.set_articulation_params(ArticulationModulatorParams {
        sympathetic_resonance_mix: 0.0,
        palm_mute_depth: 1.0,
        ..ArticulationModulatorParams::default()
    });
    let mut muted_l = vec![0.0_f32; total_frames];
    let mut muted_r = vec![0.0_f32; total_frames];
    let tel = muted_engine.process_block(&in_l, &in_r, &mut muted_l, &mut muted_r);

    let settle = 2048_usize;
    let open_energy: f64 = open_l[settle..]
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum::<f64>()
        / ((total_frames - settle) as f64);
    let muted_energy: f64 = muted_l[settle..]
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum::<f64>()
        / ((total_frames - settle) as f64);

    let attenuation_db = 10.0 * (open_energy / muted_energy.max(1e-18)).log10();
    assert!(
        attenuation_db >= 12.0,
        "expected >= 12 dB attenuation above 4 kHz, got {attenuation_db:.2} dB"
    );
    assert!(
        tel.palm_mute_attenuation_db >= 12.0,
        "expected telemetry attenuation >= 12 dB, got {:.2} dB",
        tel.palm_mute_attenuation_db
    );
}

#[test]
fn sympathetic_resonance_peak_and_no_divergence() {
    let sr = 48_000.0_f32;
    let burst_frames = 4800_usize;
    let tail_frames = 4800_usize;
    let total_frames = burst_frames + tail_frames;

    let measure_tail_energy = |freq_hz: f64| -> f64 {
        let mut engine = GuitarStrumArticulationEngine::new(sr, RenderSeed::new(303));
        engine.set_open_string_frequencies(
            8,
            [
                65.406_39, 82.406_89, 110.0, 146.832_38, 195.997_72, 246.941_65, 329.627_56, 440.0,
            ],
        );
        engine.set_articulation_params(ArticulationModulatorParams {
            sympathetic_resonance_mix: 0.75,
            sympathetic_decay_seconds: 1.5,
            palm_mute_depth: 0.0,
            ..ArticulationModulatorParams::default()
        });

        let mut in_l = vec![0.0_f32; total_frames];
        let mut in_r = vec![0.0_f32; total_frames];
        for i in 0..burst_frames {
            let s = (TAU * freq_hz * (i as f64) / f64::from(sr)).sin() as f32 * 0.4;
            in_l[i] = s;
            in_r[i] = s;
        }
        let mut out_l = vec![0.0_f32; total_frames];
        let mut out_r = vec![0.0_f32; total_frames];
        let _ = engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);

        let mut peak_tail = 0.0_f32;
        let mut energy = 0.0_f64;
        for i in burst_frames..total_frames {
            assert!(out_l[i].is_finite());
            assert!(out_r[i].is_finite());
            peak_tail = peak_tail.max(out_l[i].abs()).max(out_r[i].abs());
            energy += f64::from(out_l[i]) * f64::from(out_l[i]);
        }
        assert!(peak_tail < 2.0, "resonator diverged: peak {peak_tail}");
        energy / (tail_frames as f64)
    };

    let resonant_energy = measure_tail_energy(110.0);
    let off_resonant_energy = measure_tail_energy(121.0);
    assert!(
        resonant_energy > off_resonant_energy * 2.5,
        "expected strong resonant peak at 110 Hz ({resonant_energy}) vs 121.0 Hz ({off_resonant_energy})"
    );
}

#[test]
fn pitch_curve_hermite_slide_and_vibrato() {
    let bend = BendCurve::full_step_bend();
    assert!((bend.evaluate(0.0) - 0.0).abs() < 1e-5);
    assert!((bend.evaluate(0.35) - 2.0).abs() < 1e-5);
    assert!((bend.evaluate(1.0) - 2.0).abs() < 1e-5);
    let mut prev = -0.1_f32;
    for step in 0..=100 {
        let t = (step as f32) / 100.0;
        let v = bend.evaluate(t);
        assert!(v >= prev - 1e-5 && v <= 2.0 + 1e-5);
        prev = v;
    }

    let pre_release = BendCurve::pre_bend_release(2.0);
    assert!(pre_release.is_pre_bend());
    assert!((pre_release.evaluate(0.0) - 2.0).abs() < 1e-5);
    assert!((pre_release.evaluate(1.0) - 0.0).abs() < 1e-5);

    let custom = BendCurve::from_points(
        &[
            BendControlPoint {
                normalized_time: 0.0,
                semitone_offset: 0.0,
            },
            BendControlPoint {
                normalized_time: 0.5,
                semitone_offset: 1.0,
            },
            BendControlPoint {
                normalized_time: 1.0,
                semitone_offset: 0.0,
            },
        ],
        false,
    );
    assert!((custom.evaluate(0.5) - 1.0).abs() < 1e-5);

    let mut engine = GuitarStrumArticulationEngine::new(48_000.0, RenderSeed::new(88));
    engine.set_articulation_params(ArticulationModulatorParams {
        sympathetic_resonance_mix: 0.0,
        vibrato_depth_cents: 50.0,
        vibrato_rate_hz: 5.0,
        slide_glide_ms: 20.0,
        ..ArticulationModulatorParams::default()
    });
    engine.trigger_slide(0.0, 3.0, SlideMode::LegatoStep);

    let in_buf = [0.1_f32; 256];
    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];
    let mut last_tel = engine.process_block(&in_buf, &in_buf, &mut out_l, &mut out_r);
    for _ in 0..12 {
        last_tel = engine.process_block(&in_buf, &in_buf, &mut out_l, &mut out_r);
    }
    assert!(last_tel.current_bend_semitones > 2.2 && last_tel.current_bend_semitones < 3.8);
}

#[test]
fn nan_inf_and_denormal_immunity() {
    let mut engine = GuitarStrumArticulationEngine::new(f32::NAN, RenderSeed::new(999));
    engine.set_sample_rate(f32::INFINITY);
    engine.set_open_string_frequencies(MAX_STRUM_STRINGS as u8, [f32::NAN; MAX_STRUM_STRINGS]);
    engine.set_strum_params(StrumHumanizeParams {
        strum_spread_ms: f32::NAN,
        acceleration_curve: f32::INFINITY,
        timing_jitter_ms: f32::NEG_INFINITY,
        velocity_jitter: f32::NAN,
        pick_angle_brightness: f32::INFINITY,
        pick_direction: PickDirection::Downstroke,
    });
    engine.set_articulation_params(ArticulationModulatorParams {
        sympathetic_resonance_mix: f32::NAN,
        sympathetic_decay_seconds: f32::INFINITY,
        palm_mute_depth: f32::NAN,
        bend_semitones: f32::INFINITY,
        vibrato_depth_cents: f32::NAN,
        vibrato_rate_hz: f32::NEG_INFINITY,
        slide_glide_ms: f32::NAN,
    });

    let poison_l = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-42_f32,
        -1.0e-42_f32,
        0.25,
    ];
    let poison_r = [
        f32::NEG_INFINITY,
        f32::NAN,
        1.0e-40_f32,
        f32::INFINITY,
        0.0,
        -0.25,
    ];
    let mut out_l = [0.0_f32; 6];
    let mut out_r = [0.0_f32; 6];

    let tel = engine.process_block(&poison_l, &poison_r, &mut out_l, &mut out_r);
    assert!(tel.current_bend_semitones.is_finite());
    assert!(tel.sympathetic_energy.is_finite());
    assert!(tel.palm_mute_attenuation_db.is_finite());
    assert!(tel.peak_level.is_finite());

    for i in 0..6 {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
        assert!(out_l[i] == 0.0 || out_l[i].abs() >= 1e-18);
        assert!(out_r[i] == 0.0 || out_r[i].abs() >= 1e-18);
    }

    engine.reset();
    let mut triggers = [ScheduledStringTrigger::default(); 8];
    let popped = engine.pop_block_triggers(128, &mut triggers);
    assert_eq!(popped, 0);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/guitar_strum_articulation_dsp");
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
                    "forbidden token {forbidden} found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    for expected in [
        "mod.rs",
        "strum_scheduler.rs",
        "sympathetic_resonance.rs",
        "pitch_curve.rs",
        "palm_mute_damping.rs",
        "tests.rs",
    ] {
        assert!(checked_files.contains(expected), "missing {expected}");
    }
}
