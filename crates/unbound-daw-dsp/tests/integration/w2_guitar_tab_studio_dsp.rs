use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::guitar_fretboard_model::{GuitarTuningPreset, StringTuningProfile};
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_dsp::guitar_strum_articulation_dsp::{
    ArticulationModulatorParams, MAX_STRUM_STRINGS, PickDirection, ScheduledStringTrigger,
    StrumHumanizeParams,
};
use unbound_daw_dsp::nodes::guitar_tab_studio_adapter::GuitarTabStudioNode;
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_GUITAR_TAB_STUDIO, NodeCategory, RenderSeed,
    node_kind_cpu_weight,
};

fn build_test_input(frames: usize, sample_rate: f64) -> (Vec<f32>, Vec<f32>) {
    let mut left = vec![0.0_f32; frames];
    let mut right = vec![0.0_f32; frames];
    for i in 0..frames {
        let t = i as f64 / sample_rate;
        let env = (-t * 2.5).exp();
        let sig = (0.35 * (2.0 * std::f64::consts::PI * 220.0 * t).sin()
            + 0.20 * (2.0 * std::f64::consts::PI * 4_400.0 * t).sin())
            * env;
        left[i] = sig as f32;
        right[i] = (sig * 0.92) as f32;
    }
    (left, right)
}

#[test]
fn guitar_tab_studio_registry_descriptor_and_cpu_weight() {
    let registry = DspNodeRegistry::new();
    let id = NodeKindId::new(NODE_KIND_FX_GUITAR_TAB_STUDIO).expect("valid node kind id");
    let desc = registry
        .descriptor(&id)
        .expect("guitar tab studio descriptor");
    assert_eq!(desc.category, NodeCategory::Fx);
    assert_eq!(desc.display_name, "吉他扫弦与演奏技法工作台");
    assert!(desc.params.len() >= 14);
    assert!(node_kind_cpu_weight(NODE_KIND_FX_GUITAR_TAB_STUDIO) > 0.3);
}

#[test]
fn guitar_tab_studio_rt_zero_alloc_and_offline_parity_44k1_48k() {
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let strum = StrumHumanizeParams {
        strum_spread_ms: 28.0,
        acceleration_curve: 1.2,
        timing_jitter_ms: 1.0,
        velocity_jitter: 0.05,
        pick_angle_brightness: 0.65,
        pick_direction: PickDirection::Downstroke,
    };
    let art = ArticulationModulatorParams {
        sympathetic_resonance_mix: 0.22,
        sympathetic_decay_seconds: 1.6,
        palm_mute_depth: 0.25,
        bend_semitones: 0.5,
        vibrato_depth_cents: 12.0,
        vibrato_rate_hz: 5.2,
        slide_glide_ms: 40.0,
    };
    let seed = RenderSeed::new(0xABCD_1234_5678_0672);
    let frets: [Option<u8>; MAX_STRUM_STRINGS] = [
        Some(0),
        Some(1),
        Some(0),
        Some(2),
        Some(3),
        None,
        None,
        None,
    ];

    for sample_rate in [44_100.0_f64, 48_000.0_f64] {
        let total_frames = BLOCK_FRAMES * 16;
        let (in_l, in_r) = build_test_input(total_frames, sample_rate);

        let mut offline_node = GuitarTabStudioNode::with_seed(sample_rate, seed, strum, art, false);
        offline_node.apply_tuning_profile(&tuning);
        let off_count = offline_node.trigger_chord_strum(frets, 6, 0.85, PickDirection::Downstroke);
        assert_eq!(off_count, 5);
        let mut off_l = vec![0.0_f32; total_frames];
        let mut off_r = vec![0.0_f32; total_frames];
        offline_node.process_range_f32(&in_l, &in_r, &mut off_l, &mut off_r, 0, total_frames);

        let mut rt_node = GuitarTabStudioNode::with_seed(sample_rate, seed, strum, art, false);
        rt_node.apply_tuning_profile(&tuning);
        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];
        let mut trigger_buf = [ScheduledStringTrigger {
            string_index: 0,
            fret: 0,
            sample_offset_in_block: 0,
            humanized_velocity: 0.0,
            pitch_ratio: 1.0,
            pick_direction: PickDirection::Downstroke,
        }; 16];

        let mut popped_total = 0_usize;
        assert_no_alloc(|| {
            let scheduled = rt_node.trigger_chord_strum(frets, 6, 0.85, PickDirection::Downstroke);
            debug_assert_eq!(scheduled, 5);
            for block_idx in 0..16 {
                let start = block_idx * BLOCK_FRAMES;
                let end = start + BLOCK_FRAMES;
                popped_total += rt_node.pop_block_triggers(BLOCK_FRAMES, &mut trigger_buf);
                rt_node.process_range_f32(&in_l, &in_r, &mut rt_l, &mut rt_r, start, end);
            }
        });
        assert_eq!(popped_total, 5);

        let mut max_abs_diff = 0.0_f32;
        for i in 0..total_frames {
            assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
            let dl = (rt_l[i] - off_l[i]).abs();
            let dr = (rt_r[i] - off_r[i]).abs();
            max_abs_diff = max_abs_diff.max(dl).max(dr);
        }
        assert!(
            max_abs_diff <= 1e-6,
            "RT vs offline max_abs_diff={max_abs_diff} exceeded 1e-6 at {sample_rate}Hz"
        );
    }
}

#[test]
fn guitar_tab_studio_nan_inf_denormal_immunity_and_palm_mute() {
    let mut node = GuitarTabStudioNode::new(
        48_000.0,
        StrumHumanizeParams::default(),
        ArticulationModulatorParams {
            palm_mute_depth: 1.0,
            ..ArticulationModulatorParams::default()
        },
        false,
    );
    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    in_l[0] = f64::NAN;
    in_r[0] = f64::INFINITY;
    in_l[1] = f64::NEG_INFINITY;
    in_r[1] = 1e-310;
    for i in 2..BLOCK_FRAMES {
        in_l[i] = 0.25 * (i as f64 * 0.5).sin();
        in_r[i] = 0.25 * (i as f64 * 0.5).cos();
    }
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    node.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite() && out_r[i].is_finite());
    }
    let telemetry = node.last_telemetry();
    assert!(telemetry.peak_level.is_finite());
    assert!(telemetry.palm_mute_attenuation_db.is_finite());
}
