use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::Arc;

use unbound_daw_core::id::{ClipId, NoteId, PatchEdgeId, PatchNodeId, TrackId};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, Compressor, CompressorParams, DspNodeRegistry,
    NODE_KIND_DRUM_KIT, NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_DELAY, NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_LEAD, NODE_KIND_SYNTH_PAD,
    NODE_KIND_SYNTH_PLUCK, OfflineRenderer, PORT_AUDIO_IN, PORT_AUDIO_OUT, ParamSmoother,
    ParametricEq, ParametricEqParams, RenderKernel, RenderSeed, Reverb, ReverbParams, SoftLimiter,
    SoftLimiterParams, StereoDelay, StereoDelayParams, SvfFilter, SvfMode, SvfParams,
    analyze_stereo_slices, param_key_hash,
};

fn mk_node(id: u64, kind: &str, params: BTreeMap<ParamKey, ParamValue>) -> PatchNode {
    PatchNode {
        id: PatchNodeId::new(id),
        kind: NodeKindId::new(kind).unwrap(),
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    }
}

fn mk_edge(id: u64, from: u64, to: u64) -> PatchEdge {
    PatchEdge {
        id: PatchEdgeId::new(id),
        from: PortRef {
            node_id: PatchNodeId::new(from),
            port: PortName::new(PORT_AUDIO_OUT).unwrap(),
        },
        to: PortRef {
            node_id: PatchNodeId::new(to),
            port: PortName::new(PORT_AUDIO_IN).unwrap(),
        },
        extra_fields: BTreeMap::new(),
    }
}

fn mk_clip(id: u64, len: u64, notes: &[(u64, u64, u8, u8)]) -> MidiClip {
    let mut map = BTreeMap::new();
    for (idx, &(start, dur, pitch, vel)) in notes.iter().enumerate() {
        let nid = NoteId::new((idx + 1) as u64);
        map.insert(
            nid,
            MidiNote {
                id: nid,
                start_offset: Tick::new(start),
                duration: TickDuration::new(dur).unwrap(),
                pitch: MidiPitch::new(pitch).unwrap(),
                velocity: MidiVelocity::new(vel).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    MidiClip {
        id: ClipId::new(id),
        name: NonEmptyString::new("Clip").unwrap(),
        start: Tick::ZERO,
        duration: TickDuration::new(len).unwrap(),
        notes: map,
        extra_fields: BTreeMap::new(),
    }
}

fn mk_track(id: u64, name: &str, patch: PatchGraph, clip: MidiClip) -> Track {
    let mut clips = BTreeMap::new();
    clips.insert(clip.id, clip);
    Track {
        id: TrackId::new(id),
        name: NonEmptyString::new(name).unwrap(),
        color_index: 0,
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: Default::default(),
        clips,
        audio_clips: BTreeMap::new(),
        patch,
        freeze_state: Default::default(),
        extra_fields: BTreeMap::new(),
    }
}

fn single_instrument_project(
    kind: &str,
    params: BTreeMap<ParamKey, ParamValue>,
    notes: &[(u64, u64, u8, u8)],
) -> Arc<Project> {
    let mut graph = PatchGraph::new(mk_node(2, NODE_KIND_OUTPUT, BTreeMap::new()));
    graph
        .nodes
        .insert(PatchNodeId::new(1), mk_node(1, kind, params));
    graph.edges.insert(PatchEdgeId::new(1), mk_edge(1, 1, 2));

    let clip = mk_clip(1, 960 * 8, notes);
    let track = mk_track(1, kind, graph, clip);

    let mut project = Project::new(
        NonEmptyString::new("Instrument Test").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    project.tracks.insert(TrackId::new(1), track);
    project.id_allocator.ensure_above(10_000).unwrap();
    Arc::new(project)
}

#[test]
fn param_smoother_eliminates_step_clicks_and_reset_matches_target() {
    let mut smoother = ParamSmoother::new(0.0, 15.0, 48_000.0);
    smoother.set_target(1.0);
    let mut prev = 0.0_f64;
    let mut max_delta = 0.0_f64;
    for _ in 0..6000 {
        let cur = smoother.next();
        max_delta = max_delta.max((cur - prev).abs());
        prev = cur;
    }
    assert!(max_delta < 0.01, "step delta too large: {max_delta}");
    assert!((smoother.current() - 1.0).abs() < 1e-3);

    smoother.reset(0.25);
    assert_eq!(smoother.current(), 0.25);
    assert_eq!(smoother.target(), 0.25);
    assert_eq!(smoother.next(), 0.25);
}

#[test]
fn all_five_whitebox_instruments_render_clean_bounded_audio() {
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0x51A7_0001);
    let end = SampleFrame::new(96_000);

    let drum_notes = [
        (0, 120, 36, 115),
        (240, 120, 42, 95),
        (480, 120, 38, 110),
        (720, 120, 37, 100),
        (960, 120, 45, 105),
        (1200, 120, 47, 105),
        (1440, 120, 50, 105),
        (1680, 120, 51, 95),
    ];
    let mut drum_params = BTreeMap::new();
    drum_params.insert(
        ParamKey::new("kick_pitch_hz").unwrap(),
        ParamValue::Float(FiniteF64::new(52.0).unwrap()),
    );
    drum_params.insert(
        ParamKey::new("tom_tune_hz").unwrap(),
        ParamValue::Float(FiniteF64::new(115.0).unwrap()),
    );
    let drum_proj = single_instrument_project(NODE_KIND_DRUM_KIT, drum_params, &drum_notes);
    let drum_buf =
        OfflineRenderer::render_buffer(&drum_proj, sr, seed, SampleFrame::ZERO, end, &registry)
            .unwrap();
    let drum_rep = analyze_stereo_slices(&drum_buf.left, &drum_buf.right, sr);
    assert_eq!(drum_rep.nan_inf_count, 0);
    assert_eq!(drum_rep.clip_sample_count, 0);
    assert!(drum_rep.rms_dbfs > -42.0);

    let mut bass_params = BTreeMap::new();
    bass_params.insert(
        ParamKey::new("waveform").unwrap(),
        ParamValue::Enum(NonEmptyString::new("square").unwrap()),
    );
    bass_params.insert(
        ParamKey::new("glide_ms").unwrap(),
        ParamValue::Float(FiniteF64::new(45.0).unwrap()),
    );
    let bass_notes = [(0, 960, 36, 110), (960, 960, 43, 110)];
    let bass_proj = single_instrument_project(NODE_KIND_SYNTH_BASS, bass_params, &bass_notes);
    let bass_buf =
        OfflineRenderer::render_buffer(&bass_proj, sr, seed, SampleFrame::ZERO, end, &registry)
            .unwrap();
    let bass_rep = analyze_stereo_slices(&bass_buf.left, &bass_buf.right, sr);
    assert_eq!(bass_rep.nan_inf_count, 0);
    assert_eq!(bass_rep.clip_sample_count, 0);
    assert!(bass_rep.rms_dbfs > -36.0);

    let mut lead_params = BTreeMap::new();
    lead_params.insert(
        ParamKey::new("drive").unwrap(),
        ParamValue::Float(FiniteF64::new(2.5).unwrap()),
    );
    lead_params.insert(
        ParamKey::new("vibrato_depth_cents").unwrap(),
        ParamValue::Float(FiniteF64::new(15.0).unwrap()),
    );
    let lead_notes = [(0, 480, 69, 108), (480, 480, 72, 104), (960, 960, 76, 110)];
    let lead_proj = single_instrument_project(NODE_KIND_SYNTH_LEAD, lead_params, &lead_notes);
    let lead_buf =
        OfflineRenderer::render_buffer(&lead_proj, sr, seed, SampleFrame::ZERO, end, &registry)
            .unwrap();
    let lead_rep = analyze_stereo_slices(&lead_buf.left, &lead_buf.right, sr);
    assert_eq!(lead_rep.nan_inf_count, 0);
    assert_eq!(lead_rep.clip_sample_count, 0);
    assert!(lead_rep.rms_dbfs > -36.0);

    let pad_notes = [(0, 1920, 60, 90), (0, 1920, 64, 88), (0, 1920, 67, 88)];
    let pad_proj = single_instrument_project(NODE_KIND_SYNTH_PAD, BTreeMap::new(), &pad_notes);
    let pad_buf =
        OfflineRenderer::render_buffer(&pad_proj, sr, seed, SampleFrame::ZERO, end, &registry)
            .unwrap();
    let pad_rep = analyze_stereo_slices(&pad_buf.left, &pad_buf.right, sr);
    assert_eq!(pad_rep.nan_inf_count, 0);
    assert_eq!(pad_rep.clip_sample_count, 0);
    assert!(pad_rep.rms_dbfs > -42.0);
    let mut lr_diff = 0.0_f32;
    for i in 0..pad_buf.left.len() {
        lr_diff = lr_diff.max((pad_buf.left[i] - pad_buf.right[i]).abs());
    }
    assert!(lr_diff > 1e-4, "pad unison should produce stereo width");

    let pluck_notes = [(0, 480, 24, 110), (480, 480, 60, 108), (960, 480, 84, 105)];
    let pluck_proj =
        single_instrument_project(NODE_KIND_SYNTH_PLUCK, BTreeMap::new(), &pluck_notes);
    let pluck_buf =
        OfflineRenderer::render_buffer(&pluck_proj, sr, seed, SampleFrame::ZERO, end, &registry)
            .unwrap();
    let pluck_rep = analyze_stereo_slices(&pluck_buf.left, &pluck_buf.right, sr);
    assert_eq!(pluck_rep.nan_inf_count, 0);
    assert_eq!(pluck_rep.clip_sample_count, 0);
    assert!(pluck_rep.rms_dbfs > -48.0);
}

#[test]
fn all_six_fx_nodes_and_bypass_crossfade_and_full_chain() {
    let sr_hz = 48_000.0;
    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    let mut eq_flat = ParametricEq::new(ParametricEqParams::default(), sr_hz);
    let mut eq_boost = ParametricEq::new(
        ParametricEqParams {
            low_freq_hz: 120.0,
            low_gain_db: 9.0,
            high_freq_hz: 6000.0,
            high_gain_db: -9.0,
            ..ParametricEqParams::default()
        },
        sr_hz,
    );
    let mut flat_low_sq = 0.0_f64;
    let mut boost_low_sq = 0.0_f64;
    for blk in 0..40 {
        for i in 0..BLOCK_FRAMES {
            let idx = blk * BLOCK_FRAMES + i;
            let s = 0.25 * (TAU * 80.0 * (idx as f64) / sr_hz).sin();
            in_l[i] = s;
            in_r[i] = s;
        }
        eq_flat.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        if blk >= 10 {
            flat_low_sq += out_l.iter().map(|v| v * v).sum::<f64>();
        }
        eq_boost.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        if blk >= 10 {
            boost_low_sq += out_l.iter().map(|v| v * v).sum::<f64>();
        }
    }
    assert!(boost_low_sq > flat_low_sq * 3.0);

    let mut notch = SvfFilter::new(
        SvfParams {
            mode: SvfMode::Notch,
            cutoff_hz: 1000.0,
            q: 2.5,
            mix: 1.0,
        },
        sr_hz,
    );
    let mut notch_1k_sq = 0.0_f64;
    for blk in 0..40 {
        for i in 0..BLOCK_FRAMES {
            let idx = blk * BLOCK_FRAMES + i;
            let s = 0.5 * (TAU * 1000.0 * (idx as f64) / sr_hz).sin();
            in_l[i] = s;
            in_r[i] = s;
        }
        notch.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        if blk >= 10 {
            notch_1k_sq += out_l.iter().map(|v| v * v).sum::<f64>();
        }
    }
    let notch_rms = (notch_1k_sq / ((30 * BLOCK_FRAMES) as f64)).sqrt();
    assert!(
        notch_rms < 0.05,
        "notch filter did not attenuate 1 kHz: {notch_rms}"
    );

    let mut comp = Compressor::new(
        CompressorParams {
            threshold_db: -20.0,
            ratio: 8.0,
            attack_ms: 2.0,
            release_ms: 40.0,
            knee_db: 4.0,
            makeup_gain_db: 0.0,
            mix: 1.0,
        },
        sr_hz,
    );
    let mut comp_peak = 0.0_f64;
    for blk in 0..40 {
        for i in 0..BLOCK_FRAMES {
            let idx = blk * BLOCK_FRAMES + i;
            let s = 0.8 * (TAU * 440.0 * (idx as f64) / sr_hz).sin();
            in_l[i] = s;
            in_r[i] = s;
        }
        comp.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        if blk >= 10 {
            for &v in &out_l {
                comp_peak = comp_peak.max(v.abs());
            }
        }
    }
    assert!(
        comp_peak < 0.4,
        "compressor did not reduce loud signal: {comp_peak}"
    );

    let mut limiter = SoftLimiter::new_with_sample_rate(
        SoftLimiterParams {
            threshold_db: -6.0,
            drive_db: 12.0,
            output_gain_db: 0.0,
        },
        sr_hz,
    );
    let mut lim_peak = 0.0_f64;
    for blk in 0..16 {
        for i in 0..BLOCK_FRAMES {
            let idx = blk * BLOCK_FRAMES + i;
            let s = 0.9 * (TAU * 300.0 * (idx as f64) / sr_hz).sin();
            in_l[i] = s;
            in_r[i] = s;
        }
        limiter.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        for &v in &out_l {
            assert!(v.is_finite());
            lim_peak = lim_peak.max(v.abs());
        }
    }
    assert!(lim_peak <= 0.999);

    let mut delay = StereoDelay::new(
        StereoDelayParams {
            delay_l_ms: 10.0,
            delay_r_ms: 20.0,
            feedback: 0.5,
            damping_hz: 6000.0,
            ping_pong: false,
            mix: 1.0,
        },
        sr_hz,
    );
    let mut echo_l_at_480 = 0.0_f64;
    let mut tail_peak = 0.0_f64;
    for blk in 0..380 {
        for i in 0..BLOCK_FRAMES {
            let idx = blk * BLOCK_FRAMES + i;
            let inp = if idx == 0 { 1.0 } else { 0.0 };
            in_l[i] = inp;
            in_r[i] = inp;
        }
        delay.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        for i in 0..BLOCK_FRAMES {
            let idx = blk * BLOCK_FRAMES + i;
            assert!(out_l[i].is_finite() && out_r[i].is_finite());
            if (475..=485).contains(&idx) {
                echo_l_at_480 = echo_l_at_480.max(out_l[i].abs());
            }
            if idx > 40_000 {
                tail_peak = tail_peak.max(out_l[i].abs()).max(out_r[i].abs());
            }
        }
    }
    assert!(
        echo_l_at_480 > 0.5,
        "expected delay echo around 10 ms: {echo_l_at_480}"
    );
    assert!(tail_peak < 1e-4, "delay tail did not converge: {tail_peak}");

    let mut reverb = Reverb::new(
        ReverbParams {
            room_size: 0.7,
            damping: 0.4,
            pre_delay_ms: 10.0,
            low_cut_hz: 80.0,
            width: 0.9,
            mix: 1.0,
        },
        sr_hz,
    );
    let mut rev_mid_energy = 0.0_f64;
    let mut rev_late_peak = 0.0_f64;
    for blk in 0..750 {
        for i in 0..BLOCK_FRAMES {
            let idx = blk * BLOCK_FRAMES + i;
            let inp = if idx < 64 { 0.5 } else { 0.0 };
            in_l[i] = inp;
            in_r[i] = inp;
        }
        reverb.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        for i in 0..BLOCK_FRAMES {
            let idx = blk * BLOCK_FRAMES + i;
            assert!(out_l[i].is_finite() && out_r[i].is_finite());
            if (2000..12000).contains(&idx) {
                rev_mid_energy += out_l[i] * out_l[i] + out_r[i] * out_r[i];
            }
            if idx > 90_000 {
                rev_late_peak = rev_late_peak.max(out_l[i].abs()).max(out_r[i].abs());
            }
        }
    }
    assert!(rev_mid_energy > 0.01);
    assert!(rev_late_peak < 0.05);

    let mut graph = PatchGraph::new(mk_node(8, NODE_KIND_OUTPUT, BTreeMap::new()));
    graph.nodes.insert(
        PatchNodeId::new(1),
        mk_node(1, NODE_KIND_SYNTH_LEAD, BTreeMap::new()),
    );
    let fx_kinds = [
        (2, NODE_KIND_FX_PARAMETRIC_EQ),
        (3, NODE_KIND_FX_SVF_FILTER),
        (4, NODE_KIND_FX_COMPRESSOR),
        (5, NODE_KIND_FX_STEREO_DELAY),
        (6, NODE_KIND_FX_REVERB),
        (7, NODE_KIND_FX_SOFT_LIMITER),
    ];
    for &(id, kind) in &fx_kinds {
        graph
            .nodes
            .insert(PatchNodeId::new(id), mk_node(id, kind, BTreeMap::new()));
    }
    for i in 1..=7_u64 {
        graph
            .edges
            .insert(PatchEdgeId::new(i), mk_edge(i, i, i + 1));
    }

    let clip = mk_clip(1, 960 * 4, &[(0, 960 * 2, 64, 105)]);
    let track = mk_track(1, "Full Chain", graph, clip);
    let mut project = Project::new(
        NonEmptyString::new("FX Chain").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    project.tracks.insert(TrackId::new(1), track);
    project.id_allocator.ensure_above(10_000).unwrap();
    let project = Arc::new(project);

    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let mut plan =
        CompiledRenderPlan::compile(&project, sr, RenderSeed::new(42), &registry).unwrap();
    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut out = BlockOutput::zeroed();
    let mut peak = 0.0_f32;
    for blk in 0..64 {
        if blk == 16 {
            assert!(plan.set_node_bypass(PatchNodeId::new(3), true));
            assert!(plan.set_node_float_param(
                PatchNodeId::new(2),
                param_key_hash("low_gain_db"),
                4.5
            ));
        }
        if blk == 32 {
            assert!(plan.set_node_bypass(PatchNodeId::new(3), false));
        }
        kernel.process_block(&mut plan, true, &[], &mut out);
        for i in 0..BLOCK_FRAMES {
            assert!(out.left[i].is_finite() && out.right[i].is_finite());
            peak = peak.max(out.left[i].abs()).max(out.right[i].abs());
        }
    }
    assert!(peak > 0.01);
}
