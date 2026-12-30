use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::electric_piano_model::{
    ElectricPianoModelKind, PickupSwitchMode, TremoloMode,
};
use unbound_daw_core::electric_piano_studio_bridge::{
    apply_commercial_preset_to_state, default_commercial_studio_state,
};
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_dsp::electric_piano_dsp::ElectricPianoRtParams;
use unbound_daw_dsp::nodes::electric_piano_studio::ElectricPianoStudioProcessor;
use unbound_daw_dsp::registry::{DspNodeRegistry, NODE_KIND_SYNTH_ELECTRIC_PIANO_STUDIO};
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed, node_kind_cpu_weight};

#[test]
fn registry_contains_electric_piano_studio_and_cpu_weight() {
    let reg = DspNodeRegistry::default_registry();
    let kind = NodeKindId::new(NODE_KIND_SYNTH_ELECTRIC_PIANO_STUDIO).expect("valid kind id");
    let desc = reg
        .descriptor(&kind)
        .expect("electric piano studio descriptor must be registered");
    assert_eq!(desc.display_name, "经典机电电钢工作室");
    assert!(desc.params.len() >= 20);
    assert!(node_kind_cpu_weight(NODE_KIND_SYNTH_ELECTRIC_PIANO_STUDIO) > 0.5);
}

#[test]
fn realtime_process_block_zero_alloc_and_matches_offline_within_1e6() {
    let mut state = default_commercial_studio_state();
    let _ = apply_commercial_preset_to_state(&mut state, 2);
    state.active_engine_mut().preamp.tremolo_mode = TremoloMode::HarmonicTremolo;
    state.active_engine_mut().preamp.tremolo_depth = 0.65;

    let mut rt_proc =
        ElectricPianoStudioProcessor::from_studio_state(48_000.0, RenderSeed::new(909), &state);
    let mut off_proc =
        ElectricPianoStudioProcessor::from_studio_state(48_000.0, RenderSeed::new(909), &state);

    let total_frames = BLOCK_FRAMES * 16;
    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    let mut off_l = vec![0.0_f32; total_frames];
    let mut off_r = vec![0.0_f32; total_frames];

    rt_proc.note_on(60, 118);
    rt_proc.note_on(64, 102);
    rt_proc.note_on(67, 96);

    off_proc.note_on(60, 118);
    off_proc.note_on(64, 102);
    off_proc.note_on(67, 96);

    assert_no_alloc(|| {
        let mut offset = 0usize;
        while offset < total_frames {
            let end = (offset + BLOCK_FRAMES).min(total_frames);
            let _ = rt_proc.process_block_f32(&mut rt_l[offset..end], &mut rt_r[offset..end]);
            offset = end;
        }
    });

    let snap = off_proc.render_offline_f32(total_frames, &mut off_l, &mut off_r);
    assert!(snap.output_peak_l > 1e-4 || snap.output_peak_r > 1e-4);
    assert!(snap.active_voices >= 3);

    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
        assert!(off_l[i].is_finite() && off_r[i].is_finite());
        let dl = (rt_l[i] - off_l[i]).abs();
        let dr = (rt_r[i] - off_r[i]).abs();
        max_abs_diff = max_abs_diff.max(dl).max(dr);
    }
    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline max_abs_diff {max_abs_diff} exceeded 1e-6"
    );
}

#[test]
fn velocity_bark_sustain_pedal_and_nan_inf_denormal_immunity() {
    let mut state = default_commercial_studio_state();
    state.active_engine_mut().model = ElectricPianoModelKind::MarkI1978Bark;
    state.active_engine_mut().pickup.horizontal_offset = 0.55;
    state.active_engine_mut().pickup.vertical_distance = 0.20;
    state.active_engine_mut().pickup.switch_mode = PickupSwitchMode::BrightBoost;
    state.active_engine_mut().preamp.drive_db = 12.0;

    let mut soft_proc =
        ElectricPianoStudioProcessor::from_studio_state(48_000.0, RenderSeed::new(1), &state);
    let mut hard_proc =
        ElectricPianoStudioProcessor::from_studio_state(48_000.0, RenderSeed::new(1), &state);

    soft_proc.note_on(52, 28);
    hard_proc.note_on(52, 127);

    let mut soft_l = [0.0_f32; BLOCK_FRAMES * 8];
    let mut soft_r = [0.0_f32; BLOCK_FRAMES * 8];
    let mut hard_l = [0.0_f32; BLOCK_FRAMES * 8];
    let mut hard_r = [0.0_f32; BLOCK_FRAMES * 8];

    let soft_snap = soft_proc.process_block_f32(&mut soft_l, &mut soft_r);
    let hard_snap = hard_proc.process_block_f32(&mut hard_l, &mut hard_r);
    assert!(hard_snap.bark_intensity >= soft_snap.bark_intensity);
    assert!(hard_snap.output_peak_l > soft_snap.output_peak_l);

    let mut pedal_proc =
        ElectricPianoStudioProcessor::from_studio_state(48_000.0, RenderSeed::new(2), &state);
    pedal_proc.set_sustain_pedal(true);
    pedal_proc.note_on(60, 100);
    let mut buf_l = [0.0_f32; BLOCK_FRAMES];
    let mut buf_r = [0.0_f32; BLOCK_FRAMES];
    let _ = pedal_proc.process_block_f32(&mut buf_l, &mut buf_r);
    pedal_proc.note_off(60);
    let snap_held = pedal_proc.process_block_f32(&mut buf_l, &mut buf_r);
    assert!(snap_held.active_voices >= 1);
    pedal_proc.set_sustain_pedal(false);
    let _ = pedal_proc.process_block_f32(&mut buf_l, &mut buf_r);

    let mut dirty = ElectricPianoRtParams {
        horizontal_offset: f32::NAN,
        vertical_distance: f32::INFINITY,
        pickup_bias: f32::NEG_INFINITY,
        drive_db: f32::NAN,
        tremolo_rate_hz: f32::INFINITY,
        ..ElectricPianoRtParams::default()
    };
    dirty.output_trim_db = f32::NEG_INFINITY;
    pedal_proc.apply_rt_params(dirty);
    pedal_proc.note_on(64, 110);
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    pedal_proc.process_range(&mut out_l, &mut out_r, 0..BLOCK_FRAMES);
    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite() && out_r[i].is_finite());
    }
}
