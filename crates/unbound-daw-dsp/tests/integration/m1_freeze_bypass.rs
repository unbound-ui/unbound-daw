use std::sync::Arc;

use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::id::{AudioAssetId, TrackId};
use unbound_daw_core::model::{BusSend, GainDb, Pan, Project, SendTap};
use unbound_daw_core::patch::{FiniteF64, ParamKey, ParamValue};
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::{
    AudioAssetStore, BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DspNodeRegistry,
    FreezeRenderConfig, OfflineRenderer, RenderKernel, RenderSeed, build_demo_project,
    decode_audio_asset_wav_bytes, render_track_freeze,
};

fn build_headroom_demo_project() -> (Arc<Project>, TrackId) {
    let mut project = (*build_demo_project().unwrap()).clone();
    let track_id = project
        .tracks
        .values()
        .find(|t| !t.sends.is_empty() && t.patch.nodes.len() >= 2)
        .or_else(|| project.tracks.values().next())
        .unwrap()
        .id;
    let track = project.tracks.get_mut(&track_id).unwrap();
    let out_id = track.patch.output_node;
    if let Some(out_node) = track.patch.nodes.get_mut(&out_id) {
        out_node.params.insert(
            ParamKey::new("gain_db").unwrap(),
            ParamValue::Float(FiniteF64::new(-12.0).unwrap()),
        );
    }
    (Arc::new(project), track_id)
}

fn freeze_track(
    project: &Arc<Project>,
    track_id: TrackId,
    sr: SampleRate,
    seed: RenderSeed,
    registry: &DspNodeRegistry,
) -> (Arc<Project>, AudioAssetStore, u64) {
    let mut assets = AudioAssetStore::new();
    let mut freeze_cfg = FreezeRenderConfig::new(AudioAssetId::new(7001));
    freeze_cfg.sample_rate = sr;
    freeze_cfg.seed = seed;
    freeze_cfg.tail_seconds = 1.0;

    let rendered = render_track_freeze(project, track_id, &freeze_cfg, registry, &assets).unwrap();
    let decoded =
        decode_audio_asset_wav_bytes(rendered.asset_meta.asset_id, &rendered.wav_bytes).unwrap();
    assets.insert(Arc::new(decoded));

    let mut frozen_proj = (**project).clone();
    frozen_proj.tracks.get_mut(&track_id).unwrap().freeze_state =
        TrackFreezeState::Frozen(rendered.asset_meta.clone());
    (
        Arc::new(frozen_proj),
        assets,
        rendered.asset_meta.frame_count,
    )
}

fn max_stereo_diff(a_l: &[f32], a_r: &[f32], b_l: &[f32], b_r: &[f32]) -> f32 {
    let len = a_l.len().min(a_r.len()).min(b_l.len()).min(b_r.len());
    let mut max_diff = 0.0_f32;
    for i in 0..len {
        max_diff = max_diff
            .max((a_l[i] - b_l[i]).abs())
            .max((a_r[i] - b_r[i]).abs());
    }
    max_diff
}

#[test]
fn frozen_track_matches_unfrozen_acoustically_and_skips_dsp_nodes() {
    let (project, track_id) = build_headroom_demo_project();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0x55AA_1234);

    let (frozen_project, assets, frozen_frames) =
        freeze_track(&project, track_id, sr, seed, &registry);
    let end_frame = SampleFrame::new(frozen_frames.min(36_000));

    let unfrozen_plan =
        CompiledRenderPlan::compile_with_assets(&project, sr, seed, &registry, &assets).unwrap();
    let orig_active_nodes = unfrozen_plan.track_active_dsp_nodes(track_id).unwrap();
    let orig_total_nodes = unfrozen_plan.total_active_track_dsp_nodes();
    assert!(orig_active_nodes > 0);
    assert_eq!(unfrozen_plan.track_is_frozen_bypass(track_id), Some(false));
    assert_eq!(unfrozen_plan.frozen_bypass_track_count(), 0);

    let frozen_plan =
        CompiledRenderPlan::compile_with_assets(&frozen_project, sr, seed, &registry, &assets)
            .unwrap();
    assert_eq!(frozen_plan.track_is_frozen_bypass(track_id), Some(true));
    assert_eq!(frozen_plan.track_active_dsp_nodes(track_id), Some(0));
    assert_eq!(frozen_plan.track_compiled_node_count(track_id), Some(0));
    assert_eq!(
        frozen_plan.track_scheduled_midi_event_count(track_id),
        Some(0)
    );
    assert_eq!(frozen_plan.frozen_bypass_track_count(), 1);
    assert_eq!(
        frozen_plan.total_active_track_dsp_nodes(),
        orig_total_nodes - orig_active_nodes
    );

    let unfrozen_buf = OfflineRenderer::render_buffer_with_assets(
        &project,
        sr,
        seed,
        SampleFrame::ZERO,
        end_frame,
        &registry,
        &assets,
    )
    .unwrap();
    let frozen_buf = OfflineRenderer::render_buffer_with_assets(
        &frozen_project,
        sr,
        seed,
        SampleFrame::ZERO,
        end_frame,
        &registry,
        &assets,
    )
    .unwrap();

    assert!(unfrozen_buf.report.peak_abs > 0.01);
    let diff = max_stereo_diff(
        &unfrozen_buf.left,
        &unfrozen_buf.right,
        &frozen_buf.left,
        &frozen_buf.right,
    );
    assert!(
        diff <= 1e-6,
        "frozen vs unfrozen max_abs_diff exceeded 1e-6: {diff}"
    );
}

#[test]
fn frozen_track_preserves_post_fader_gain_pan_mute_solo_and_sends() {
    let (base_arc, track_id) = build_headroom_demo_project();
    let mut base = (*base_arc).clone();
    let bus_id = *base.buses.keys().next().unwrap();
    let send_id = if let Some(&existing) = base.tracks[&track_id].sends.keys().next() {
        existing
    } else {
        let id = base.id_allocator.allocate_send().unwrap();
        base.tracks.get_mut(&track_id).unwrap().sends.insert(
            id,
            BusSend {
                id,
                target_bus: bus_id,
                gain_db: GainDb::new(-6.0).unwrap(),
                tap: SendTap::PostFader,
                enabled: true,
                extra_fields: Default::default(),
            },
        );
        id
    };
    let project = Arc::new(base);

    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xBEEF_9901);

    let (base_frozen, assets, frozen_frames) =
        freeze_track(&project, track_id, sr, seed, &registry);
    let end_frame = SampleFrame::new(frozen_frames.min(24_000));

    let apply_mix = |src: &Project,
                     gain_db: f64,
                     pan: f64,
                     mute: bool,
                     solo: bool,
                     tap: SendTap|
     -> Arc<Project> {
        let mut p = src.clone();
        let track = p.tracks.get_mut(&track_id).unwrap();
        track.gain_db = GainDb::new(gain_db).unwrap();
        track.pan = Pan::new(pan).unwrap();
        track.mute = mute;
        track.solo = solo;
        let send = track.sends.get_mut(&send_id).unwrap();
        send.tap = tap;
        send.gain_db = GainDb::new(-4.0).unwrap();
        send.enabled = true;
        Arc::new(p)
    };

    let cases = [
        (-9.0, -0.75, false, false, SendTap::PostFader),
        (-2.0, 0.8, false, true, SendTap::PreFader),
        (-3.0, 0.0, true, false, SendTap::PostFader),
    ];

    for (gain_db, pan, mute, solo, tap) in cases {
        let u_proj = apply_mix(&project, gain_db, pan, mute, solo, tap);
        let f_proj = apply_mix(&base_frozen, gain_db, pan, mute, solo, tap);

        let f_plan =
            CompiledRenderPlan::compile_with_assets(&f_proj, sr, seed, &registry, &assets).unwrap();
        assert_eq!(f_plan.track_is_frozen_bypass(track_id), Some(true));
        assert_eq!(f_plan.track_active_dsp_nodes(track_id), Some(0));

        let u_buf = OfflineRenderer::render_buffer_with_assets(
            &u_proj,
            sr,
            seed,
            SampleFrame::ZERO,
            end_frame,
            &registry,
            &assets,
        )
        .unwrap();
        let f_buf = OfflineRenderer::render_buffer_with_assets(
            &f_proj,
            sr,
            seed,
            SampleFrame::ZERO,
            end_frame,
            &registry,
            &assets,
        )
        .unwrap();

        let diff = max_stereo_diff(&u_buf.left, &u_buf.right, &f_buf.left, &f_buf.right);
        assert!(
            diff <= 1e-6,
            "mix case ({gain_db}, {pan}, {mute}, {solo}, {tap:?}) diff={diff}"
        );
    }

    let mut muted_all = (*base_frozen).clone();
    for track in muted_all.tracks.values_mut() {
        track.mute = true;
    }
    let silent_buf = OfflineRenderer::render_buffer_with_assets(
        &Arc::new(muted_all),
        sr,
        seed,
        SampleFrame::ZERO,
        end_frame,
        &registry,
        &assets,
    )
    .unwrap();
    assert_eq!(silent_buf.report.peak_abs, 0.0);
}

#[test]
fn frozen_track_missing_asset_or_corrupt_meta_falls_back_safely() {
    let (project, track_id) = build_headroom_demo_project();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xCAFE_0042);

    let (frozen_project, assets, frozen_frames) =
        freeze_track(&project, track_id, sr, seed, &registry);
    let end_frame = SampleFrame::new(frozen_frames.min(16_000));

    let empty_store = AudioAssetStore::new();
    let missing_plan =
        CompiledRenderPlan::compile_with_assets(&frozen_project, sr, seed, &registry, &empty_store)
            .unwrap();
    assert_eq!(missing_plan.track_is_frozen_bypass(track_id), Some(false));
    assert!(missing_plan.track_active_dsp_nodes(track_id).unwrap() > 0);

    let mut bad_meta_proj = (*frozen_project).clone();
    if let TrackFreezeState::Frozen(meta) = &mut bad_meta_proj
        .tracks
        .get_mut(&track_id)
        .unwrap()
        .freeze_state
    {
        meta.frame_count = meta.frame_count.saturating_add(123);
    }
    let bad_meta_arc = Arc::new(bad_meta_proj);
    let fallback_plan =
        CompiledRenderPlan::compile_with_assets(&bad_meta_arc, sr, seed, &registry, &assets)
            .unwrap();
    assert_eq!(fallback_plan.track_is_frozen_bypass(track_id), Some(false));
    assert!(fallback_plan.track_active_dsp_nodes(track_id).unwrap() > 0);

    let unfrozen_buf = OfflineRenderer::render_buffer_with_assets(
        &project,
        sr,
        seed,
        SampleFrame::ZERO,
        end_frame,
        &registry,
        &assets,
    )
    .unwrap();
    let fallback_buf = OfflineRenderer::render_buffer_with_assets(
        &bad_meta_arc,
        sr,
        seed,
        SampleFrame::ZERO,
        end_frame,
        &registry,
        &assets,
    )
    .unwrap();
    assert_eq!(
        max_stereo_diff(
            &unfrozen_buf.left,
            &unfrozen_buf.right,
            &fallback_buf.left,
            &fallback_buf.right,
        ),
        0.0
    );
}

#[test]
fn frozen_track_paused_outputs_silence_and_resampled_playback_succeeds() {
    let (project, track_id) = build_headroom_demo_project();
    let registry = DspNodeRegistry::new();
    let sr_48k = SampleRate::new(48_000).unwrap();
    let sr_44k = SampleRate::new(44_100).unwrap();
    let seed = RenderSeed::new(0x1122_3344);

    let (frozen_project, assets, _) = freeze_track(&project, track_id, sr_48k, seed, &registry);

    let mut solo_frozen = (*frozen_project).clone();
    for (&id, track) in &mut solo_frozen.tracks {
        track.mute = id != track_id;
    }
    let solo_arc = Arc::new(solo_frozen);

    let mut plan =
        CompiledRenderPlan::compile_with_assets(&solo_arc, sr_48k, seed, &registry, &assets)
            .unwrap();
    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut block = BlockOutput::zeroed();
    kernel.process_block(&mut plan, false, &[], &mut block);
    for i in 0..BLOCK_FRAMES {
        assert_eq!(block.left[i], 0.0);
        assert_eq!(block.right[i], 0.0);
    }

    let resampled_plan =
        CompiledRenderPlan::compile_with_assets(&solo_arc, sr_44k, seed, &registry, &assets)
            .unwrap();
    assert_eq!(resampled_plan.track_is_frozen_bypass(track_id), Some(true));
    assert_eq!(resampled_plan.track_active_dsp_nodes(track_id), Some(0));

    let resampled_buf = OfflineRenderer::render_buffer_with_assets(
        &solo_arc,
        sr_44k,
        seed,
        SampleFrame::ZERO,
        SampleFrame::new(8_192),
        &registry,
        &assets,
    )
    .unwrap();
    assert_eq!(resampled_buf.report.nan_inf_count, 0);
    assert!(resampled_buf.report.peak_abs > 0.01);
}
