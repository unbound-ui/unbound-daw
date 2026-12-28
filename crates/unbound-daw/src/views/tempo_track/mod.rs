mod render;

use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::{ClipId, TrackId};
use unbound_daw_core::tempo_map::{
    AudioStretchMode, StretchRatioMilli, TEMPO_WRITE_MAX_BPM_MILLI, TEMPO_WRITE_MIN_BPM_MILLI,
    TempoCurve, TempoMap,
};
use unbound_daw_core::tempo_ops::{
    TIME_SIGNATURE_MAX_NUMERATOR, TIME_SIGNATURE_MIN_NUMERATOR, TempoWriteOp, TimeSignatureWriteOp,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TimeSignature};
use unbound_ui::math::Vec2;

use crate::bridge::{BridgeError, EngineSnapshot, UiEngineBridge};

pub use render::{build_tempo_track_draw_commands, build_tempo_track_panel};

pub const TEMPO_TRACK_MIN_BPM: f64 = 20.0;
pub const TEMPO_TRACK_MAX_BPM: f64 = 300.0;
pub const TEMPO_TRACK_MIN_BPM_MILLI: u32 = TEMPO_WRITE_MIN_BPM_MILLI;
pub const TEMPO_TRACK_MAX_BPM_MILLI: u32 = TEMPO_WRITE_MAX_BPM_MILLI;
pub const TEMPO_TRACK_DEFAULT_HEIGHT_PX: f32 = 88.0;
pub const TEMPO_TRACK_NARROW_HEIGHT_PX: f32 = 68.0;
pub const TEMPO_TRACK_RULER_HEIGHT_PX: f32 = 22.0;
pub const TEMPO_TRACK_TOP_PAD_PX: f32 = 8.0;
pub const TEMPO_TRACK_BOTTOM_PAD_PX: f32 = 8.0;
pub const TEMPO_TRACK_NARROW_WIDTH_PX: f32 = 1100.0;
pub const TEMPO_POINT_HIT_RADIUS_PX: f32 = 9.0;
pub const TIME_SIG_MARKER_HIT_WIDTH_PX: f32 = 38.0;
pub const TEMPO_GUIDE_BPMS: [f64; 4] = [60.0, 120.0, 180.0, 240.0];

const fn tempo_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_TEMPO_TRACK_PANEL: u64 = tempo_key("daw_tempo_track_panel");
pub const KEY_TEMPO_TRACK_CANVAS: u64 = tempo_key("daw_tempo_track_canvas");
pub const KEY_TEMPO_TRACK_TOGGLE_BTN: u64 = tempo_key("daw_tempo_track_toggle_btn");
pub const KEY_TEMPO_CURVE_STEP_BTN: u64 = tempo_key("daw_tempo_curve_step_btn");
pub const KEY_TEMPO_CURVE_LINEAR_BTN: u64 = tempo_key("daw_tempo_curve_linear_btn");
pub const KEY_TEMPO_ADD_POINT_BTN: u64 = tempo_key("daw_tempo_add_point_btn");
pub const KEY_TEMPO_REMOVE_POINT_BTN: u64 = tempo_key("daw_tempo_remove_point_btn");
pub const KEY_TEMPO_ADD_TS_BTN: u64 = tempo_key("daw_tempo_add_ts_btn");
pub const KEY_TEMPO_STRETCH_OFF_BTN: u64 = tempo_key("daw_tempo_stretch_off_btn");
pub const KEY_TEMPO_STRETCH_WSOLA_BTN: u64 = tempo_key("daw_tempo_stretch_wsola_btn");
pub const KEY_TEMPO_STRETCH_TRANSIENT_BTN: u64 = tempo_key("daw_tempo_stretch_transient_btn");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoPointDragPreview {
    pub tick: Tick,
    pub bpm_milli: BpmMilli,
    pub curve: TempoCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoTrackViewState {
    pub expanded: bool,
    pub lane_height_px: f32,
    pub selected_tempo_tick: Option<u64>,
    pub hovered_tempo_tick: Option<u64>,
    pub selected_time_signature_tick: Option<u64>,
    pub drag_preview: Option<TempoPointDragPreview>,
    pub bpm_input_text: String,
    pub pending_curve: TempoCurve,
    pub pending_ts_bar: u64,
    pub pending_ts_numerator: u8,
    pub pending_ts_denominator: u8,
    pub selected_stretch_mode: AudioStretchMode,
}

impl Default for TempoTrackViewState {
    fn default() -> Self {
        Self {
            expanded: false,
            lane_height_px: TEMPO_TRACK_DEFAULT_HEIGHT_PX,
            selected_tempo_tick: None,
            hovered_tempo_tick: None,
            selected_time_signature_tick: None,
            drag_preview: None,
            bpm_input_text: "120.0".to_string(),
            pending_curve: TempoCurve::Step,
            pending_ts_bar: 1,
            pending_ts_numerator: 4,
            pending_ts_denominator: 4,
            selected_stretch_mode: AudioStretchMode::Off,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TempoTrackAction {
    ApplyTempoOp(TempoWriteOp),
    ApplyTimeSignatureOp(TimeSignatureWriteOp),
    SetAudioClipStretchMode {
        track_id: TrackId,
        clip_id: ClipId,
        mode: AudioStretchMode,
        ratio_milli: Option<StretchRatioMilli>,
    },
}

pub fn dispatch_tempo_track_action(
    bridge: &mut dyn UiEngineBridge,
    action: TempoTrackAction,
    actor: Actor,
) -> Result<EngineSnapshot, BridgeError> {
    match action {
        TempoTrackAction::ApplyTempoOp(op) => bridge.apply_tempo_write_op(op, actor),
        TempoTrackAction::ApplyTimeSignatureOp(op) => {
            bridge.apply_time_signature_write_op(op, actor)
        }
        TempoTrackAction::SetAudioClipStretchMode {
            track_id,
            clip_id,
            mode,
            ratio_milli,
        } => bridge.set_audio_clip_stretch_mode(track_id, clip_id, mode, ratio_milli, actor),
    }
}

pub fn effective_lane_height_px(viewport_width: f32, state: &TempoTrackViewState) -> f32 {
    if viewport_width.is_finite()
        && viewport_width > 0.0
        && viewport_width < TEMPO_TRACK_NARROW_WIDTH_PX
    {
        state
            .lane_height_px
            .clamp(56.0, TEMPO_TRACK_NARROW_HEIGHT_PX)
    } else if state.lane_height_px.is_finite() && state.lane_height_px >= 56.0 {
        state.lane_height_px
    } else {
        TEMPO_TRACK_DEFAULT_HEIGHT_PX
    }
}

pub fn clamp_bpm_milli(raw_milli: u32) -> BpmMilli {
    let clamped = raw_milli.clamp(TEMPO_TRACK_MIN_BPM_MILLI, TEMPO_TRACK_MAX_BPM_MILLI);
    match BpmMilli::new(clamped) {
        Ok(val) => val,
        Err(_) => unreachable!(),
    }
}

pub fn parse_bpm_input_milli(text: &str) -> Option<BpmMilli> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed: f64 = trimmed.parse().ok()?;
    if !parsed.is_finite() {
        return None;
    }
    let clamped = parsed.clamp(TEMPO_TRACK_MIN_BPM, TEMPO_TRACK_MAX_BPM);
    let raw_milli = (clamped * 1_000.0).round() as u32;
    Some(clamp_bpm_milli(raw_milli))
}

pub fn curve_plot_bounds(canvas_height: f32) -> (f32, f32) {
    let top = TEMPO_TRACK_RULER_HEIGHT_PX + TEMPO_TRACK_TOP_PAD_PX;
    let bottom = (canvas_height - TEMPO_TRACK_BOTTOM_PAD_PX).max(top + 16.0);
    (top, bottom)
}

pub fn bpm_to_y(bpm: f64, canvas_height: f32) -> f32 {
    let (top, bottom) = curve_plot_bounds(canvas_height);
    let clamped = if bpm.is_finite() {
        bpm.clamp(TEMPO_TRACK_MIN_BPM, TEMPO_TRACK_MAX_BPM)
    } else {
        120.0
    };
    let ratio = (clamped - TEMPO_TRACK_MIN_BPM) / (TEMPO_TRACK_MAX_BPM - TEMPO_TRACK_MIN_BPM);
    bottom - (bottom - top) * (ratio as f32)
}

pub fn y_to_bpm_milli(y: f32, canvas_height: f32) -> BpmMilli {
    let (top, bottom) = curve_plot_bounds(canvas_height);
    let span = (bottom - top).max(1.0);
    let clamped_y = if y.is_finite() {
        y.clamp(top, bottom)
    } else {
        (top + bottom) * 0.5
    };
    let ratio = f64::from((bottom - clamped_y) / span);
    let bpm = TEMPO_TRACK_MIN_BPM + (TEMPO_TRACK_MAX_BPM - TEMPO_TRACK_MIN_BPM) * ratio;
    let raw_milli = (bpm * 1_000.0).round() as u32;
    clamp_bpm_milli(raw_milli)
}

pub fn tick_to_lane_x(tick: u64, scroll_x_ticks: u64, pixels_per_tick: f32) -> f32 {
    let ppt = if pixels_per_tick.is_finite() && pixels_per_tick > 0.0 {
        pixels_per_tick
    } else {
        0.05
    };
    (tick as f64 - scroll_x_ticks as f64) as f32 * ppt
}

pub fn lane_x_to_tick(x: f32, scroll_x_ticks: u64, pixels_per_tick: f32) -> Tick {
    let ppt = if pixels_per_tick.is_finite() && pixels_per_tick > 0.0 {
        f64::from(pixels_per_tick)
    } else {
        0.05
    };
    let safe_x = if x.is_finite() { f64::from(x) } else { 0.0 };
    let raw = (scroll_x_ticks as f64 + safe_x / ppt).round();
    Tick::new(raw.max(0.0) as u64)
}

pub fn hit_test_tempo_point(
    map: &TempoMap,
    pointer: Vec2,
    scroll_x_ticks: u64,
    pixels_per_tick: f32,
    canvas_height: f32,
) -> Option<Tick> {
    let mut best: Option<(Tick, f32)> = None;
    let radius_sq = TEMPO_POINT_HIT_RADIUS_PX * TEMPO_POINT_HIT_RADIUS_PX;
    for point in &map.tempo_points {
        let px = tick_to_lane_x(point.tick.get(), scroll_x_ticks, pixels_per_tick);
        let bpm = f64::from(point.bpm_milli.get()) / 1_000.0;
        let py = bpm_to_y(bpm, canvas_height);
        let dx = pointer.x - px;
        let dy = pointer.y - py;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= radius_sq && best.is_none_or(|(_, best_d)| dist_sq < best_d) {
            best = Some((point.tick, dist_sq));
        }
    }
    best.map(|(tick, _)| tick)
}

pub fn hit_test_time_signature_marker(
    map: &TempoMap,
    pointer: Vec2,
    scroll_x_ticks: u64,
    pixels_per_tick: f32,
) -> Option<Tick> {
    if pointer.y < 0.0 || pointer.y > TEMPO_TRACK_RULER_HEIGHT_PX {
        return None;
    }
    for point in &map.time_signature_points {
        let x = tick_to_lane_x(point.tick.get(), scroll_x_ticks, pixels_per_tick);
        if pointer.x >= x - 4.0 && pointer.x <= x + TIME_SIG_MARKER_HIT_WIDTH_PX {
            return Some(point.tick);
        }
    }
    None
}

pub fn build_tempo_upsert_op(tick: Tick, bpm_milli: u32, curve: TempoCurve) -> TempoWriteOp {
    TempoWriteOp::UpsertPoint {
        tick,
        bpm_milli: clamp_bpm_milli(bpm_milli),
        curve,
    }
}

pub fn build_tempo_remove_op(tick: Tick) -> Option<TempoWriteOp> {
    if tick == Tick::ZERO {
        None
    } else {
        Some(TempoWriteOp::RemovePoint { tick })
    }
}

pub fn build_tempo_curve_op(tick: Tick, curve: TempoCurve) -> TempoWriteOp {
    TempoWriteOp::SetCurve { tick, curve }
}

pub fn build_time_signature_upsert_op(
    bar: u64,
    numerator: u8,
    denominator: u8,
) -> Option<TimeSignatureWriteOp> {
    if bar == 0
        || !(TIME_SIGNATURE_MIN_NUMERATOR..=TIME_SIGNATURE_MAX_NUMERATOR).contains(&numerator)
    {
        return None;
    }
    let beat_unit = BeatUnit::from_denominator(denominator)?;
    let time_signature = TimeSignature::new(numerator, beat_unit).ok()?;
    Some(TimeSignatureWriteOp::UpsertAtBar {
        bar,
        time_signature,
    })
}

pub fn build_time_signature_remove_op(tick: Tick) -> Option<TimeSignatureWriteOp> {
    if tick == Tick::ZERO {
        None
    } else {
        Some(TimeSignatureWriteOp::RemovePoint { tick })
    }
}

pub const fn build_clip_stretch_action(
    track_id: TrackId,
    clip_id: ClipId,
    mode: AudioStretchMode,
    ratio_milli: Option<StretchRatioMilli>,
) -> TempoTrackAction {
    TempoTrackAction::SetAudioClipStretchMode {
        track_id,
        clip_id,
        mode,
        ratio_milli,
    }
}

pub const fn stretch_mode_label(mode: AudioStretchMode) -> &'static str {
    match mode {
        AudioStretchMode::Off => "关闭伸缩",
        AudioStretchMode::Wsola => "时域平滑",
        AudioStretchMode::TransientPhaseVocoder => "瞬态保护",
    }
}

pub const fn tempo_curve_label(curve: TempoCurve) -> &'static str {
    match curve {
        TempoCurve::Step => "阶跃",
        TempoCurve::Linear => "斜坡",
    }
}

pub fn format_time_signature_badge(ts: TimeSignature) -> String {
    format!("{}/{}", ts.numerator(), ts.beat_unit().denominator())
}
