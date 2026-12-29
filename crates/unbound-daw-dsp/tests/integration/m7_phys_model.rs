use std::collections::{BTreeMap, BTreeSet};

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, ParamKey, ParamValue};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::nodes::phys_model::{
    NODE_KIND_SYNTH_PHYS_MODEL, PHYS_MODEL_MAX_VOICES, PhysModelFamily, SynthPhysModel,
    SynthPhysModelParams, build_synth_phys_model_descriptor,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, NodeCategory, NoteSource, PORT_AUDIO_OUT, PORT_MIDI_IN, RenderSeed,
    analyze_stereo_slices_detailed, param_key_hash,
};

const ALL_FAMILIES: [PhysModelFamily; 6] = [
    PhysModelFamily::AcousticPiano,
    PhysModelFamily::ElectricPiano,
    PhysModelFamily::BowedString,
    PhysModelFamily::PluckedString,
    PhysModelFamily::Woodwind,
    PhysModelFamily::Brass,
];

fn render_full_blocks(synth: &mut SynthPhysModel, total_blocks: usize) -> (Vec<f32>, Vec<f32>) {
    let total_frames = total_blocks * BLOCK_FRAMES;
    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    for _ in 0..total_blocks {
        synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        for i in 0..BLOCK_FRAMES {
            left.push(out_l[i] as f32);
            right.push(out_r[i] as f32);
        }
    }
    (left, right)
}

#[test]
fn phys_model_descriptor_whitebox_metadata_and_groups() {
    let desc = build_synth_phys_model_descriptor().expect("descriptor");
    assert_eq!(desc.kind.as_str(), NODE_KIND_SYNTH_PHYS_MODEL);
    assert_eq!(desc.category, NodeCategory::Instrument);
    assert_eq!(desc.ports.len(), 2);
    assert_eq!(desc.ports[0].name.as_str(), PORT_MIDI_IN);
    assert_eq!(desc.ports[1].name.as_str(), PORT_AUDIO_OUT);

    let groups: BTreeSet<&str> = desc.params.iter().map(|p| p.group.as_str()).collect();
    for expected in ["乐器家族", "激发器", "共鸣体", "连续表达", "输出"] {
        assert!(groups.contains(expected), "missing group {expected}");
    }

    for required in [
        "model_family",
        "breath",
        "aftertouch",
        "expression",
        "bow_pressure",
        "damper_pedal",
        "hammer_hardness",
        "body_resonance",
        "sympathetic_resonance",
        "gain",
    ] {
        assert!(desc.param(required).is_some(), "missing param {required}");
    }

    let mut patch_params = BTreeMap::new();
    patch_params.insert(
        ParamKey::new("model_family").unwrap(),
        ParamValue::Enum(NonEmptyString::new("brass").unwrap()),
    );
    patch_params.insert(
        ParamKey::new("breath").unwrap(),
        ParamValue::Float(FiniteF64::new(0.88).unwrap()),
    );
    patch_params.insert(
        ParamKey::new("damper_pedal").unwrap(),
        ParamValue::Float(FiniteF64::new(0.75).unwrap()),
    );

    let mut synth =
        SynthPhysModel::from_patch_params(&patch_params, 48_000.0, RenderSeed::new(27201), 1);
    assert_eq!(synth.model_family(), PhysModelFamily::Brass);
    assert!((synth.params().breath - 0.88).abs() < 1e-9);
    assert!((synth.params().damper_pedal - 0.75).abs() < 1e-9);

    assert!(synth.set_float_param_by_hash(param_key_hash("breath"), 0.92));
    assert!(synth.set_float_param_by_hash(param_key_hash("aftertouch"), 0.65));
    assert!(synth.set_float_param_by_hash(param_key_hash("expression"), 0.9));
    assert!(synth.set_float_param_by_hash(param_key_hash("bow_pressure"), 0.7));
    assert!(synth.set_float_param_by_hash(param_key_hash("damper_pedal"), 1.0));
    assert!(synth.set_float_param_by_hash(param_key_hash("hammer_hardness"), 0.8));
    assert!(!synth.set_float_param_by_hash(param_key_hash("breath"), f64::NAN));
    assert!(!synth.set_float_param_by_hash(param_key_hash("breath"), f64::INFINITY));
    assert!(!synth.set_float_param_by_hash(param_key_hash("nonexistent_param"), 0.5));
}

#[test]
fn phys_model_realtime_zero_alloc_gate() {
    let sr_hz = 48_000.0;
    let mut synths: Vec<SynthPhysModel> = ALL_FAMILIES
        .iter()
        .enumerate()
        .map(|(idx, &family)| {
            let params = SynthPhysModelParams {
                model_family: family,
                ..SynthPhysModelParams::default()
            };
            SynthPhysModel::new(params, sr_hz, RenderSeed::new(27202), (idx as u64) + 1)
        })
        .collect();

    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    let h_breath = param_key_hash("breath");
    let h_aftertouch = param_key_hash("aftertouch");
    let h_expression = param_key_hash("expression");
    let h_bow = param_key_hash("bow_pressure");
    let h_pedal = param_key_hash("damper_pedal");
    let h_hammer = param_key_hash("hammer_hardness");

    assert_no_alloc(|| {
        for synth in &mut synths {
            for v in 0..(PHYS_MODEL_MAX_VOICES + 4) {
                let pitch = 48_u8 + ((v % 16) as u8);
                synth.note_on(pitch, 100, NoteSource::Live);
            }
            for blk in 0..24 {
                let t = (blk as f64) / 24.0;
                let _ = synth.set_float_param_by_hash(h_breath, 0.25 + 0.7 * t);
                let _ = synth.set_float_param_by_hash(h_aftertouch, t);
                let _ = synth.set_float_param_by_hash(h_expression, 0.4 + 0.6 * t);
                let _ = synth.set_float_param_by_hash(h_bow, 0.2 + 0.75 * t);
                let _ = synth.set_float_param_by_hash(h_pedal, if blk < 12 { 1.0 } else { 0.0 });
                let _ = synth.set_float_param_by_hash(h_hammer, 0.2 + 0.7 * t);
                synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
            }
            synth.release_sequence_notes();
            synth.all_notes_off();
            synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        }
    });
}

#[test]
fn phys_model_offline_vs_realtime_chunked_determinism_gate() {
    let sr_hz = 48_000.0;
    let splits: [(usize, usize); 4] = [(0, 17), (17, 53), (53, 99), (99, BLOCK_FRAMES)];
    let h_breath = param_key_hash("breath");
    let h_aftertouch = param_key_hash("aftertouch");
    let h_pedal = param_key_hash("damper_pedal");

    for (idx, &family) in ALL_FAMILIES.iter().enumerate() {
        let params = SynthPhysModelParams {
            model_family: family,
            body_resonance: 0.6,
            sympathetic_resonance: 0.4,
            ..SynthPhysModelParams::default()
        };
        let seed = RenderSeed::new(27203 + idx as u64);
        let mut offline = SynthPhysModel::new(params, sr_hz, seed, 99);
        let mut realtime = SynthPhysModel::new(params, sr_hz, seed, 99);

        for &pitch in &[48_u8, 60, 64, 67] {
            offline.note_on(pitch, 108, NoteSource::Sequence);
            realtime.note_on(pitch, 108, NoteSource::Sequence);
        }

        let mut max_abs_diff = 0.0_f64;
        let mut off_l = [0.0_f64; BLOCK_FRAMES];
        let mut off_r = [0.0_f64; BLOCK_FRAMES];
        let mut rt_l = [0.0_f64; BLOCK_FRAMES];
        let mut rt_r = [0.0_f64; BLOCK_FRAMES];

        for blk in 0..80 {
            if blk == 25 {
                offline.set_float_param_by_hash(h_breath, 0.92);
                realtime.set_float_param_by_hash(h_breath, 0.92);
                offline.set_float_param_by_hash(h_aftertouch, 0.65);
                realtime.set_float_param_by_hash(h_aftertouch, 0.65);
                offline.set_float_param_by_hash(h_pedal, 0.9);
                realtime.set_float_param_by_hash(h_pedal, 0.9);
            }
            if blk == 50 {
                offline.note_off(60, NoteSource::Sequence);
                realtime.note_off(60, NoteSource::Sequence);
            }

            offline.render_range(&mut off_l, &mut off_r, 0, BLOCK_FRAMES);
            for &(s, e) in &splits {
                realtime.render_range(&mut rt_l, &mut rt_r, s, e);
            }

            for i in 0..BLOCK_FRAMES {
                let dl = (off_l[i] - rt_l[i]).abs();
                let dr = (off_r[i] - rt_r[i]).abs();
                max_abs_diff = max_abs_diff.max(dl).max(dr);
            }
        }
        assert_eq!(
            max_abs_diff, 0.0,
            "family {:?} diverged between offline and chunked paths: {max_abs_diff}",
            family
        );
    }
}

#[test]
fn phys_model_piano_hammer_velocity_spectral_centroid_and_damper_pedal() {
    let sr = SampleRate::new(48_000).unwrap();
    let sr_hz = 48_000.0;

    let mut soft_piano = SynthPhysModel::new(
        SynthPhysModelParams {
            model_family: PhysModelFamily::AcousticPiano,
            hammer_hardness: 0.25,
            body_resonance: 0.55,
            ..SynthPhysModelParams::default()
        },
        sr_hz,
        RenderSeed::new(27204),
        10,
    );
    let mut hard_piano = SynthPhysModel::new(
        SynthPhysModelParams {
            model_family: PhysModelFamily::AcousticPiano,
            hammer_hardness: 0.88,
            body_resonance: 0.55,
            ..SynthPhysModelParams::default()
        },
        sr_hz,
        RenderSeed::new(27204),
        10,
    );

    soft_piano.note_on(60, 32, NoteSource::Sequence);
    hard_piano.note_on(60, 124, NoteSource::Sequence);

    let (soft_l, soft_r) = render_full_blocks(&mut soft_piano, 180);
    let (hard_l, hard_r) = render_full_blocks(&mut hard_piano, 180);

    let soft_rep = analyze_stereo_slices_detailed(&soft_l, &soft_r, sr);
    let hard_rep = analyze_stereo_slices_detailed(&hard_l, &hard_r, sr);
    let soft_feat = soft_rep.acoustic_features.expect("soft features");
    let hard_feat = hard_rep.acoustic_features.expect("hard features");

    assert!(
        hard_feat.spectral_centroid_hz > soft_feat.spectral_centroid_hz,
        "expected hard centroid ({}) > soft centroid ({})",
        hard_feat.spectral_centroid_hz,
        soft_feat.spectral_centroid_hz
    );
    assert!(hard_rep.core.rms_dbfs > soft_rep.core.rms_dbfs);

    let mut dry_pedal = SynthPhysModel::new(
        SynthPhysModelParams {
            model_family: PhysModelFamily::AcousticPiano,
            damper_pedal: 0.0,
            sympathetic_resonance: 0.7,
            ..SynthPhysModelParams::default()
        },
        sr_hz,
        RenderSeed::new(27205),
        11,
    );
    let mut held_pedal = SynthPhysModel::new(
        SynthPhysModelParams {
            model_family: PhysModelFamily::AcousticPiano,
            damper_pedal: 1.0,
            sympathetic_resonance: 0.7,
            ..SynthPhysModelParams::default()
        },
        sr_hz,
        RenderSeed::new(27205),
        11,
    );
    dry_pedal.note_on(60, 110, NoteSource::Sequence);
    held_pedal.note_on(60, 110, NoteSource::Sequence);

    let mut dry_tail = 0.0_f64;
    let mut held_tail = 0.0_f64;
    let mut out_l_a = [0.0_f64; BLOCK_FRAMES];
    let mut out_r_a = [0.0_f64; BLOCK_FRAMES];
    let mut out_l_b = [0.0_f64; BLOCK_FRAMES];
    let mut out_r_b = [0.0_f64; BLOCK_FRAMES];
    for blk in 0..220 {
        if blk == 30 {
            dry_pedal.note_off(60, NoteSource::Sequence);
            held_pedal.note_off(60, NoteSource::Sequence);
        }
        dry_pedal.render_range(&mut out_l_a, &mut out_r_a, 0, BLOCK_FRAMES);
        held_pedal.render_range(&mut out_l_b, &mut out_r_b, 0, BLOCK_FRAMES);
        if blk >= 90 {
            for i in 0..BLOCK_FRAMES {
                dry_tail += out_l_a[i] * out_l_a[i] + out_r_a[i] * out_r_a[i];
                held_tail += out_l_b[i] * out_l_b[i] + out_r_b[i] * out_r_b[i];
            }
        }
    }
    assert!(
        held_tail > dry_tail * 2.0,
        "damper pedal should sustain tail: held={held_tail} dry={dry_tail}"
    );

    let mut epiano = SynthPhysModel::new(
        SynthPhysModelParams {
            model_family: PhysModelFamily::ElectricPiano,
            tremolo_depth: 0.85,
            stereo_width: 0.9,
            ..SynthPhysModelParams::default()
        },
        sr_hz,
        RenderSeed::new(27206),
        12,
    );
    epiano.note_on(64, 116, NoteSource::Sequence);
    let (ep_l, ep_r) = render_full_blocks(&mut epiano, 240);
    let mut lr_diff = 0.0_f32;
    for i in 0..ep_l.len() {
        lr_diff = lr_diff.max((ep_l[i] - ep_r[i]).abs());
    }
    assert!(
        lr_diff > 0.01,
        "electric piano tremolo stereo diff too small: {lr_diff}"
    );
}

#[test]
fn phys_model_continuous_expression_bowed_wind_brass_evolution() {
    let sr_hz = 48_000.0;

    let mut bowed_low = SynthPhysModel::new(
        SynthPhysModelParams {
            model_family: PhysModelFamily::BowedString,
            bow_pressure: 0.25,
            expression: 0.35,
            aftertouch: 0.0,
            ..SynthPhysModelParams::default()
        },
        sr_hz,
        RenderSeed::new(27207),
        20,
    );
    let mut bowed_high = SynthPhysModel::new(
        SynthPhysModelParams {
            model_family: PhysModelFamily::BowedString,
            bow_pressure: 0.9,
            expression: 1.0,
            aftertouch: 0.8,
            ..SynthPhysModelParams::default()
        },
        sr_hz,
        RenderSeed::new(27207),
        20,
    );
    bowed_low.note_on(57, 100, NoteSource::Sequence);
    bowed_high.note_on(57, 100, NoteSource::Sequence);
    let (bl_l, bl_r) = render_full_blocks(&mut bowed_low, 220);
    let (bh_l, bh_r) = render_full_blocks(&mut bowed_high, 220);
    let e_low: f64 = bl_l
        .iter()
        .zip(bl_r.iter())
        .skip(4096)
        .map(|(&l, &r)| f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r))
        .sum();
    let e_high: f64 = bh_l
        .iter()
        .zip(bh_r.iter())
        .skip(4096)
        .map(|(&l, &r)| f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r))
        .sum();
    assert!(
        e_low > 0.01 && e_high > e_low * 1.4,
        "bow expression low={e_low} high={e_high}"
    );

    let mut wind = SynthPhysModel::new(
        SynthPhysModelParams {
            model_family: PhysModelFamily::Woodwind,
            breath: 0.25,
            expression: 0.35,
            ..SynthPhysModelParams::default()
        },
        sr_hz,
        RenderSeed::new(27208),
        21,
    );
    wind.note_on(69, 105, NoteSource::Sequence);
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    let mut early_energy = 0.0_f64;
    let mut late_energy = 0.0_f64;
    let mut max_step = 0.0_f64;
    let mut prev_l = 0.0_f64;
    let h_breath = param_key_hash("breath");
    let h_expr = param_key_hash("expression");
    for blk in 0..240 {
        if blk == 100 {
            wind.set_float_param_by_hash(h_breath, 0.95);
            wind.set_float_param_by_hash(h_expr, 1.0);
        }
        wind.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        for i in 0..BLOCK_FRAMES {
            let step = (out_l[i] - prev_l).abs();
            if blk > 5 {
                max_step = max_step.max(step);
            }
            prev_l = out_l[i];
            if (40..95).contains(&blk) {
                early_energy += out_l[i] * out_l[i] + out_r[i] * out_r[i];
            }
            if (160..215).contains(&blk) {
                late_energy += out_l[i] * out_l[i] + out_r[i] * out_r[i];
            }
        }
    }
    assert!(
        late_energy > early_energy * 1.5,
        "wind breath ramp early={early_energy} late={late_energy}"
    );
    assert!(
        max_step < 0.65,
        "wind breath modulation discontinuity detected: {max_step}"
    );

    let sr = SampleRate::new(48_000).unwrap();
    let mut brass_normal = SynthPhysModel::new(
        SynthPhysModelParams {
            model_family: PhysModelFamily::Brass,
            breath: 0.72,
            overblow: 0.0,
            ..SynthPhysModelParams::default()
        },
        sr_hz,
        RenderSeed::new(27209),
        22,
    );
    let mut brass_overblown = SynthPhysModel::new(
        SynthPhysModelParams {
            model_family: PhysModelFamily::Brass,
            breath: 0.98,
            overblow: 0.95,
            aftertouch: 0.75,
            ..SynthPhysModelParams::default()
        },
        sr_hz,
        RenderSeed::new(27209),
        22,
    );
    brass_normal.note_on(58, 110, NoteSource::Sequence);
    brass_overblown.note_on(58, 110, NoteSource::Sequence);
    let (bn_l, bn_r) = render_full_blocks(&mut brass_normal, 200);
    let (bo_l, bo_r) = render_full_blocks(&mut brass_overblown, 200);
    let bn_feat = analyze_stereo_slices_detailed(&bn_l, &bn_r, sr)
        .acoustic_features
        .expect("brass normal features");
    let bo_feat = analyze_stereo_slices_detailed(&bo_l, &bo_r, sr)
        .acoustic_features
        .expect("brass overblown features");
    assert!(
        bo_feat.spectral_centroid_hz > bn_feat.spectral_centroid_hz,
        "expected brass overblow centroid ({}) > normal ({})",
        bo_feat.spectral_centroid_hz,
        bn_feat.spectral_centroid_hz
    );
}

#[test]
fn phys_model_all_families_long_stability_and_acoustic_gate() {
    let sr_hz = 48_000.0;
    let total_blocks = 1_875;
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    for (idx, &family) in ALL_FAMILIES.iter().enumerate() {
        let mut synth = SynthPhysModel::new(
            SynthPhysModelParams {
                model_family: family,
                body_resonance: 0.6,
                sympathetic_resonance: 0.45,
                inharmonicity: 0.35,
                breath: 0.85,
                bow_pressure: 0.72,
                expression: 0.9,
                ..SynthPhysModelParams::default()
            },
            sr_hz,
            RenderSeed::new(27210 + idx as u64),
            30 + idx as u64,
        );

        synth.note_on(55, 112, NoteSource::Sequence);
        synth.note_on(62, 108, NoteSource::Sequence);
        synth.note_on(67, 104, NoteSource::Sequence);

        let mut peak = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;
        let mut count = 0_usize;

        for blk in 0..total_blocks {
            if blk == 1_500 {
                synth.release_sequence_notes();
            }
            synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
            for i in 0..BLOCK_FRAMES {
                let l = out_l[i];
                let r = out_r[i];
                assert!(l.is_finite() && r.is_finite(), "NaN/Inf in {:?}", family);
                assert!(
                    l.abs() <= 1.0 && r.abs() <= 1.0,
                    "clipping in {:?}: l={l} r={r}",
                    family
                );
                peak = peak.max(l.abs()).max(r.abs());
                sum_sq += l * l + r * r;
                sum_l += l;
                sum_r += r;
                count += 1;
            }
        }

        let rms = (sum_sq / ((count * 2) as f64)).sqrt();
        let dc_l = sum_l / (count as f64);
        let dc_r = sum_r / (count as f64);
        assert!(rms > 1e-3, "family {:?} too quiet: rms={rms}", family);
        assert!(
            peak > 1e-2 && peak <= 1.0,
            "family {:?} peak={peak}",
            family
        );
        assert!(
            dc_l.abs() < 0.01 && dc_r.abs() < 0.01,
            "family {:?} DC offset too high: dc_l={dc_l} dc_r={dc_r}",
            family
        );
    }
}
