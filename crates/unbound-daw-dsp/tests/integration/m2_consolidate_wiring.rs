use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::Arc;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::audio_elastic::{
    AudioElasticCommand, ClipFadeEnvelope, FadeCurvature, WarpMarker, WarpMarkerId,
    apply_audio_elastic_command,
};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, BusId, PatchNodeId, TrackId};
use unbound_daw_core::model::{BusKind, BusTarget, GainDb, MixerBus, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    AudioAssetStore, BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DecodedAudioAsset,
    DspNodeRegistry, NODE_KIND_OUTPUT, RenderKernel, RenderSeed, build_demo_project,
};

fn build_audio_track(track_id: TrackId, node_id: PatchNodeId, target: BusTarget) -> Track {
    let patch = PatchGraph::new(PatchNode {
        id: node_id,
        kind: NodeKindId::new(NODE_KIND_OUTPUT).expect("output kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    Track {
        id: track_id,
        name: NonEmptyString::new("音频轨").expect("track name"),
        color_index: 0,
        mute: false,
        solo: false,
        sends: BTreeMap::new(),
        record_arm: Default::default(),
        patch,
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: Default::default(),
        output_target: target,
        gain_db: GainDb::new(0.0).expect("gain"),
        pan: Pan::new(0.0).expect("pan"),
        extra_fields: BTreeMap::new(),
    }
}

fn build_group_bus(bus_id: BusId, node_id: PatchNodeId, target: BusTarget) -> MixerBus {
    let fx_chain = PatchGraph::new(PatchNode {
        id: node_id,
        kind: NodeKindId::new(NODE_KIND_OUTPUT).expect("output kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    MixerBus {
        id: bus_id,
        name: NonEmptyString::new("编组总线").expect("bus name"),
        kind: BusKind::Group,
        gain_db: GainDb::new(0.0).expect("gain"),
        pan: Pan::new(0.0).expect("pan"),
        mute: false,
        solo: false,
        fx_chain,
        output_target: target,
        extra_fields: BTreeMap::new(),
    }
}

#[test]
fn m2_audio_elastic_warp_and_fade_wired_into_compile_render_plan() {
    let sr = SampleRate::new(48_000).expect("sr");
    let registry = DspNodeRegistry::new();
    let frame_count = 48_000usize;
    let mut left = Vec::with_capacity(frame_count);
    let mut right = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        let t = i as f32 / 48_000.0;
        let s = (TAU * 330.0 * t).sin() * 0.5;
        left.push(s);
        right.push(s * 0.9);
    }

    let asset_id = AudioAssetId::new(100);
    let clip_id = AudioClipId::new(200);
    let track_id = TrackId::new(1);

    let mut assets = AudioAssetStore::new();
    assets.insert(Arc::new(DecodedAudioAsset::from_stereo_samples(
        asset_id,
        sr.get(),
        2,
        left,
        right,
        0x1234,
    )));

    let mut project = Project::new(
        NonEmptyString::new("弹性测试").expect("project name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
        ),
    );
    project.id_allocator.ensure_above(500).expect("alloc");
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("测试音").expect("name"),
            relative_path: "test.wav".to_string(),
            sample_rate_hz: sr.get(),
            channels: 2,
            frame_count: frame_count as u64,
            content_fnv1a_64: 0x1234,
            extra_fields: BTreeMap::new(),
        },
    );
    let mut track = build_audio_track(track_id, PatchNodeId::new(10), BusTarget::Master);
    track.audio_clips.insert(
        clip_id,
        AudioClip {
            id: clip_id,
            asset_id,
            name: NonEmptyString::new("片段").expect("clip name"),
            start: Tick::new(0),
            duration: TickDuration::new(1920).expect("dur"),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).expect("gain"),
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: AudioStretchMode::Off,
            stretch_ratio_milli: StretchRatioMilli::default(),
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(track_id, track);

    let baseline_plan = CompiledRenderPlan::compile_with_assets(
        &Arc::new(project.clone()),
        sr,
        RenderSeed::new(7),
        &registry,
        &assets,
    )
    .expect("baseline plan");

    let mut elastic_project = project.clone();
    let _ = apply_audio_elastic_command(
        &mut elastic_project,
        &AudioElasticCommand::UpsertWarpMarker {
            track_id,
            clip_id,
            marker: WarpMarker::new(WarpMarkerId::new(1), 12_000, Tick::new(600), 15_000),
        },
    )
    .expect("warp marker");
    let _ = apply_audio_elastic_command(
        &mut elastic_project,
        &AudioElasticCommand::SetClipFade {
            track_id,
            clip_id,
            envelope: ClipFadeEnvelope::new(
                240,
                240,
                AudioFadeCurve::EqualPower,
                AudioFadeCurve::EqualPower,
                FadeCurvature::new(0.2).expect("curv"),
                FadeCurvature::new(-0.2).expect("curv"),
            ),
        },
    )
    .expect("fade envelope");

    let mut elastic_plan = CompiledRenderPlan::compile_with_assets(
        &Arc::new(elastic_project),
        sr,
        RenderSeed::new(7),
        &registry,
        &assets,
    )
    .expect("elastic plan");

    let mut base_plan = baseline_plan;
    let mut base_kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut elastic_kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut base_out = BlockOutput::zeroed();
    let mut elastic_out = BlockOutput::zeroed();

    let mut peak = 0.0_f32;
    let mut max_diff = 0.0_f32;
    for _ in 0..80 {
        assert_no_alloc(|| {
            base_kernel.process_block(&mut base_plan, true, &[], &mut base_out);
            elastic_kernel.process_block(&mut elastic_plan, true, &[], &mut elastic_out);
        });
        for i in 0..BLOCK_FRAMES {
            assert!(elastic_out.left[i].is_finite());
            assert!(elastic_out.right[i].is_finite());
            peak = peak
                .max(elastic_out.left[i].abs())
                .max(elastic_out.right[i].abs());
            max_diff = max_diff.max((elastic_out.left[i] - base_out.left[i]).abs());
        }
    }

    assert!(
        peak > 0.05,
        "elastic output should be clearly audible, got peak={peak}"
    );
    assert!(
        max_diff > 1e-3,
        "elastic warp+fade plan must diverge from unwarped baseline, got max_diff={max_diff}"
    );
}

#[test]
fn m2_group_bus_mix_adapter_wired_into_compile_and_kernel() {
    let sr = SampleRate::new(48_000).expect("sr");
    let registry = DspNodeRegistry::new();
    let frame_count = 24_000usize;
    let left: Vec<f32> = (0..frame_count)
        .map(|i| (TAU * 220.0 * (i as f32 / 48_000.0)).sin() * 0.45)
        .collect();
    let right = left.clone();

    let asset_id = AudioAssetId::new(101);
    let clip_id = AudioClipId::new(201);
    let track_id = TrackId::new(1);
    let bus_id = BusId::new(50);

    let mut assets = AudioAssetStore::new();
    assets.insert(Arc::new(DecodedAudioAsset::from_stereo_samples(
        asset_id,
        sr.get(),
        2,
        left,
        right,
        0x5678,
    )));

    let mut project = Project::new(
        NonEmptyString::new("编组总线测试").expect("project name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
        ),
    );
    project.id_allocator.ensure_above(500).expect("alloc");
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("编组采样").expect("name"),
            relative_path: "group.wav".to_string(),
            sample_rate_hz: sr.get(),
            channels: 2,
            frame_count: frame_count as u64,
            content_fnv1a_64: 0x5678,
            extra_fields: BTreeMap::new(),
        },
    );
    project.buses.insert(
        bus_id,
        build_group_bus(bus_id, PatchNodeId::new(20), BusTarget::Master),
    );
    let mut track = build_audio_track(track_id, PatchNodeId::new(10), BusTarget::Bus(bus_id));
    track.audio_clips.insert(
        clip_id,
        AudioClip {
            id: clip_id,
            asset_id,
            name: NonEmptyString::new("编组片段").expect("clip"),
            start: Tick::new(0),
            duration: TickDuration::new(960).expect("dur"),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).expect("gain"),
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: AudioStretchMode::Off,
            stretch_ratio_milli: StretchRatioMilli::default(),
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(track_id, track);

    let mut plan = CompiledRenderPlan::compile_with_assets(
        &Arc::new(project),
        sr,
        RenderSeed::new(11),
        &registry,
        &assets,
    )
    .expect("group bus plan");

    assert!(plan.group_bus_adapter().is_some());
    assert!(plan.uses_group_bus_fast_path());

    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut out = BlockOutput::zeroed();
    let mut peak_before = 0.0_f32;
    for _ in 0..40 {
        assert_no_alloc(|| {
            kernel.process_block(&mut plan, true, &[], &mut out);
        });
        for i in 0..BLOCK_FRAMES {
            peak_before = peak_before.max(out.left[i].abs()).max(out.right[i].abs());
        }
    }
    assert!(
        peak_before > 0.1,
        "group bus output must be audible, got {peak_before}"
    );
    assert!(
        plan.bus_meters()
            .any(|m| m.peak_l > 0.05 || m.peak_r > 0.05)
    );

    assert!(plan.set_bus_gain_pan(bus_id, -18.0, 0.0));
    let mut peak_after = 0.0_f32;
    for b in 0..40 {
        assert_no_alloc(|| {
            kernel.process_block(&mut plan, true, &[], &mut out);
        });
        if b >= 20 {
            for i in 0..BLOCK_FRAMES {
                peak_after = peak_after.max(out.left[i].abs()).max(out.right[i].abs());
            }
        }
    }
    assert!(
        peak_after < peak_before * 0.35,
        "group bus gain attenuation should apply through adapter: before={peak_before}, after={peak_after}"
    );
}

#[test]
fn m2_demo_project_group_bus_validated_and_audible() {
    let sr = SampleRate::new(48_000).expect("sr");
    let registry = DspNodeRegistry::new();
    let project = build_demo_project().expect("demo project");
    let mut plan =
        CompiledRenderPlan::compile(&project, sr, RenderSeed::new(1), &registry).expect("plan");
    assert!(plan.group_bus_adapter().is_some());

    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut out = BlockOutput::zeroed();
    let mut peak = 0.0_f32;
    for _ in 0..375 {
        kernel.process_block(&mut plan, true, &[], &mut out);
        for i in 0..BLOCK_FRAMES {
            peak = peak.max(out.left[i].abs()).max(out.right[i].abs());
        }
    }
    let peak_dbfs = 20.0 * f64::from(peak.max(1e-9)).log10();
    assert!(
        peak_dbfs > -30.0,
        "demo project playback must be clearly above -50 dB gate, got {peak_dbfs:.2} dBFS"
    );
}
