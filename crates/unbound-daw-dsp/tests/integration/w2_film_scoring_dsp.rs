use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::film_scoring_studio_bridge::showcase_film_scoring_studio_state;
use unbound_daw_dsp::film_cue_audio_dsp::{
    CueAudioConfig, LTC_SYNC_WORD, LtcFrameBits, LtcFrameRate, LtcStreamDecoder, SignalRouting,
};
use unbound_daw_dsp::nodes::NodeProcessor;
use unbound_daw_dsp::nodes::film_scoring_cue_adapter::{
    FilmScoringCueNode, cue_config_from_studio_state,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_FILM_SCORING_CUE, param_key_hash,
};

#[test]
fn registry_and_node_processor_film_scoring_cue_integration() {
    let registry = DspNodeRegistry::default_registry();
    let desc = registry
        .descriptor_by_str(NODE_KIND_FX_FILM_SCORING_CUE)
        .expect("fx.film_scoring_cue descriptor registered");
    assert_eq!(desc.kind.as_str(), NODE_KIND_FX_FILM_SCORING_CUE);
    assert!(desc.params.len() >= 10);

    let node = FilmScoringCueNode::new(48_000.0, CueAudioConfig::default(), false);
    let mut proc_node = NodeProcessor::FilmScoringCue(Box::new(node));
    assert!(proc_node.is_fx());
    assert!(proc_node.set_float_param_by_hash(param_key_hash("click_bpm"), 124.0));
    assert!(proc_node.set_enum_index_by_hash(param_key_hash("ltc_frame_rate"), 2));

    let in_l = [0.0_f64; BLOCK_FRAMES];
    let in_r = [0.0_f64; BLOCK_FRAMES];
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    proc_node.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES, false);
    let tel = proc_node
        .film_scoring_cue_telemetry()
        .expect("cue telemetry present");
    assert!(tel.peak_l.is_finite());
    assert!(tel.peak_r.is_finite());
}

#[test]
fn rt_128_frame_zero_alloc_and_offline_parity_within_1e6() {
    let studio = showcase_film_scoring_studio_state();
    let cfg = cue_config_from_studio_state(&studio, 48_000.0);

    let mut rt_node = FilmScoringCueNode::new(48_000.0, cfg, false);
    let mut offline_node = FilmScoringCueNode::new(48_000.0, cfg, false);

    let total_frames = BLOCK_FRAMES * 64;
    let offline = offline_node
        .render_offline(0, total_frames)
        .expect("offline render");
    assert_eq!(offline.left.len(), total_frames);
    assert_eq!(offline.right.len(), total_frames);

    let in_l = vec![0.0_f32; total_frames];
    let in_r = vec![0.0_f32; total_frames];
    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];

    assert_no_alloc(|| {
        let mut offset = 0usize;
        while offset < total_frames {
            let end = (offset + BLOCK_FRAMES).min(total_frames);
            rt_node.process_range_f32(&in_l, &in_r, &mut rt_l, &mut rt_r, offset, end);
            offset = end;
        }
    });

    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
        assert!(offline.left[i].is_finite() && offline.right[i].is_finite());
        max_abs_diff = max_abs_diff.max((rt_l[i] - offline.left[i]).abs());
        max_abs_diff = max_abs_diff.max((rt_r[i] - offline.right[i]).abs());
    }
    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline max_abs_diff exceeded 1e-6: {max_abs_diff}"
    );
}

#[test]
fn nan_inf_denormal_immunity_and_zero_alloc_f64_path() {
    let mut node = FilmScoringCueNode::new(48_000.0, CueAudioConfig::default(), false);
    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        in_l[i] = match i % 4 {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => f64::NEG_INFINITY,
            _ => 1.0e-315_f64,
        };
        in_r[i] = match i % 4 {
            0 => f64::NEG_INFINITY,
            1 => f64::NAN,
            2 => 1.0e-316_f64,
            _ => f64::INFINITY,
        };
    }
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    assert_no_alloc(|| {
        node.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    });

    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
        assert!(out_l[i].abs() <= 2.0);
        assert!(out_r[i].abs() <= 2.0);
    }
}

#[test]
fn ltc_120_frame_encode_decode_zero_ber_via_adapter_across_four_rates() {
    let sr = 48_000.0_f64;
    let total_frames = 120_u64;
    for rate in LtcFrameRate::ALL {
        let start_frame = if rate.is_drop_frame() { 1_750 } else { 100 };
        let cfg = CueAudioConfig {
            sample_rate_hz: sr,
            ltc_frame_rate: rate,
            ltc_enabled: true,
            ltc_start_frame: start_frame,
            ltc_gain: 0.6,
            ltc_routing: SignalRouting::LeftOnly,
            cue_routing: SignalRouting::RightOnly,
            ..CueAudioConfig::default()
        };
        let mut node = FilmScoringCueNode::new(sr, cfg, false);
        let total_samples = ((total_frames as f64) * sr / rate.fps_f64()).ceil() as usize;
        let rendered = node
            .render_offline(0, total_samples)
            .expect("offline ltc render");

        let mut decoder = LtcStreamDecoder::new(sr, rate).expect("ltc decoder");
        let mut decoded = Vec::new();
        for &s in &rendered.left {
            if let Some(frame) = decoder.push_sample(s) {
                decoded.push(frame);
            }
        }
        if let Some(frame) = decoder.flush() {
            decoded.push(frame);
        }
        assert_eq!(decoded.len(), total_frames as usize);

        let mut total_bit_errors = 0_u32;
        for (idx, frame) in decoded.iter().enumerate() {
            assert_eq!(frame.bits.sync_word(), LTC_SYNC_WORD);
            let expected_tc = rate.timecode_from_frame_index(start_frame + idx as u64);
            let expected_bits =
                LtcFrameBits::encode_timecode(expected_tc, rate, [0; 8]).expect("encode bits");
            total_bit_errors += frame.bits.hamming_distance(expected_bits);
            assert_eq!(frame.timecode, expected_tc);
        }
        assert_eq!(total_bit_errors, 0);
    }
}
