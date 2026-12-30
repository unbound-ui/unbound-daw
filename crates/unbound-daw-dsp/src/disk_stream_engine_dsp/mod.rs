use std::collections::BTreeMap;
use std::sync::Arc;

use thiserror::Error;
use unbound_daw_core::audio_clip::{
    WAVEFORM_PYRAMID_BUCKET_SIZES, WaveformPeakBucket, WaveformPeakLevel, WaveformPeaks,
};
use unbound_daw_core::disk_stream_bridge::{
    UdpeakCacheVerifyOutcome, UdpeakRebuildReason, fnv1a_64_bytes, verify_udpeak_payload,
};
use unbound_daw_core::disk_stream_cache::{
    BoundedBlockCache, CacheLookupOutcome, CacheMetrics, DiskStreamCacheError,
    MAX_CONCURRENT_TRACK_STREAMS, MemoryWatermarkPolicy, PrefetchWindowPolicy,
    PrefetchWindowScheduler, STREAM_BLOCK_BYTES_STEREO_F32, STREAM_BLOCK_FRAMES, StreamBlockKey,
    TrackStreamCursor,
};
use unbound_daw_core::peak_pyramid::{
    DEFAULT_MAX_UDPEAK_BYTES, PeakContentFingerprint, PeakPyramid, PeakPyramidError, crc32_ieee,
    encode_udpeak_v1,
};

use crate::peak_builder_dsp::{
    DEFAULT_PEAK_CHUNK_FRAMES, IncrementalPeakBuilder, PeakBuilderConfig, PeakBuilderError,
};
use crate::plan::equal_power_pan_gains;
use crate::smoother::DENORMAL_FLUSH_THRESHOLD;
use crate::stream_prefetch_dsp::{
    RtStreamAdapterConfig, RtStreamPrefetchAdapter, SeekOutcome, StreamAdapterError,
};

pub const TRACK_STREAM_STATUS_IDLE: u8 = 0;
pub const TRACK_STREAM_STATUS_READY: u8 = 1;
pub const TRACK_STREAM_STATUS_PREFETCHING: u8 = 2;
pub const TRACK_STREAM_STATUS_UNDERRUN: u8 = 3;

#[derive(Debug, Error)]
pub enum DiskStreamEngineError {
    #[error(transparent)]
    Cache(#[from] DiskStreamCacheError),
    #[error(transparent)]
    Adapter(#[from] StreamAdapterError),
    #[error(transparent)]
    PeakBuilder(#[from] PeakBuilderError),
    #[error(transparent)]
    PeakPyramid(#[from] PeakPyramidError),
    #[error("流式音轨数量 {count} 超过上限 {max_tracks}")]
    TooManyTracks { count: usize, max_tracks: usize },
    #[error("流式渲染单块帧数必须大于零")]
    InvalidBlockFrames,
}

#[derive(Debug, Clone)]
pub struct DiskStreamAssetBacking {
    pub asset_id: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub left: Arc<[f32]>,
    pub right: Arc<[f32]>,
}

impl DiskStreamAssetBacking {
    #[must_use]
    pub fn from_stereo_vecs(
        asset_id: u64,
        sample_rate_hz: u32,
        left: Vec<f32>,
        right: Vec<f32>,
    ) -> Self {
        let len = left.len().min(right.len());
        let l = if left.len() == len {
            left
        } else {
            left[..len].to_vec()
        };
        let r = if right.len() == len {
            right
        } else {
            right[..len].to_vec()
        };
        Self {
            asset_id,
            sample_rate_hz,
            channels: 2,
            left: Arc::from(l),
            right: Arc::from(r),
        }
    }

    #[must_use]
    pub fn total_frames(&self) -> u64 {
        self.left.len().min(self.right.len()) as u64
    }

    #[must_use]
    pub fn slice_block(&self, block_index: u64, block_frames: usize) -> (&[f32], &[f32]) {
        let total = self.left.len().min(self.right.len());
        let start = (block_index as usize).saturating_mul(block_frames);
        if start >= total {
            return (&[], &[]);
        }
        let end = start.saturating_add(block_frames).min(total);
        (&self.left[start..end], &self.right[start..end])
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiskStreamTrackSpec {
    pub track_id: u32,
    pub asset_id: u64,
    pub total_frames: u64,
    pub gain_linear: f32,
    pub pan: f32,
    pub loop_range: Option<(u64, u64)>,
    pub marker_frames: Vec<u64>,
}

impl DiskStreamTrackSpec {
    #[must_use]
    pub fn new(track_id: u32, asset_id: u64, total_frames: u64) -> Self {
        Self {
            track_id,
            asset_id,
            total_frames,
            gain_linear: 1.0,
            pan: 0.0,
            loop_range: None,
            marker_frames: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PrefetchPumpReport {
    pub requests_planned: usize,
    pub blocks_loaded: usize,
    pub blocks_pushed_to_rt: usize,
    pub preroll_blocks_registered: usize,
    pub evicted_blocks: usize,
    pub bytes_read_from_disk: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiskStreamRtTelemetrySnapshot {
    pub sample_rate_hz: u32,
    pub active_track_count: usize,
    pub frames_rendered: u64,
    pub frames_from_stream: u64,
    pub frames_from_preroll: u64,
    pub frames_underrun: u64,
    pub total_underrun_events: u64,
    pub cache_hit_rate: f32,
    pub resident_bytes: usize,
    pub soft_watermark_bytes: usize,
    pub hard_watermark_bytes: usize,
    pub stream_bandwidth_mb_s: f32,
    pub track_status: [u8; MAX_CONCURRENT_TRACK_STREAMS],
    pub track_fill_ratio: [f32; MAX_CONCURRENT_TRACK_STREAMS],
}

impl Default for DiskStreamRtTelemetrySnapshot {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            active_track_count: 0,
            frames_rendered: 0,
            frames_from_stream: 0,
            frames_from_preroll: 0,
            frames_underrun: 0,
            total_underrun_events: 0,
            cache_hit_rate: 1.0,
            resident_bytes: 0,
            soft_watermark_bytes: MemoryWatermarkPolicy::default().soft_watermark_bytes,
            hard_watermark_bytes: MemoryWatermarkPolicy::default().hard_watermark_bytes,
            stream_bandwidth_mb_s: 0.0,
            track_status: [TRACK_STREAM_STATUS_IDLE; MAX_CONCURRENT_TRACK_STREAMS],
            track_fill_ratio: [0.0; MAX_CONCURRENT_TRACK_STREAMS],
        }
    }
}

struct TrackStreamLane {
    track_id: u32,
    asset_id: u64,
    total_frames: u64,
    gain_l: f32,
    gain_r: f32,
    ring_capacity: usize,
    next_push_block: u64,
    preroll_next_slot: usize,
    preroll_capacity: usize,
    active: bool,
    adapter: RtStreamPrefetchAdapter,
}

pub struct DiskStreamPlaybackEngine {
    sample_rate_hz: u32,
    rt_max_block_frames: usize,
    stream_block_frames: usize,
    cache: BoundedBlockCache,
    scheduler: PrefetchWindowScheduler,
    lanes: Box<[TrackStreamLane]>,
    active_lane_count: usize,
    scratch_l: Box<[f32]>,
    scratch_r: Box<[f32]>,
    last_bandwidth_mb_s: f32,
    last_telemetry: DiskStreamRtTelemetrySnapshot,
}

impl DiskStreamPlaybackEngine {
    pub fn new(
        sample_rate_hz: u32,
        rt_max_block_frames: usize,
        watermark_policy: MemoryWatermarkPolicy,
        prefetch_policy: PrefetchWindowPolicy,
        adapter_config: RtStreamAdapterConfig,
        tracks: &[DiskStreamTrackSpec],
    ) -> Result<Self, DiskStreamEngineError> {
        if rt_max_block_frames == 0 {
            return Err(DiskStreamEngineError::InvalidBlockFrames);
        }
        if tracks.len() > MAX_CONCURRENT_TRACK_STREAMS {
            return Err(DiskStreamEngineError::TooManyTracks {
                count: tracks.len(),
                max_tracks: MAX_CONCURRENT_TRACK_STREAMS,
            });
        }

        let cache = BoundedBlockCache::new(watermark_policy)?;
        let mut scheduler = PrefetchWindowScheduler::new(prefetch_policy)?;
        let mut lane_vec = Vec::with_capacity(tracks.len());

        for spec in tracks {
            let mut cursor =
                TrackStreamCursor::new(spec.track_id, spec.asset_id, 0, spec.total_frames);
            if let Some((ls, le)) = spec.loop_range {
                cursor.set_loop_range(ls, le)?;
            }
            cursor.marker_frames = spec.marker_frames.clone();
            scheduler.upsert_track(cursor)?;

            let (pan_l, pan_r) = equal_power_pan_gains(f64::from(spec.pan.clamp(-1.0, 1.0)));
            let gain = if spec.gain_linear.is_finite() {
                spec.gain_linear.clamp(0.0, 4.0)
            } else {
                0.0
            };
            let adapter = RtStreamPrefetchAdapter::new(adapter_config)?;
            lane_vec.push(TrackStreamLane {
                track_id: spec.track_id,
                asset_id: spec.asset_id,
                total_frames: spec.total_frames,
                gain_l: (f64::from(gain) * pan_l) as f32,
                gain_r: (f64::from(gain) * pan_r) as f32,
                ring_capacity: adapter_config.ring_slots.max(1),
                next_push_block: 0,
                preroll_next_slot: 0,
                preroll_capacity: adapter_config.preroll_slots.max(1),
                active: spec.total_frames > 0,
                adapter,
            });
        }

        let active_lane_count = lane_vec.iter().filter(|l| l.active).count();
        let mut initial = DiskStreamRtTelemetrySnapshot {
            sample_rate_hz: sample_rate_hz.max(8_000),
            active_track_count: active_lane_count,
            soft_watermark_bytes: watermark_policy.soft_watermark_bytes,
            hard_watermark_bytes: watermark_policy.hard_watermark_bytes,
            ..DiskStreamRtTelemetrySnapshot::default()
        };
        for (idx, lane) in lane_vec
            .iter()
            .enumerate()
            .take(MAX_CONCURRENT_TRACK_STREAMS)
        {
            initial.track_status[idx] = if lane.active {
                TRACK_STREAM_STATUS_PREFETCHING
            } else {
                TRACK_STREAM_STATUS_IDLE
            };
        }

        Ok(Self {
            sample_rate_hz: sample_rate_hz.max(8_000),
            rt_max_block_frames,
            stream_block_frames: adapter_config.block_frames.max(1),
            cache,
            scheduler,
            lanes: lane_vec.into_boxed_slice(),
            active_lane_count,
            scratch_l: vec![0.0_f32; rt_max_block_frames].into_boxed_slice(),
            scratch_r: vec![0.0_f32; rt_max_block_frames].into_boxed_slice(),
            last_bandwidth_mb_s: 0.0,
            last_telemetry: initial,
        })
    }

    #[must_use]
    pub fn cache_metrics(&self) -> CacheMetrics {
        self.cache.metrics()
    }

    #[must_use]
    pub const fn last_telemetry(&self) -> DiskStreamRtTelemetrySnapshot {
        self.last_telemetry
    }

    #[must_use]
    pub const fn active_lane_count(&self) -> usize {
        self.active_lane_count
    }

    pub fn pump_prefetch_tick(
        &mut self,
        sources: &BTreeMap<u64, DiskStreamAssetBacking>,
    ) -> PrefetchPumpReport {
        let mut report = PrefetchPumpReport::default();

        let planned = self.scheduler.plan_prefetch(&self.cache);
        report.requests_planned = planned.len();

        for req in planned {
            let Some(asset) = sources.get(&req.key.asset_id) else {
                continue;
            };
            let (sl, sr) = asset.slice_block(req.key.block_index, self.stream_block_frames);
            if sl.is_empty() || sr.is_empty() {
                continue;
            }
            let frames = sl.len().min(sr.len());
            let block_bytes = frames
                .saturating_mul(2)
                .saturating_mul(core::mem::size_of::<f32>())
                .max(STREAM_BLOCK_BYTES_STEREO_F32.min(8));
            let checksum = compute_stereo_slice_fnv1a(sl, sr);

            if let Ok(insert_outcome) = self.cache.insert(
                req.key,
                frames as u32,
                block_bytes,
                req.pin_hot_block,
                checksum,
            ) {
                report.blocks_loaded = report.blocks_loaded.saturating_add(1);
                report.evicted_blocks = report
                    .evicted_blocks
                    .saturating_add(insert_outcome.evicted_blocks);
                report.bytes_read_from_disk =
                    report.bytes_read_from_disk.saturating_add(block_bytes);
            }

            if req.pin_hot_block
                && let Some(lane) = self.lanes.iter_mut().find(|l| l.track_id == req.track_id)
            {
                let start_frame = req
                    .key
                    .block_index
                    .saturating_mul(self.stream_block_frames as u64);
                let slot = lane.preroll_next_slot % lane.preroll_capacity;
                if lane
                    .adapter
                    .register_preroll_block(slot, start_frame, sl, sr)
                {
                    lane.preroll_next_slot = lane.preroll_next_slot.saturating_add(1);
                    report.preroll_blocks_registered =
                        report.preroll_blocks_registered.saturating_add(1);
                }
            }
        }

        let block_frames_u64 = self.stream_block_frames as u64;
        for lane in self.lanes.iter_mut() {
            if !lane.active || lane.total_frames == 0 {
                continue;
            }
            let total_blocks = lane.total_frames.div_ceil(block_frames_u64);
            let Some(asset) = sources.get(&lane.asset_id) else {
                continue;
            };
            while lane.adapter.queued_blocks() < lane.ring_capacity
                && lane.next_push_block < total_blocks
            {
                let key = StreamBlockKey::new(lane.asset_id, lane.next_push_block);
                if matches!(self.cache.lookup(key), CacheLookupOutcome::Miss { .. }) {
                    let (sl, sr) =
                        asset.slice_block(lane.next_push_block, self.stream_block_frames);
                    if sl.is_empty() {
                        break;
                    }
                    let frames = sl.len().min(sr.len());
                    let block_bytes = frames
                        .saturating_mul(2)
                        .saturating_mul(core::mem::size_of::<f32>())
                        .max(8);
                    let checksum = compute_stereo_slice_fnv1a(sl, sr);
                    let _ = self
                        .cache
                        .insert(key, frames as u32, block_bytes, false, checksum);
                    report.bytes_read_from_disk =
                        report.bytes_read_from_disk.saturating_add(block_bytes);
                }
                let (sl, sr) = asset.slice_block(lane.next_push_block, self.stream_block_frames);
                if sl.is_empty() {
                    break;
                }
                let start_frame = lane.next_push_block.saturating_mul(block_frames_u64);
                if lane.adapter.push_prefetched_block(start_frame, sl, sr) {
                    lane.next_push_block = lane.next_push_block.saturating_add(1);
                    report.blocks_pushed_to_rt = report.blocks_pushed_to_rt.saturating_add(1);
                } else {
                    break;
                }
            }
        }

        let metrics = self.cache.metrics();
        let active_bytes_per_sec = (self.active_lane_count as f64)
            * f64::from(self.sample_rate_hz)
            * 2.0
            * (core::mem::size_of::<f32>() as f64);
        self.last_bandwidth_mb_s = (active_bytes_per_sec / (1024.0 * 1024.0)) as f32;
        self.last_telemetry.cache_hit_rate = metrics.hit_rate() as f32;
        self.last_telemetry.resident_bytes = metrics.resident_bytes;
        self.last_telemetry.stream_bandwidth_mb_s = self.last_bandwidth_mb_s;

        report
    }

    pub fn advance_scheduler(&mut self, delta_frames: u64) {
        self.scheduler.advance_all(delta_frames);
    }

    pub fn request_seek_all(&mut self, target_frame: u64) -> usize {
        let mut hits = 0usize;
        let block_frames_u64 = self.stream_block_frames as u64;
        for lane in self.lanes.iter_mut() {
            if !lane.active {
                continue;
            }
            if matches!(
                lane.adapter.request_seek(target_frame),
                SeekOutcome::PrerollHit { .. }
            ) {
                hits = hits.saturating_add(1);
            }
            lane.next_push_block = target_frame / block_frames_u64;
        }
        hits
    }

    pub fn render_rt_block(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> DiskStreamRtTelemetrySnapshot {
        let frames = out_l.len().min(out_r.len()).min(self.rt_max_block_frames);
        for idx in 0..frames {
            out_l[idx] = 0.0;
            out_r[idx] = 0.0;
        }

        let mut total_from_stream = 0u64;
        let mut total_from_preroll = 0u64;
        let mut total_frames_underrun = 0u64;
        let mut total_underrun_events = 0u64;

        for (lane_idx, lane) in self.lanes.iter_mut().enumerate() {
            if !lane.active {
                if lane_idx < MAX_CONCURRENT_TRACK_STREAMS {
                    self.last_telemetry.track_status[lane_idx] = TRACK_STREAM_STATUS_IDLE;
                    self.last_telemetry.track_fill_ratio[lane_idx] = 0.0;
                }
                continue;
            }

            let sl = &mut self.scratch_l[..frames];
            let sr = &mut self.scratch_r[..frames];
            let rep = lane.adapter.read_frames(sl, sr);

            for idx in 0..frames {
                out_l[idx] = sanitize_sample(out_l[idx] + sl[idx] * lane.gain_l);
                out_r[idx] = sanitize_sample(out_r[idx] + sr[idx] * lane.gain_r);
            }

            total_from_stream = total_from_stream.saturating_add(rep.frames_from_stream as u64);
            total_from_preroll = total_from_preroll.saturating_add(rep.frames_from_preroll as u64);
            total_frames_underrun =
                total_frames_underrun.saturating_add(rep.frames_underrun as u64);
            total_underrun_events = total_underrun_events.saturating_add(rep.total_underrun_events);

            if lane_idx < MAX_CONCURRENT_TRACK_STREAMS {
                let fill = (lane.adapter.queued_blocks() as f32 / lane.ring_capacity as f32)
                    .clamp(0.0, 1.0);
                self.last_telemetry.track_fill_ratio[lane_idx] = fill;
                self.last_telemetry.track_status[lane_idx] = if rep.frames_underrun > 0 {
                    TRACK_STREAM_STATUS_UNDERRUN
                } else if fill >= 0.25 {
                    TRACK_STREAM_STATUS_READY
                } else {
                    TRACK_STREAM_STATUS_PREFETCHING
                };
            }
        }

        self.last_telemetry.frames_rendered = self
            .last_telemetry
            .frames_rendered
            .saturating_add(frames as u64);
        self.last_telemetry.frames_from_stream = self
            .last_telemetry
            .frames_from_stream
            .saturating_add(total_from_stream);
        self.last_telemetry.frames_from_preroll = self
            .last_telemetry
            .frames_from_preroll
            .saturating_add(total_from_preroll);
        self.last_telemetry.frames_underrun = self
            .last_telemetry
            .frames_underrun
            .saturating_add(total_frames_underrun);
        self.last_telemetry.total_underrun_events = total_underrun_events;
        self.last_telemetry
    }
}

#[must_use]
pub fn render_disk_stream_offline_reference(
    sources: &BTreeMap<u64, DiskStreamAssetBacking>,
    tracks: &[DiskStreamTrackSpec],
    start_frame: u64,
    total_frames: usize,
) -> (Vec<f32>, Vec<f32>) {
    let mut out_l = vec![0.0_f32; total_frames];
    let mut out_r = vec![0.0_f32; total_frames];

    for spec in tracks {
        let Some(asset) = sources.get(&spec.asset_id) else {
            continue;
        };
        let (pan_l, pan_r) = equal_power_pan_gains(f64::from(spec.pan.clamp(-1.0, 1.0)));
        let gain = if spec.gain_linear.is_finite() {
            spec.gain_linear.clamp(0.0, 4.0)
        } else {
            0.0
        };
        let gain_l = (f64::from(gain) * pan_l) as f32;
        let gain_r = (f64::from(gain) * pan_r) as f32;
        let src_len = asset.left.len().min(asset.right.len());

        for idx in 0..total_frames {
            let abs_frame = (start_frame as usize).saturating_add(idx);
            if abs_frame >= src_len {
                break;
            }
            let sl = sanitize_sample(asset.left[abs_frame]);
            let sr = sanitize_sample(asset.right[abs_frame]);
            out_l[idx] = sanitize_sample(out_l[idx] + sl * gain_l);
            out_r[idx] = sanitize_sample(out_r[idx] + sr * gain_r);
        }
    }

    (out_l, out_r)
}

#[derive(Debug, Clone)]
pub struct PeakPyramidLoadReport {
    pub pyramid: PeakPyramid,
    pub encoded_udpeak_v1: Vec<u8>,
    pub udpeak_crc32: u32,
    pub rebuilt: bool,
    pub heal_reason: Option<UdpeakRebuildReason>,
    pub chunks_processed: usize,
}

pub fn load_or_rebuild_peak_pyramid(
    cached_udpeak_bytes: Option<&[u8]>,
    fingerprint: PeakContentFingerprint,
    sample_rate_hz: u32,
    channels: u16,
    left: &[f32],
    right: &[f32],
) -> Result<PeakPyramidLoadReport, DiskStreamEngineError> {
    match verify_udpeak_payload(cached_udpeak_bytes, fingerprint, DEFAULT_MAX_UDPEAK_BYTES) {
        UdpeakCacheVerifyOutcome::Valid(pyramid) => {
            let encoded = encode_udpeak_v1(&pyramid)?;
            let crc = crc32_ieee(&encoded);
            Ok(PeakPyramidLoadReport {
                pyramid,
                encoded_udpeak_v1: encoded,
                udpeak_crc32: crc,
                rebuilt: false,
                heal_reason: None,
                chunks_processed: 0,
            })
        }
        UdpeakCacheVerifyOutcome::NeedsRebuild { reason } => {
            let frame_count = left.len().min(right.len());
            let config =
                PeakBuilderConfig::new(fingerprint, sample_rate_hz, channels, frame_count as u64);
            let mut builder = IncrementalPeakBuilder::new(config)?;
            let mut offset = 0usize;
            let mut chunks = 0usize;
            while offset < frame_count {
                let end = offset
                    .saturating_add(DEFAULT_PEAK_CHUNK_FRAMES)
                    .min(frame_count);
                let _ = builder.push_stereo_chunk(&left[offset..end], &right[offset..end])?;
                offset = end;
                chunks = chunks.saturating_add(1);
            }
            let pyramid = builder.finish()?;
            let encoded = encode_udpeak_v1(&pyramid)?;
            let crc = crc32_ieee(&encoded);
            Ok(PeakPyramidLoadReport {
                pyramid,
                encoded_udpeak_v1: encoded,
                udpeak_crc32: crc,
                rebuilt: true,
                heal_reason: Some(reason),
                chunks_processed: chunks,
            })
        }
    }
}

#[must_use]
pub fn peak_pyramid_to_legacy_waveform_peaks(pyramid: &PeakPyramid) -> WaveformPeaks {
    let mut levels = Vec::with_capacity(WAVEFORM_PYRAMID_BUCKET_SIZES.len());
    for &bucket_size in &WAVEFORM_PYRAMID_BUCKET_SIZES {
        if let Some(level) = pyramid
            .levels
            .iter()
            .find(|l| l.bucket_frames == bucket_size)
        {
            let buckets = level
                .buckets
                .iter()
                .map(|b| WaveformPeakBucket {
                    min_l: b.min_l,
                    max_l: b.max_l,
                    min_r: b.min_r,
                    max_r: b.max_r,
                })
                .collect();
            levels.push(WaveformPeakLevel {
                frames_per_bucket: bucket_size,
                buckets,
            });
        }
    }
    WaveformPeaks {
        source_sample_rate_hz: pyramid.sample_rate_hz,
        source_frame_count: pyramid.total_frames,
        channels: pyramid.channels,
        levels,
    }
}

#[must_use]
fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_FLUSH_THRESHOLD as f32 {
        0.0
    } else {
        sample
    }
}

#[must_use]
fn compute_stereo_slice_fnv1a(left: &[f32], right: &[f32]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let step = (left.len().min(right.len()) / 32).max(1);
    let len = left.len().min(right.len());
    let mut idx = 0usize;
    while idx < len {
        let lb = left[idx].to_bits().to_le_bytes();
        let rb = right[idx].to_bits().to_le_bytes();
        hash ^= fnv1a_64_bytes(&lb);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        hash ^= fnv1a_64_bytes(&rb);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx = idx.saturating_add(step);
    }
    hash ^ (STREAM_BLOCK_FRAMES as u64)
}
