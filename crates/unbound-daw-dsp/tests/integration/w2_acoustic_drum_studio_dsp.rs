use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::acoustic_drum_model::{AcousticDrumStudioState, DrumPieceId};
use unbound_daw_core::acoustic_drum_studio_bridge::apply_commercial_preset_by_index_to_studio;
use unbound_daw_dsp::acoustic_drum_kit_dsp::DrumHitEvent;
use unbound_daw_dsp::nodes::acoustic_drum_studio_adapter::{
    AcousticDrumStudioNode, dsp_params_from_core_state,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_SYNTH_ACOUSTIC_DRUM_STUDIO, NodeCategory,
    node_kind_cpu_weight,
};

#[test]
fn w2_acoustic_drum_registry_and_cpu_weight() {
    let registry = DspNodeRegistry::new();
    let desc = registry
        .descriptor_by_str(NODE_KIND_SYNTH_ACOUSTIC_DRUM_STUDIO)
        .expect("acoustic drum studio descriptor registered");
    assert_eq!(desc.category, NodeCategory::Instrument);
    assert_eq!(desc.ports.len(), 2);
    assert!(desc.param("shell_material").is_some());
    assert!(desc.param("room_profile").is_some());
    assert!(desc.param("global_bleed_scale").is_some());
    assert!(desc.param("snare_bottom_phase_invert").is_some());
    let weight = node_kind_cpu_weight(NODE_KIND_SYNTH_ACOUSTIC_DRUM_STUDIO);
    assert!((weight - 0.78).abs() < 1e-6);
}

#[test]
fn w2_acoustic_drum_rt_vs_offline_and_zero_alloc_44k_48k() {
    for sample_rate in [44_100.0_f64, 48_000.0_f64] {
        let mut studio = AcousticDrumStudioState::default();
        let _ = apply_commercial_preset_by_index_to_studio(&mut studio, 3);
        let params = dsp_params_from_core_state(&studio);

        let total_frames = BLOCK_FRAMES * 16;
        let events = [
            DrumHitEvent {
                piece_index: 0,
                velocity: 0.92,
                strike_radius: 0.15,
                hihat_openness: 0.1,
                sample_offset: 0,
            },
            DrumHitEvent {
                piece_index: 1,
                velocity: 0.88,
                strike_radius: 0.22,
                hihat_openness: 0.1,
                sample_offset: BLOCK_FRAMES * 2,
            },
            DrumHitEvent {
                piece_index: 2,
                velocity: 0.75,
                strike_radius: 0.35,
                hihat_openness: 0.75,
                sample_offset: BLOCK_FRAMES * 4,
            },
            DrumHitEvent {
                piece_index: 6,
                velocity: 0.82,
                strike_radius: 0.50,
                hihat_openness: 0.0,
                sample_offset: BLOCK_FRAMES * 6,
            },
        ];

        let mut offline_node = AcousticDrumStudioNode::new(sample_rate, params.clone(), false);
        let mut off_l = vec![0.0_f32; total_frames];
        let mut off_r = vec![0.0_f32; total_frames];
        offline_node.render_offline_f32(&events, &mut off_l, &mut off_r);

        let mut rt_node = AcousticDrumStudioNode::new(sample_rate, params, false);
        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];

        assert_no_alloc(|| {
            for block_idx in 0..16 {
                let start = block_idx * BLOCK_FRAMES;
                let end = start + BLOCK_FRAMES;
                for ev in &events {
                    if ev.sample_offset >= start && ev.sample_offset < end {
                        rt_node.trigger_hit(DrumHitEvent {
                            sample_offset: ev.sample_offset - start,
                            ..*ev
                        });
                    }
                }
                let _ = rt_node.process_block_f32(&mut rt_l[start..end], &mut rt_r[start..end]);
            }
        });

        let mut max_abs_diff = 0.0_f32;
        let mut peak = 0.0_f32;
        for i in 0..total_frames {
            assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
            assert!(off_l[i].is_finite() && off_r[i].is_finite());
            max_abs_diff = max_abs_diff.max((rt_l[i] - off_l[i]).abs());
            max_abs_diff = max_abs_diff.max((rt_r[i] - off_r[i]).abs());
            peak = peak.max(rt_l[i].abs()).max(rt_r[i].abs());
        }
        assert!(
            peak > 0.01,
            "expected audible drum output at {sample_rate} Hz"
        );
        assert!(
            max_abs_diff <= 1.0e-6,
            "RT vs offline mismatch {max_abs_diff} at {sample_rate} Hz"
        );
    }
}

#[test]
fn w2_acoustic_drum_gm_midi_hihat_choke_sympathetic_and_phase() {
    let mut studio = AcousticDrumStudioState::default();
    studio
        .active_engine_mut()
        .piece_mut(DrumPieceId::Snare)
        .snare_sympathetic_gain = 0.8;
    let params = dsp_params_from_core_state(&studio);
    let mut node = AcousticDrumStudioNode::new(48_000.0, params, false);

    let gm_notes = [36_u8, 38, 42, 48, 45, 43, 49, 51];
    for &note in &gm_notes {
        node.reset();
        node.note_on(note, 110);
        let mut out_l = [0.0_f32; BLOCK_FRAMES * 4];
        let mut out_r = [0.0_f32; BLOCK_FRAMES * 4];
        let snap = node.process_block_f32(&mut out_l, &mut out_r);
        let peak = out_l
            .iter()
            .chain(out_r.iter())
            .fold(0.0_f32, |acc, &v| acc.max(v.abs()));
        assert!(peak > 1e-4, "GM note {note} produced silence");
        assert!(snap.output_peak_l.is_finite() && snap.output_peak_r.is_finite());
    }

    node.reset();
    node.set_hihat_cc4(120);
    node.note_on(46, 115);
    let mut open_l = vec![0.0_f32; BLOCK_FRAMES * 12];
    let mut open_r = vec![0.0_f32; BLOCK_FRAMES * 12];
    let _ = node.process_block_f32(&mut open_l, &mut open_r);
    let open_tail = open_l[BLOCK_FRAMES * 8..]
        .iter()
        .fold(0.0_f32, |a, &x| a + x * x);

    node.reset();
    node.set_hihat_cc4(120);
    node.note_on(46, 115);
    let mut choked_l = vec![0.0_f32; BLOCK_FRAMES * 12];
    let mut choked_r = vec![0.0_f32; BLOCK_FRAMES * 12];
    let _ = node.process_block_f32(&mut choked_l[..BLOCK_FRAMES], &mut choked_r[..BLOCK_FRAMES]);
    node.set_hihat_cc4(0);
    let _ = node.process_block_f32(&mut choked_l[BLOCK_FRAMES..], &mut choked_r[BLOCK_FRAMES..]);
    let choked_tail = choked_l[BLOCK_FRAMES * 8..]
        .iter()
        .fold(0.0_f32, |a, &x| a + x * x);
    assert!(
        choked_tail < open_tail,
        "hihat CC4 choke did not damp tail: choked={choked_tail} open={open_tail}"
    );

    let mut bad_studio = AcousticDrumStudioState::default();
    bad_studio.active_engine_mut().master_drive = f32::NAN;
    bad_studio.active_engine_mut().master_output_db = f32::INFINITY;
    bad_studio.active_engine_mut().global_bleed_scale = f32::NEG_INFINITY;
    node.apply_core_state(&bad_studio);
    node.note_on(36, 127);
    let mut out_l = [0.0_f32; BLOCK_FRAMES * 4];
    let mut out_r = [0.0_f32; BLOCK_FRAMES * 4];
    let _ = node.process_block_f32(&mut out_l, &mut out_r);
    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
}
