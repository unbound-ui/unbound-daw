use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::acoustic_drum_model::{AcousticDrumStudioState, DrumPieceId};
use unbound_daw_core::acoustic_drum_studio_bridge::showcase_acoustic_drum_studio_state;
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_dsp::acoustic_drum_kit_dsp::DrumHitEvent;
use unbound_daw_dsp::nodes::acoustic_drum_studio::{
    AcousticDrumStudioProcessor, map_core_studio_to_dsp_params,
};
use unbound_daw_dsp::{DspNodeRegistry, NODE_KIND_SYNTH_ACOUSTIC_DRUM_STUDIO};

#[test]
fn acoustic_drum_registry_descriptor_is_registered() {
    let registry = DspNodeRegistry::default_registry();
    let kind = NodeKindId::new(NODE_KIND_SYNTH_ACOUSTIC_DRUM_STUDIO).expect("kind");
    let desc = registry
        .descriptor(&kind)
        .expect("acoustic drum studio descriptor");
    assert_eq!(desc.kind.as_str(), NODE_KIND_SYNTH_ACOUSTIC_DRUM_STUDIO);
    assert!(desc.params.len() >= 15);
}

#[test]
fn acoustic_drum_rt_vs_offline_equivalence_44k1_and_48k() {
    let core_state = showcase_acoustic_drum_studio_state();
    let params = map_core_studio_to_dsp_params(&core_state);
    let total_frames = 2048usize;
    let block_size = 128usize;

    let events = [
        DrumHitEvent {
            piece_index: 0,
            velocity: 0.92,
            strike_radius: 0.16,
            hihat_openness: 0.0,
            sample_offset: 0,
        },
        DrumHitEvent {
            piece_index: 1,
            velocity: 0.88,
            strike_radius: 0.22,
            hihat_openness: 0.0,
            sample_offset: 256,
        },
        DrumHitEvent {
            piece_index: 2,
            velocity: 0.75,
            strike_radius: 0.45,
            hihat_openness: 0.85,
            sample_offset: 512,
        },
        DrumHitEvent {
            piece_index: 5,
            velocity: 0.82,
            strike_radius: 0.25,
            hihat_openness: 0.0,
            sample_offset: 768,
        },
    ];

    for sample_rate in [44_100.0_f32, 48_000.0_f32] {
        let (off_l, off_r) = AcousticDrumStudioProcessor::render_offline_stereo(
            sample_rate,
            &params,
            &events,
            total_frames,
        );

        let mut rt = AcousticDrumStudioProcessor::new(f64::from(sample_rate));
        rt.update_dsp_params(&params);
        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];

        let mut cursor = 0usize;
        while cursor < total_frames {
            let end = (cursor + block_size).min(total_frames);
            for ev in &events {
                if ev.sample_offset >= cursor && ev.sample_offset < end {
                    let mut local = *ev;
                    local.sample_offset -= cursor;
                    rt.trigger_hit(local);
                }
            }
            let _ = rt.process_block_stereo(&mut rt_l[cursor..end], &mut rt_r[cursor..end]);
            cursor = end;
        }

        let mut max_diff = 0.0_f32;
        let mut peak = 0.0_f32;
        for i in 0..total_frames {
            assert!(off_l[i].is_finite() && off_r[i].is_finite());
            assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
            max_diff = max_diff
                .max((off_l[i] - rt_l[i]).abs())
                .max((off_r[i] - rt_r[i]).abs());
            peak = peak.max(rt_l[i].abs()).max(rt_r[i].abs());
        }
        assert!(peak > 0.01, "expected audible output at sr={sample_rate}");
        assert!(
            max_diff <= 1.0e-6,
            "rt vs offline max_abs_diff={max_diff} exceeded 1e-6 at sr={sample_rate}"
        );
    }
}

#[test]
fn acoustic_drum_gm_midi_cc4_choke_and_sympathetic_snare_coupling() {
    let mut core = AcousticDrumStudioState::default_studio();
    core.active_engine_mut()
        .piece_mut(DrumPieceId::Snare)
        .snare_sympathetic_gain = 0.85;
    core.active_engine_mut()
        .piece_mut(DrumPieceId::Snare)
        .snare_wire_tension = 0.75;

    let mut proc = AcousticDrumStudioProcessor::new(48_000.0);
    proc.apply_core_studio_state(&core);

    proc.note_on(36, 0.95);
    let mut l = [0.0_f32; 512];
    let mut r = [0.0_f32; 512];
    let snap = proc.process_block_stereo(&mut l, &mut r);
    assert!(snap.piece_levels[DrumPieceId::Kick.index()] > 0.01);
    assert!(snap.snare_sympathetic_level > 0.0);

    proc.control_change(4, 115);
    proc.note_on(46, 0.9);
    let _ = proc.process_block_stereo(&mut l, &mut r);
    assert!(proc.active_voice_count() >= 1);

    proc.control_change(4, 4);
    proc.note_on(42, 0.8);
    let snap_closed = proc.process_block_stereo(&mut l, &mut r);
    assert!(snap_closed.output_peak_l.is_finite() && snap_closed.output_peak_r.is_finite());
}

#[test]
fn acoustic_drum_rt_process_zero_heap_alloc_and_nan_immune() {
    let mut proc = AcousticDrumStudioProcessor::new(48_000.0);
    let mut params = proc.params().clone();
    params.global_bleed_scale = f32::NAN;
    params.master_drive = f32::INFINITY;
    proc.update_dsp_params(&params);

    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];

    assert_no_alloc(|| {
        proc.note_on(36, 1.0);
        proc.note_on(38, 0.95);
        proc.note_on(49, 0.9);
        for _ in 0..8 {
            let snap = proc.process_block_stereo(&mut out_l, &mut out_r);
            assert!(snap.output_peak_l.is_finite());
            assert!(snap.output_peak_r.is_finite());
        }
    });

    for i in 0..128 {
        assert!(out_l[i].is_finite() && out_r[i].is_finite());
    }
}
