use std::collections::BTreeMap;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::create_disk_stream_rt_channel;
use unbound_daw_core::disk_stream_cache::{
    MAX_CONCURRENT_TRACK_STREAMS, MemoryWatermarkPolicy, PrefetchWindowPolicy, STREAM_BLOCK_FRAMES,
};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::disk_stream_engine_dsp::{
    DiskStreamAssetBacking, DiskStreamPlaybackEngine, DiskStreamTrackSpec,
    TRACK_STREAM_STATUS_READY,
};
use unbound_daw_dsp::stream_prefetch_dsp::RtStreamAdapterConfig;

#[test]
fn disk_stream_rt_channel_zero_alloc_and_telemetry_flow() {
    let track_count = 32usize;
    let total_frames = STREAM_BLOCK_FRAMES * 4;
    let mut sources = BTreeMap::new();
    let mut specs = Vec::with_capacity(track_count);

    for idx in 0..track_count {
        let asset_id = (idx as u64) + 1;
        let mut left = Vec::with_capacity(total_frames);
        let mut right = Vec::with_capacity(total_frames);
        for f in 0..total_frames {
            let s = ((f as f32) * 0.02 * ((idx + 1) as f32)).sin() * 0.02;
            left.push(s);
            right.push(s * 0.9);
        }
        sources.insert(
            asset_id,
            DiskStreamAssetBacking::from_stereo_vecs(asset_id, 48_000, left, right),
        );
        specs.push(DiskStreamTrackSpec::new(
            (idx as u32) + 1,
            asset_id,
            total_frames as u64,
        ));
    }

    let watermark = MemoryWatermarkPolicy::new(8 * 1024 * 1024, 16 * 1024 * 1024).expect("policy");
    let prefetch = PrefetchWindowPolicy::default();
    let adapter_cfg = RtStreamAdapterConfig::default();

    let mut engine = DiskStreamPlaybackEngine::new(
        48_000,
        BLOCK_FRAMES,
        watermark,
        prefetch,
        adapter_cfg,
        &specs,
    )
    .expect("create engine");
    let _ = engine.pump_prefetch_tick(&sources);

    let (mut rt_proc, mut ui_rx) = create_disk_stream_rt_channel(Box::new(engine));
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    for _ in 0..16 {
        let snap = assert_no_alloc(|| rt_proc.process_rt_block(&mut out_l, &mut out_r));
        assert_eq!(snap.total_underrun_events, 0);
        assert_eq!(snap.active_track_count, track_count);
    }

    let latest = ui_rx.pull_latest();
    assert_eq!(rt_proc.published_blocks(), 16);
    assert_eq!(latest.frames_rendered, (16 * BLOCK_FRAMES) as u64);
    assert_eq!(latest.total_underrun_events, 0);
    assert_eq!(latest.track_status[0], TRACK_STREAM_STATUS_READY);
    assert!(latest.track_status[MAX_CONCURRENT_TRACK_STREAMS - 1] == 0);
}
