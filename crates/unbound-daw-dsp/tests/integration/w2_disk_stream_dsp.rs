use std::collections::BTreeMap;
use std::time::Instant;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::disk_stream_cache::{
    MAX_CONCURRENT_TRACK_STREAMS, MemoryWatermarkPolicy, PrefetchWindowPolicy, STREAM_BLOCK_FRAMES,
};
use unbound_daw_core::peak_pyramid::{
    PEAK_LOD_BUCKET_SIZES, PEAK_LOD_LEVELS, PeakContentFingerprint, PeakLodBucket,
    query_peak_columns_into,
};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::disk_stream_engine_dsp::{
    DiskStreamAssetBacking, DiskStreamPlaybackEngine, DiskStreamTrackSpec,
    load_or_rebuild_peak_pyramid, peak_pyramid_to_legacy_waveform_peaks,
    render_disk_stream_offline_reference,
};
use unbound_daw_dsp::stream_prefetch_dsp::RtStreamAdapterConfig;

fn synthesize_track_asset(
    asset_id: u64,
    total_frames: usize,
    freq_hz: f32,
) -> DiskStreamAssetBacking {
    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    for i in 0..total_frames {
        let t = i as f32 / 48_000.0;
        let phase = std::f32::consts::TAU * freq_hz * t;
        let l = phase.sin() * 0.006;
        let r = (phase + 0.35).sin() * 0.006;
        left.push(l);
        right.push(r);
    }
    DiskStreamAssetBacking::from_stereo_vecs(asset_id, 48_000, left, right)
}

#[test]
fn hundred_twenty_eight_tracks_prefetch_zero_underrun_rt_zero_alloc_and_offline_parity() {
    let track_count = MAX_CONCURRENT_TRACK_STREAMS;
    let total_frames = STREAM_BLOCK_FRAMES * 6;
    let mut sources = BTreeMap::new();
    let mut specs = Vec::with_capacity(track_count);

    for idx in 0..track_count {
        let asset_id = (idx as u64) + 1;
        let freq = 110.0 + (idx as f32) * 3.5;
        sources.insert(
            asset_id,
            synthesize_track_asset(asset_id, total_frames, freq),
        );
        let mut spec = DiskStreamTrackSpec::new((idx as u32) + 1, asset_id, total_frames as u64);
        spec.gain_linear = 0.85;
        spec.pan = ((idx % 9) as f32 - 4.0) * 0.2;
        spec.marker_frames.push((STREAM_BLOCK_FRAMES * 4) as u64);
        specs.push(spec);
    }

    let watermark = MemoryWatermarkPolicy::new(16 * 1024 * 1024, 24 * 1024 * 1024)
        .expect("valid watermark policy");
    let prefetch = PrefetchWindowPolicy {
        block_frames: STREAM_BLOCK_FRAMES as u64,
        lookahead_blocks: 4,
        preroll_blocks: 2,
        max_requests_per_tick: MAX_CONCURRENT_TRACK_STREAMS * 4,
    };
    let adapter_cfg = RtStreamAdapterConfig {
        block_frames: STREAM_BLOCK_FRAMES,
        ring_slots: 6,
        preroll_slots: 4,
        crossfade_frames: 32,
        underrun_fade_frames: 32,
    };

    let mut engine = DiskStreamPlaybackEngine::new(
        48_000,
        BLOCK_FRAMES,
        watermark,
        prefetch,
        adapter_cfg,
        &specs,
    )
    .expect("create 128-track engine");

    let pump0 = engine.pump_prefetch_tick(&sources);
    assert!(pump0.blocks_pushed_to_rt >= track_count);
    assert!(pump0.preroll_blocks_registered >= track_count);

    let render_blocks = 64usize;
    let total_render_frames = render_blocks * BLOCK_FRAMES;
    let mut rt_all_l = vec![0.0_f32; total_render_frames];
    let mut rt_all_r = vec![0.0_f32; total_render_frames];
    let mut block_l = [0.0_f32; BLOCK_FRAMES];
    let mut block_r = [0.0_f32; BLOCK_FRAMES];

    for blk in 0..render_blocks {
        if blk % 8 == 0 {
            let _ = engine.pump_prefetch_tick(&sources);
        }
        let snap = assert_no_alloc(|| engine.render_rt_block(&mut block_l, &mut block_r));
        assert_eq!(snap.total_underrun_events, 0);
        assert_eq!(snap.frames_underrun, 0);
        assert_eq!(snap.active_track_count, track_count);
        assert!(snap.resident_bytes <= watermark.hard_watermark_bytes);

        let dst_start = blk * BLOCK_FRAMES;
        rt_all_l[dst_start..dst_start + BLOCK_FRAMES].copy_from_slice(&block_l);
        rt_all_r[dst_start..dst_start + BLOCK_FRAMES].copy_from_slice(&block_r);
        engine.advance_scheduler(BLOCK_FRAMES as u64);
    }

    let (off_l, off_r) =
        render_disk_stream_offline_reference(&sources, &specs, 0, total_render_frames);
    let mut max_abs_diff = 0.0_f32;
    let mut peak_signal = 0.0_f32;
    for i in 0..total_render_frames {
        assert!(rt_all_l[i].is_finite());
        assert!(rt_all_r[i].is_finite());
        peak_signal = peak_signal.max(rt_all_l[i].abs()).max(rt_all_r[i].abs());
        max_abs_diff = max_abs_diff
            .max((rt_all_l[i] - off_l[i]).abs())
            .max((rt_all_r[i] - off_r[i]).abs());
    }
    assert!(peak_signal > 0.01);
    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline max_abs_diff exceeded 1e-6: {max_abs_diff}"
    );

    let seek_hits = assert_no_alloc(|| engine.request_seek_all((STREAM_BLOCK_FRAMES * 4) as u64));
    assert_eq!(seek_hits, track_count);
    let post_seek = assert_no_alloc(|| engine.render_rt_block(&mut block_l, &mut block_r));
    assert_eq!(post_seek.total_underrun_events, 0);
    assert!(post_seek.frames_from_preroll > 0);
}

#[test]
fn multi_level_zoom_peak_query_zero_stutter_and_corrupted_cache_self_heal() {
    let total_frames = 262_144usize;
    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    for i in 0..total_frames {
        let t = i as f32 / 48_000.0;
        let env = (0.3 + 0.7 * (std::f32::consts::TAU * 0.5 * t).sin().abs()).min(1.0);
        left.push((std::f32::consts::TAU * 220.0 * t).sin() * env * 0.8);
        right.push((std::f32::consts::TAU * 330.0 * t).cos() * env * 0.75);
    }

    let fp = PeakContentFingerprint {
        content_hash_fnv1a: 0x0123_4567_89ab_cdef,
        source_file_bytes: (total_frames * 8) as u64,
        source_mtime_secs: 1_760_200_000,
    };

    let initial = load_or_rebuild_peak_pyramid(None, fp, 48_000, 2, &left, &right)
        .expect("build initial peak pyramid");
    assert!(initial.rebuilt);
    assert!(initial.chunks_processed >= 4);

    let hit = load_or_rebuild_peak_pyramid(
        Some(&initial.encoded_udpeak_v1),
        fp,
        48_000,
        2,
        &left,
        &right,
    )
    .expect("cache hit");
    assert!(!hit.rebuilt);
    assert_eq!(hit.pyramid, initial.pyramid);

    let mut corrupted = initial.encoded_udpeak_v1.clone();
    let mid = corrupted.len() / 2;
    corrupted[mid] ^= 0x5A;
    let healed = load_or_rebuild_peak_pyramid(Some(&corrupted), fp, 48_000, 2, &left, &right)
        .expect("self-heal corrupted udpeak");
    assert!(healed.rebuilt);
    assert!(healed.heal_reason.is_some());
    assert_eq!(healed.pyramid, initial.pyramid);
    assert_eq!(healed.udpeak_crc32, initial.udpeak_crc32);

    let legacy = peak_pyramid_to_legacy_waveform_peaks(&healed.pyramid);
    assert_eq!(legacy.levels.len(), 4);
    assert_eq!(legacy.source_frame_count, total_frames as u64);

    let pixel_cols = 256usize;
    let mut scratch = Vec::with_capacity(pixel_cols);
    let mut seen_levels = [false; PEAK_LOD_LEVELS];
    let query_start = Instant::now();
    for (tier, &bucket_size) in PEAK_LOD_BUCKET_SIZES.iter().enumerate() {
        let span = u64::from(bucket_size) * (pixel_cols as u64);
        let stats = query_peak_columns_into(&healed.pyramid, 0, span, pixel_cols, &mut scratch);
        assert_eq!(stats.selected_level, tier);
        assert_eq!(stats.columns_written, pixel_cols);
        assert!(stats.buckets_visited <= pixel_cols * 9);
        seen_levels[tier] = true;
    }
    let elapsed_ms = query_start.elapsed().as_millis();
    assert!(seen_levels.iter().all(|&ok| ok));
    assert!(
        elapsed_ms < 250,
        "multi-level peak query took {elapsed_ms}ms"
    );
    let _ = PeakLodBucket::SILENCE;
}
