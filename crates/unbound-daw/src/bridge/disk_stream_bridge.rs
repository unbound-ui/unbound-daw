use unbound_daw_core::disk_stream_bridge::DiskStreamProjectState;
use unbound_daw_core::disk_stream_cache::MAX_CONCURRENT_TRACK_STREAMS;
use unbound_daw_core::peak_pyramid::PEAK_LOD_LEVELS;
use unbound_daw_dsp::disk_stream_engine_dsp::{
    DiskStreamRtTelemetrySnapshot, TRACK_STREAM_STATUS_IDLE, TRACK_STREAM_STATUS_PREFETCHING,
    TRACK_STREAM_STATUS_READY, TRACK_STREAM_STATUS_UNDERRUN,
};

use crate::views::scale_viewport_hud_ui::{
    MAX_MONITORED_TRACKS, ScaleHudAction, ScaleHudState, TrackStreamStatus, TrackStreamTileVm,
    WaveformTierStatus, apply_scale_hud_action,
};
use crate::views::studio_theme::DawThemeId;

const BYTES_PER_MIB: f32 = 1024.0 * 1024.0;

#[must_use]
pub const fn decode_track_stream_status(code: u8) -> TrackStreamStatus {
    match code {
        TRACK_STREAM_STATUS_READY => TrackStreamStatus::Ready,
        TRACK_STREAM_STATUS_PREFETCHING => TrackStreamStatus::Prefetching,
        TRACK_STREAM_STATUS_UNDERRUN => TrackStreamStatus::Underrun,
        TRACK_STREAM_STATUS_IDLE => TrackStreamStatus::Idle,
        _ => TrackStreamStatus::Idle,
    }
}

pub fn sync_scale_hud_from_project_state(
    project_state: &DiskStreamProjectState,
    hud: &mut ScaleHudState,
) {
    hud.soft_watermark_mib =
        (project_state.watermark_policy.soft_watermark_bytes as f32 / BYTES_PER_MIB).max(1.0);
    hud.hard_watermark_mib = (project_state.watermark_policy.hard_watermark_bytes as f32
        / BYTES_PER_MIB)
        .max(hud.soft_watermark_mib);
}

pub fn sync_scale_hud_from_rt_telemetry(
    telemetry: &DiskStreamRtTelemetrySnapshot,
    active_lod_tier: usize,
    lod_ready_ratios: [f32; PEAK_LOD_LEVELS],
    hud: &mut ScaleHudState,
) {
    hud.soft_watermark_mib = (telemetry.soft_watermark_bytes as f32 / BYTES_PER_MIB).max(1.0);
    hud.hard_watermark_mib =
        (telemetry.hard_watermark_bytes as f32 / BYTES_PER_MIB).max(hud.soft_watermark_mib);

    apply_scale_hud_action(
        hud,
        ScaleHudAction::UpdateMetrics {
            cache_hit_rate: telemetry.cache_hit_rate,
            stream_bandwidth_mb_s: telemetry.stream_bandwidth_mb_s,
            resident_memory_mib: telemetry.resident_bytes as f32 / BYTES_PER_MIB,
            active_track_count: telemetry.active_track_count,
            total_underruns: telemetry.total_underrun_events,
        },
    );

    apply_scale_hud_action(hud, ScaleHudAction::SelectLodTier(active_lod_tier));

    for (idx, tier) in hud.lod_tiers.iter_mut().enumerate() {
        let ratio = lod_ready_ratios.get(idx).copied().unwrap_or(1.0);
        tier.ready_ratio = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    if hud.track_tiles.len() < MAX_MONITORED_TRACKS {
        hud.track_tiles.resize(
            MAX_MONITORED_TRACKS,
            TrackStreamTileVm {
                track_index: 0,
                status: TrackStreamStatus::Idle,
                buffer_fill_ratio: 0.0,
            },
        );
    }

    let limit = MAX_CONCURRENT_TRACK_STREAMS.min(MAX_MONITORED_TRACKS);
    for idx in 0..limit {
        let status = decode_track_stream_status(telemetry.track_status[idx]);
        let fill = telemetry.track_fill_ratio[idx];
        hud.track_tiles[idx].track_index = idx as u16;
        apply_scale_hud_action(
            hud,
            ScaleHudAction::SetTrackStatus {
                track_index: idx,
                status,
                buffer_fill_ratio: fill,
            },
        );
    }
}

#[must_use]
pub fn build_disk_stream_showcase_hud_state(theme_id: DawThemeId) -> ScaleHudState {
    let mut track_tiles = Vec::with_capacity(MAX_MONITORED_TRACKS);
    for idx in 0..MAX_MONITORED_TRACKS {
        let (status, fill) = if idx < 118 {
            (TrackStreamStatus::Ready, 0.92)
        } else if idx < 126 {
            (TrackStreamStatus::Prefetching, 0.56)
        } else {
            (TrackStreamStatus::Idle, 0.0)
        };
        track_tiles.push(TrackStreamTileVm {
            track_index: idx as u16,
            status,
            buffer_fill_ratio: fill,
        });
    }
    let lod_tiers = core::array::from_fn(|tier_index| WaveformTierStatus {
        tier_index,
        ready_ratio: 1.0,
        active_in_viewport: tier_index == 2,
    });
    ScaleHudState {
        theme_id,
        cache_hit_rate: 0.994,
        stream_bandwidth_mb_s: 48.2,
        resident_memory_mib: 118.6,
        soft_watermark_mib: 192.0,
        hard_watermark_mib: 256.0,
        active_track_count: 126,
        total_underruns: 0,
        active_lod_tier: 2,
        lod_tiers,
        track_tiles,
    }
}
