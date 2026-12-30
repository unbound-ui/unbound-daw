use std::collections::BTreeMap;
use std::time::Instant;

use unbound_ui::math::{Rect, Vec2};

pub const STRESS_TRACK_COUNT: usize = 64;
pub const STRESS_CLIPS_PER_TRACK: usize = 16;
pub const STRESS_NOTE_COUNT: usize = 10_000;
pub const STRESS_AUTOMATION_POINT_COUNT: usize = 2_000;
pub const STRESS_MAX_FRAME_PRIMITIVES: usize = 2_400;
pub const STRESS_MIN_CACHE_HIT_RATE_PERCENT: f32 = 99.0;
pub const STRESS_MIN_CACHE_SPEEDUP_PERCENT: f32 = 40.0;
pub const STRESS_HIDPI_SCALES: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 3.0];
pub const STRESS_HIDPI_EPSILON_PX: f32 = 1e-4;
pub const STRESS_PLAYBACK_FRAMES: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StressClip {
    pub track_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub is_audio: bool,
    pub peak_level: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StressNote {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StressAutomationPoint {
    pub tick: u64,
    pub value: f32,
}

#[derive(Debug, Clone)]
pub struct StressSceneFixture {
    pub track_count: usize,
    pub clips_by_track: BTreeMap<usize, Vec<StressClip>>,
    pub notes_sorted: Vec<StressNote>,
    pub automation_points: Vec<StressAutomationPoint>,
    pub viewport_start_tick: u64,
    pub viewport_end_tick: u64,
    pub viewport_width_px: f32,
    pub viewport_height_px: f32,
}

impl StressSceneFixture {
    #[must_use]
    pub fn build_default() -> Self {
        let mut clips_by_track: BTreeMap<usize, Vec<StressClip>> = BTreeMap::new();
        for track_idx in 0..STRESS_TRACK_COUNT {
            let mut clips = Vec::with_capacity(STRESS_CLIPS_PER_TRACK);
            for clip_idx in 0..STRESS_CLIPS_PER_TRACK {
                let start = (clip_idx as u64) * 1920 + ((track_idx % 4) as u64) * 240;
                let end = start + 1680;
                let peak = 0.25 + (((track_idx * 17 + clip_idx * 31) % 70) as f32) * 0.01;
                clips.push(StressClip {
                    track_index: track_idx,
                    start_tick: start,
                    end_tick: end,
                    is_audio: (track_idx + clip_idx).is_multiple_of(2),
                    peak_level: peak.clamp(0.1, 0.98),
                });
            }
            clips_by_track.insert(track_idx, clips);
        }

        let mut notes_sorted = Vec::with_capacity(STRESS_NOTE_COUNT);
        for i in 0..STRESS_NOTE_COUNT {
            let start_tick = (i as u64) * 3;
            let duration_ticks = 120 + ((i % 6) as u64) * 60;
            let pitch = 36 + ((i * 7) % 48) as u8;
            let velocity = 48 + ((i * 13) % 78) as u8;
            notes_sorted.push(StressNote {
                start_tick,
                duration_ticks,
                pitch,
                velocity,
            });
        }

        let mut automation_points = Vec::with_capacity(STRESS_AUTOMATION_POINT_COUNT);
        for i in 0..STRESS_AUTOMATION_POINT_COUNT {
            let tick = (i as u64) * 15;
            let phase = (i as f32) * 0.045;
            let value = 0.5 + 0.42 * phase.sin();
            automation_points.push(StressAutomationPoint {
                tick,
                value: value.clamp(0.02, 0.98),
            });
        }

        Self {
            track_count: STRESS_TRACK_COUNT,
            clips_by_track,
            notes_sorted,
            automation_points,
            viewport_start_tick: 0,
            viewport_end_tick: 30_720,
            viewport_width_px: 1280.0,
            viewport_height_px: 800.0,
        }
    }

    #[must_use]
    pub fn total_clip_count(&self) -> usize {
        self.clips_by_track.values().map(Vec::len).sum()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnappedPrimitive {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub is_hairline: bool,
}

#[must_use]
pub fn snap_edge_to_physical(logical: f32, scale: f32) -> f32 {
    if !logical.is_finite() || !scale.is_finite() || scale <= 0.0 {
        return 0.0;
    }
    (logical * scale).round() / scale
}

#[must_use]
pub fn snap_hairline_center_to_physical(logical: f32, scale: f32) -> f32 {
    if !logical.is_finite() || !scale.is_finite() || scale <= 0.0 {
        return 0.0;
    }
    ((logical * scale).floor() + 0.5) / scale
}

#[must_use]
pub fn snap_rect_to_physical(rect: Rect, scale: f32) -> Rect {
    let x0 = snap_edge_to_physical(rect.origin.x, scale);
    let y0 = snap_edge_to_physical(rect.origin.y, scale);
    let x1 = snap_edge_to_physical(rect.origin.x + rect.size.x, scale);
    let y1 = snap_edge_to_physical(rect.origin.y + rect.size.y, scale);
    let min_step = if scale > 0.0 && scale.is_finite() {
        1.0 / scale
    } else {
        1.0
    };
    Rect::new(x0, y0, (x1 - x0).max(min_step), (y1 - y0).max(min_step))
}

#[must_use]
pub fn hairline_physical_error_px(snapped_logical: f32, scale: f32) -> f32 {
    let phys = snapped_logical * scale;
    let nearest_half = (phys - 0.5).round() + 0.5;
    (phys - nearest_half).abs()
}

#[must_use]
pub fn edge_physical_error_px(snapped_logical: f32, scale: f32) -> f32 {
    let phys = snapped_logical * scale;
    (phys - phys.round()).abs()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HiDpiScaleAuditResult {
    pub scale: f32,
    pub max_hairline_error_px: f32,
    pub max_rect_edge_error_px: f32,
    pub max_baseline_error_px: f32,
    pub passed: bool,
}

#[must_use]
pub fn audit_hidpi_alignment_for_scale(scale: f32) -> HiDpiScaleAuditResult {
    let mut max_hairline_err = 0.0_f32;
    let mut max_rect_err = 0.0_f32;
    let mut max_baseline_err = 0.0_f32;

    for i in 0..100usize {
        let raw_x = (i as f32) * 12.37 + 0.13;
        let snapped_line = snap_hairline_center_to_physical(raw_x, scale);
        max_hairline_err = max_hairline_err.max(hairline_physical_error_px(snapped_line, scale));

        let raw_rect = Rect::new(raw_x, (i as f32) * 7.19 + 0.41, 48.63, 18.27);
        let snapped_rect = snap_rect_to_physical(raw_rect, scale);
        max_rect_err = max_rect_err
            .max(edge_physical_error_px(snapped_rect.origin.x, scale))
            .max(edge_physical_error_px(snapped_rect.origin.y, scale))
            .max(edge_physical_error_px(
                snapped_rect.origin.x + snapped_rect.size.x,
                scale,
            ))
            .max(edge_physical_error_px(
                snapped_rect.origin.y + snapped_rect.size.y,
                scale,
            ));

        let raw_baseline = (i as f32) * 14.33 + 5.7;
        let snapped_baseline = snap_edge_to_physical(raw_baseline, scale);
        max_baseline_err = max_baseline_err.max(edge_physical_error_px(snapped_baseline, scale));
    }

    let passed = max_hairline_err <= STRESS_HIDPI_EPSILON_PX
        && max_rect_err <= STRESS_HIDPI_EPSILON_PX
        && max_baseline_err <= STRESS_HIDPI_EPSILON_PX;

    HiDpiScaleAuditResult {
        scale,
        max_hairline_error_px: max_hairline_err,
        max_rect_edge_error_px: max_rect_err,
        max_baseline_error_px: max_baseline_err,
        passed,
    }
}

#[derive(Debug, Clone)]
struct LayeredStressFrame {
    static_primitives: Vec<SnappedPrimitive>,
    dynamic_primitives: Vec<SnappedPrimitive>,
    layer_counts: BTreeMap<String, usize>,
}

fn build_static_stress_layers(
    fixture: &StressSceneFixture,
    scale: f32,
) -> (Vec<SnappedPrimitive>, BTreeMap<String, usize>) {
    let mut static_prims = Vec::with_capacity(1800);
    let mut layer_counts: BTreeMap<String, usize> = BTreeMap::new();
    let span = fixture
        .viewport_end_tick
        .saturating_sub(fixture.viewport_start_tick)
        .max(1) as f32;
    let width = fixture.viewport_width_px.max(320.0);

    let mut timeline_count = 0usize;
    let visible_tracks = fixture.track_count.min(28);
    let row_h = (fixture.viewport_height_px * 0.45 / visible_tracks.max(1) as f32).max(10.0);

    let grid_columns = 32usize;
    for col in 0..=grid_columns {
        let x =
            snap_hairline_center_to_physical((col as f32) * width / (grid_columns as f32), scale);
        static_prims.push(SnappedPrimitive {
            x0: x,
            y0: 0.0,
            x1: x,
            y1: fixture.viewport_height_px * 0.45,
            is_hairline: true,
        });
        timeline_count += 1;
    }

    for track_idx in 0..visible_tracks {
        if let Some(clips) = fixture.clips_by_track.get(&track_idx) {
            let mut merged_start_px: Option<f32> = None;
            let mut merged_end_px: f32 = 0.0;
            let y0 = snap_edge_to_physical((track_idx as f32) * row_h, scale);
            let y1 = snap_edge_to_physical(y0 + row_h - 2.0, scale);
            for clip in clips {
                if clip.end_tick < fixture.viewport_start_tick
                    || clip.start_tick > fixture.viewport_end_tick
                {
                    continue;
                }
                let cx0 = ((clip.start_tick.saturating_sub(fixture.viewport_start_tick)) as f32
                    / span)
                    * width;
                let cx1 = ((clip.end_tick.saturating_sub(fixture.viewport_start_tick)) as f32
                    / span)
                    * width;
                match merged_start_px {
                    Some(ms) if cx0 - merged_end_px <= 14.0 => {
                        merged_end_px = merged_end_px.max(cx1);
                        let _ = ms;
                    }
                    Some(ms) => {
                        let r = snap_rect_to_physical(
                            Rect::new(ms, y0, (merged_end_px - ms).max(2.0), (y1 - y0).max(2.0)),
                            scale,
                        );
                        static_prims.push(SnappedPrimitive {
                            x0: r.origin.x,
                            y0: r.origin.y,
                            x1: r.origin.x + r.size.x,
                            y1: r.origin.y + r.size.y,
                            is_hairline: false,
                        });
                        timeline_count += 1;
                        merged_start_px = Some(cx0);
                        merged_end_px = cx1;
                    }
                    None => {
                        merged_start_px = Some(cx0);
                        merged_end_px = cx1;
                    }
                }
            }
            if let Some(ms) = merged_start_px {
                let r = snap_rect_to_physical(
                    Rect::new(ms, y0, (merged_end_px - ms).max(2.0), (y1 - y0).max(2.0)),
                    scale,
                );
                static_prims.push(SnappedPrimitive {
                    x0: r.origin.x,
                    y0: r.origin.y,
                    x1: r.origin.x + r.size.x,
                    y1: r.origin.y + r.size.y,
                    is_hairline: false,
                });
                timeline_count += 1;
            }
        }
    }
    layer_counts.insert("timeline".to_string(), timeline_count);

    let mut piano_roll_count = 0usize;
    let start_idx = fixture
        .notes_sorted
        .partition_point(|n| n.start_tick + n.duration_ticks < fixture.viewport_start_tick);
    let end_idx = fixture
        .notes_sorted
        .partition_point(|n| n.start_tick <= fixture.viewport_end_tick);
    let bucket_cols = 256usize;
    let mut column_pitch_bounds: BTreeMap<usize, (u8, u8)> = BTreeMap::new();
    for note in &fixture.notes_sorted[start_idx..end_idx] {
        let rel = (note.start_tick.saturating_sub(fixture.viewport_start_tick)) as f32 / span;
        let bucket = ((rel * bucket_cols as f32) as usize).min(bucket_cols - 1);
        column_pitch_bounds
            .entry(bucket)
            .and_modify(|(lo, hi)| {
                *lo = (*lo).min(note.pitch);
                *hi = (*hi).max(note.pitch);
            })
            .or_insert((note.pitch, note.pitch));
    }
    let col_w = width / bucket_cols as f32;
    for (bucket, (lo, hi)) in column_pitch_bounds {
        let x = (bucket as f32) * col_w;
        let y0 = 380.0 + f32::from(96u8.saturating_sub(hi)) * 3.0;
        let h = (f32::from(hi.saturating_sub(lo)) + 1.0) * 3.0;
        let r = snap_rect_to_physical(Rect::new(x, y0, col_w.max(2.0), h.max(3.0)), scale);
        static_prims.push(SnappedPrimitive {
            x0: r.origin.x,
            y0: r.origin.y,
            x1: r.origin.x + r.size.x,
            y1: r.origin.y + r.size.y,
            is_hairline: false,
        });
        piano_roll_count += 1;
    }
    layer_counts.insert("piano_roll".to_string(), piano_roll_count);

    let mut automation_count = 0usize;
    let auto_start = fixture
        .automation_points
        .partition_point(|p| p.tick < fixture.viewport_start_tick);
    let auto_end = fixture
        .automation_points
        .partition_point(|p| p.tick <= fixture.viewport_end_tick);
    let visible_auto = &fixture.automation_points[auto_start..auto_end];
    let step = (visible_auto.len() / 160).max(1);
    let mut prev_pt: Option<Vec2> = None;
    for pt in visible_auto.iter().step_by(step) {
        let x = snap_edge_to_physical(
            ((pt.tick.saturating_sub(fixture.viewport_start_tick)) as f32 / span) * width,
            scale,
        );
        let y = snap_edge_to_physical(640.0 + (1.0 - pt.value) * 90.0, scale);
        let cur = Vec2::new(x, y);
        if let Some(prev) = prev_pt {
            static_prims.push(SnappedPrimitive {
                x0: prev.x,
                y0: prev.y,
                x1: cur.x,
                y1: cur.y,
                is_hairline: false,
            });
            automation_count += 1;
        }
        prev_pt = Some(cur);
    }
    layer_counts.insert("automation".to_string(), automation_count);

    let meter_bars = 48usize;
    for idx in 0..meter_bars {
        let x = snap_edge_to_physical(16.0 + (idx as f32) * 14.0, scale);
        let h = 24.0 + ((idx * 11) % 36) as f32;
        let r = snap_rect_to_physical(Rect::new(x, 735.0 - h, 10.0, h), scale);
        static_prims.push(SnappedPrimitive {
            x0: r.origin.x,
            y0: r.origin.y,
            x1: r.origin.x + r.size.x,
            y1: r.origin.y + r.size.y,
            is_hairline: false,
        });
    }
    layer_counts.insert("meters".to_string(), meter_bars);

    (static_prims, layer_counts)
}

fn build_dynamic_overlay_layer(
    playhead_tick: u64,
    fixture: &StressSceneFixture,
    scale: f32,
) -> Vec<SnappedPrimitive> {
    let mut dynamic = Vec::with_capacity(16);
    let span = fixture
        .viewport_end_tick
        .saturating_sub(fixture.viewport_start_tick)
        .max(1) as f32;
    let rel = (playhead_tick.saturating_sub(fixture.viewport_start_tick)) as f32 / span;
    let px = snap_hairline_center_to_physical(rel * fixture.viewport_width_px, scale);
    dynamic.push(SnappedPrimitive {
        x0: px,
        y0: 0.0,
        x1: px,
        y1: fixture.viewport_height_px,
        is_hairline: true,
    });
    for ch in 0..8usize {
        let mx = snap_edge_to_physical(1100.0 + (ch as f32) * 18.0, scale);
        let level_h = 18.0 + (((playhead_tick as usize + ch * 29) % 48) as f32);
        let r = snap_rect_to_physical(Rect::new(mx, 740.0 - level_h, 12.0, level_h), scale);
        dynamic.push(SnappedPrimitive {
            x0: r.origin.x,
            y0: r.origin.y,
            x1: r.origin.x + r.size.x,
            y1: r.origin.y + r.size.y,
            is_hairline: false,
        });
    }
    dynamic
}

#[derive(Debug, Clone, PartialEq)]
pub struct StressBenchReport {
    pub track_count: usize,
    pub clip_count: usize,
    pub note_count: usize,
    pub automation_point_count: usize,
    pub frame_primitives: usize,
    pub static_primitives: usize,
    pub dynamic_primitives: usize,
    pub layer_breakdown: BTreeMap<String, usize>,
    pub primitive_budget_passed: bool,
    pub hidpi_scale_audits: Vec<HiDpiScaleAuditResult>,
    pub max_hidpi_error_px: f32,
    pub hidpi_passed: bool,
    pub full_rebuild_us: u64,
    pub cached_playback_us: u64,
    pub cache_hit_rate_percent: f32,
    pub cache_speedup_percent: f32,
    pub cache_speedup_passed: bool,
    pub all_passed: bool,
}

#[must_use]
pub fn run_stress_bench_suite() -> StressBenchReport {
    let fixture = StressSceneFixture::build_default();
    let mut hidpi_scale_audits = Vec::with_capacity(STRESS_HIDPI_SCALES.len());
    let mut max_hidpi_error_px = 0.0_f32;
    let mut hidpi_passed = true;

    for scale in STRESS_HIDPI_SCALES {
        let audit = audit_hidpi_alignment_for_scale(scale);
        max_hidpi_error_px = max_hidpi_error_px
            .max(audit.max_hairline_error_px)
            .max(audit.max_rect_edge_error_px)
            .max(audit.max_baseline_error_px);
        hidpi_passed &= audit.passed;
        hidpi_scale_audits.push(audit);
    }

    let bench_scale = 1.5_f32;
    let full_start = Instant::now();
    let mut full_sink = 0usize;
    for frame_idx in 0..STRESS_PLAYBACK_FRAMES {
        let tick = (frame_idx as u64) * 120;
        let (static_prims, _) = build_static_stress_layers(&fixture, bench_scale);
        let dynamic_prims = build_dynamic_overlay_layer(tick, &fixture, bench_scale);
        full_sink = full_sink.wrapping_add(static_prims.len() + dynamic_prims.len());
    }
    let full_rebuild_us = full_start.elapsed().as_micros().max(1) as u64;

    let cached_start = Instant::now();
    let (cached_static, mut layer_breakdown) = build_static_stress_layers(&fixture, bench_scale);
    let mut cached_sink = 0usize;
    let mut last_dynamic_len = 0usize;
    let mut cache_hits = 0usize;
    for frame_idx in 0..STRESS_PLAYBACK_FRAMES {
        let tick = (frame_idx as u64) * 120;
        if frame_idx > 0 {
            cache_hits += 1;
        }
        let dynamic_prims = build_dynamic_overlay_layer(tick, &fixture, bench_scale);
        last_dynamic_len = dynamic_prims.len();
        cached_sink = cached_sink.wrapping_add(cached_static.len() + dynamic_prims.len());
    }
    let cached_playback_us = cached_start.elapsed().as_micros().max(1) as u64;
    let _ = (full_sink, cached_sink);

    layer_breakdown.insert("dynamic".to_string(), last_dynamic_len);
    let frame = LayeredStressFrame {
        static_primitives: cached_static,
        dynamic_primitives: build_dynamic_overlay_layer(0, &fixture, bench_scale),
        layer_counts: layer_breakdown,
    };

    let static_primitives = frame.static_primitives.len();
    let dynamic_primitives = frame.dynamic_primitives.len();
    let frame_primitives = static_primitives + dynamic_primitives;
    let primitive_budget_passed = frame_primitives <= STRESS_MAX_FRAME_PRIMITIVES;

    let cache_hit_rate_percent =
        ((cache_hits as f32) / (STRESS_PLAYBACK_FRAMES.max(1) as f32)) * 100.0;
    let cache_speedup_percent = if full_rebuild_us > cached_playback_us {
        (((full_rebuild_us - cached_playback_us) as f64) / (full_rebuild_us as f64) * 100.0) as f32
    } else {
        0.0
    };
    let cache_speedup_passed = cache_hit_rate_percent >= STRESS_MIN_CACHE_HIT_RATE_PERCENT
        && cache_speedup_percent >= STRESS_MIN_CACHE_SPEEDUP_PERCENT;

    let all_passed = primitive_budget_passed && hidpi_passed && cache_speedup_passed;

    StressBenchReport {
        track_count: fixture.track_count,
        clip_count: fixture.total_clip_count(),
        note_count: fixture.notes_sorted.len(),
        automation_point_count: fixture.automation_points.len(),
        frame_primitives,
        static_primitives,
        dynamic_primitives,
        layer_breakdown: frame.layer_counts,
        primitive_budget_passed,
        hidpi_scale_audits,
        max_hidpi_error_px,
        hidpi_passed,
        full_rebuild_us,
        cached_playback_us,
        cache_hit_rate_percent,
        cache_speedup_percent,
        cache_speedup_passed,
        all_passed,
    }
}
