use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_pitch_blob_canvas_ui::copy::{
    COPY_TOOL_BREATH_SPLIT, COPY_TOOL_FORMANT_SHIFT, COPY_TOOL_PITCH_CENTER, COPY_TOOL_PITCH_DRIFT,
    COPY_TOOL_VIBRATO_DEPTH,
};

pub const VOCAL_BLOB_CANVAS_MAX_PRIMITIVES: usize = 1300;
pub const VOCAL_BLOB_CANVAS_VOICE_LAYERS: usize = 4;

pub const MIDI_MIN_CLAMP: f32 = 24.0;
pub const MIDI_MAX_CLAMP: f32 = 108.0;
pub const DRIFT_CENTS_MIN: f32 = -200.0;
pub const DRIFT_CENTS_MAX: f32 = 200.0;
pub const VIBRATO_DEPTH_PCT_MIN: f32 = 0.0;
pub const VIBRATO_DEPTH_PCT_MAX: f32 = 200.0;
pub const FORMANT_SHIFT_CENTS_MIN: f32 = -1200.0;
pub const FORMANT_SHIFT_CENTS_MAX: f32 = 1200.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BlobEditTool {
    #[default]
    PitchCenter,
    PitchDrift,
    VibratoDepth,
    FormantShift,
    BreathSplit,
}

impl BlobEditTool {
    pub const ALL: [Self; 5] = [
        Self::PitchCenter,
        Self::PitchDrift,
        Self::VibratoDepth,
        Self::FormantShift,
        Self::BreathSplit,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PitchCenter => COPY_TOOL_PITCH_CENTER,
            Self::PitchDrift => COPY_TOOL_PITCH_DRIFT,
            Self::VibratoDepth => COPY_TOOL_VIBRATO_DEPTH,
            Self::FormantShift => COPY_TOOL_FORMANT_SHIFT,
            Self::BreathSplit => COPY_TOOL_BREATH_SPLIT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlobCanvasItem {
    pub blob_id: u64,
    pub start_beat: f32,
    pub duration_beats: f32,
    pub detected_midi: f32,
    pub target_midi: f32,
    pub drift_cents: f32,
    pub vibrato_depth_pct: f32,
    pub formant_shift_cents: f32,
    pub leading_sibilance_ratio: f32,
    pub trailing_breath_ratio: f32,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HarmonyOverlayBlob {
    pub voice_index: u8,
    pub start_beat: f32,
    pub duration_beats: f32,
    pub target_midi: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalPitchBlobCanvasState {
    pub theme_id: DawThemeId,
    pub active_tool: BlobEditTool,
    pub root_pc: u8,
    pub scale_mask_12: u16,
    pub min_visible_midi: u8,
    pub max_visible_midi: u8,
    pub visible_beats: f32,
    pub selected_blob_id: Option<u64>,
    pub focused_harmony_voice: Option<u8>,
    pub show_harmony_overlay: bool,
    pub show_raw_pitch_curve: bool,
    pub show_sibilance_zones: bool,
    pub blobs: Vec<BlobCanvasItem>,
    pub harmony_overlays: Vec<HarmonyOverlayBlob>,
}

impl VocalPitchBlobCanvasState {
    #[must_use]
    pub fn full_load_showcase(theme_id: DawThemeId) -> Self {
        let melody_notes: [f32; 36] = [
            60.0, 62.0, 64.0, 67.0, 65.0, 64.0, 62.0, 60.0, 64.0, 67.0, 69.0, 71.0, 72.0, 69.0,
            67.0, 64.0, 62.0, 65.0, 64.0, 60.0, 57.0, 60.0, 62.0, 64.0, 67.0, 69.0, 67.0, 65.0,
            64.0, 62.0, 60.0, 59.0, 60.0, 64.0, 67.0, 60.0,
        ];
        let mut blobs = Vec::with_capacity(melody_notes.len());
        let mut beat = 0.2_f32;
        for (idx, &target) in melody_notes.iter().enumerate() {
            let duration = if idx % 6 == 3 {
                0.72
            } else if idx % 5 == 0 {
                0.52
            } else {
                0.38
            };
            let detune = match idx % 4 {
                0 => -0.24,
                1 => 0.18,
                2 => -0.14,
                _ => 0.28,
            };
            let drift = match idx % 5 {
                0 => -18.0,
                1 => 14.0,
                2 => -8.0,
                3 => 22.0,
                _ => 6.0,
            };
            let vibrato = 45.0 + ((idx * 17) % 95) as f32;
            let formant = match idx % 6 {
                0 => 120.0,
                2 => -80.0,
                4 => 180.0,
                _ => 0.0,
            };
            let sibilance = if idx % 3 == 0 { 0.16 } else { 0.08 };
            let breath = if idx % 4 == 3 { 0.18 } else { 0.09 };
            let locked = idx == 15;
            blobs.push(BlobCanvasItem {
                blob_id: (idx as u64) + 1,
                start_beat: beat,
                duration_beats: duration,
                detected_midi: target + detune,
                target_midi: target,
                drift_cents: drift,
                vibrato_depth_pct: vibrato,
                formant_shift_cents: formant,
                leading_sibilance_ratio: sibilance,
                trailing_breath_ratio: breath,
                locked,
            });
            beat += duration + 0.04;
        }

        let voice_offsets: [f32; VOCAL_BLOB_CANVAS_VOICE_LAYERS] = [4.0, -3.0, -5.0, -12.0];
        let mut harmony_overlays = Vec::with_capacity(64);
        for (voice_idx, &offset) in voice_offsets.iter().enumerate() {
            for (b_idx, blob) in blobs.iter().enumerate() {
                if b_idx % 2 == 0 && harmony_overlays.len() < 64 {
                    harmony_overlays.push(HarmonyOverlayBlob {
                        voice_index: voice_idx as u8,
                        start_beat: blob.start_beat,
                        duration_beats: blob.duration_beats,
                        target_midi: (blob.target_midi + offset).clamp(48.0, 72.0),
                    });
                }
            }
        }

        Self {
            theme_id,
            active_tool: BlobEditTool::PitchCenter,
            root_pc: 0,
            scale_mask_12: 0x0ab5,
            min_visible_midi: 48,
            max_visible_midi: 72,
            visible_beats: 16.0,
            selected_blob_id: Some(10),
            focused_harmony_voice: Some(0),
            show_harmony_overlay: true,
            show_raw_pitch_curve: true,
            show_sibilance_zones: true,
            blobs,
            harmony_overlays,
        }
    }

    #[must_use]
    pub fn selected_blob(&self) -> Option<&BlobCanvasItem> {
        let id = self.selected_blob_id?;
        self.blobs.iter().find(|item| item.blob_id == id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum VocalPitchBlobCanvasAction {
    SelectTool(BlobEditTool),
    SelectBlob(Option<u64>),
    NudgeSelectedPitchCents(f32),
    AdjustSelectedDriftCents(f32),
    AdjustSelectedVibratoPct(f32),
    AdjustSelectedFormantCents(f32),
    ToggleHarmonyOverlay,
    FocusHarmonyVoice(Option<u8>),
    ToggleRawPitchCurve,
    ToggleSibilanceZones,
}

pub fn apply_vocal_pitch_blob_action(
    state: &mut VocalPitchBlobCanvasState,
    action: &VocalPitchBlobCanvasAction,
) {
    match *action {
        VocalPitchBlobCanvasAction::SelectTool(tool) => {
            state.active_tool = tool;
        }
        VocalPitchBlobCanvasAction::SelectBlob(blob_id) => {
            state.selected_blob_id = match blob_id {
                Some(id) if state.blobs.iter().any(|b| b.blob_id == id) => Some(id),
                _ => None,
            };
        }
        VocalPitchBlobCanvasAction::NudgeSelectedPitchCents(delta_cents) => {
            if !delta_cents.is_finite() {
                return;
            }
            if let Some(id) = state.selected_blob_id
                && let Some(blob) = state.blobs.iter_mut().find(|b| b.blob_id == id)
                && !blob.locked
            {
                blob.target_midi =
                    (blob.target_midi + delta_cents / 100.0).clamp(MIDI_MIN_CLAMP, MIDI_MAX_CLAMP);
            }
        }
        VocalPitchBlobCanvasAction::AdjustSelectedDriftCents(delta_cents) => {
            if !delta_cents.is_finite() {
                return;
            }
            if let Some(id) = state.selected_blob_id
                && let Some(blob) = state.blobs.iter_mut().find(|b| b.blob_id == id)
                && !blob.locked
            {
                blob.drift_cents =
                    (blob.drift_cents + delta_cents).clamp(DRIFT_CENTS_MIN, DRIFT_CENTS_MAX);
            }
        }
        VocalPitchBlobCanvasAction::AdjustSelectedVibratoPct(delta_pct) => {
            if !delta_pct.is_finite() {
                return;
            }
            if let Some(id) = state.selected_blob_id
                && let Some(blob) = state.blobs.iter_mut().find(|b| b.blob_id == id)
                && !blob.locked
            {
                blob.vibrato_depth_pct = (blob.vibrato_depth_pct + delta_pct)
                    .clamp(VIBRATO_DEPTH_PCT_MIN, VIBRATO_DEPTH_PCT_MAX);
            }
        }
        VocalPitchBlobCanvasAction::AdjustSelectedFormantCents(delta_cents) => {
            if !delta_cents.is_finite() {
                return;
            }
            if let Some(id) = state.selected_blob_id
                && let Some(blob) = state.blobs.iter_mut().find(|b| b.blob_id == id)
                && !blob.locked
            {
                blob.formant_shift_cents = (blob.formant_shift_cents + delta_cents)
                    .clamp(FORMANT_SHIFT_CENTS_MIN, FORMANT_SHIFT_CENTS_MAX);
            }
        }
        VocalPitchBlobCanvasAction::ToggleHarmonyOverlay => {
            state.show_harmony_overlay = !state.show_harmony_overlay;
        }
        VocalPitchBlobCanvasAction::FocusHarmonyVoice(voice) => {
            state.focused_harmony_voice =
                voice.filter(|&v| usize::from(v) < VOCAL_BLOB_CANVAS_VOICE_LAYERS);
        }
        VocalPitchBlobCanvasAction::ToggleRawPitchCurve => {
            state.show_raw_pitch_curve = !state.show_raw_pitch_curve;
        }
        VocalPitchBlobCanvasAction::ToggleSibilanceZones => {
            state.show_sibilance_zones = !state.show_sibilance_zones;
        }
    }
}

#[must_use]
pub const fn is_pitch_in_scale(midi: u8, root_pc: u8, scale_mask_12: u16) -> bool {
    let degree = ((midi % 12) + 12 - (root_pc % 12)) % 12;
    ((scale_mask_12 >> degree) & 1) != 0
}

#[must_use]
pub const fn is_black_key(midi: u8) -> bool {
    matches!(midi % 12, 1 | 3 | 6 | 8 | 10)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VocalPitchBlobRenderStats {
    pub chrome_primitives: usize,
    pub ruler_and_grid_primitives: usize,
    pub harmony_overlay_primitives: usize,
    pub blob_and_curve_primitives: usize,
    pub handle_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalPitchBlobCanvasLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub tool_pill_rects: [Rect; 5],
    pub toggle_harmony_rect: Rect,
    pub toggle_raw_curve_rect: Rect,
    pub toggle_sibilance_rect: Rect,
    pub readout_rect: Rect,
    pub ruler_corner_rect: Rect,
    pub beat_ruler_rect: Rect,
    pub piano_ruler_rect: Rect,
    pub canvas_plot_rect: Rect,
    pub footer_rect: Rect,
    pub voice_focus_rects: [Rect; VOCAL_BLOB_CANVAS_VOICE_LAYERS],
    pub voice_all_rect: Rect,
}

impl VocalPitchBlobCanvasLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = viewport_size.x.max(640.0);
        let height = viewport_size.y.max(480.0);
        let pad = 12.0_f32;
        let inner_w = width - pad * 2.0;

        let root_rect = Rect::new(0.0, 0.0, width, height);
        let header_h = 84.0_f32;
        let header_rect = Rect::new(pad, pad, inner_w, header_h);

        let toggle_w = 88.0_f32;
        let toggle_h = 26.0_f32;
        let toggle_gap = 8.0_f32;
        let toggle_y = header_rect.origin.y + 10.0;
        let toggle_sibilance_x = header_rect.origin.x + header_rect.size.x - 12.0 - toggle_w;
        let toggle_raw_x = toggle_sibilance_x - toggle_gap - toggle_w;
        let toggle_harmony_x = toggle_raw_x - toggle_gap - toggle_w;

        let toggle_harmony_rect = Rect::new(toggle_harmony_x, toggle_y, toggle_w, toggle_h);
        let toggle_raw_curve_rect = Rect::new(toggle_raw_x, toggle_y, toggle_w, toggle_h);
        let toggle_sibilance_rect = Rect::new(toggle_sibilance_x, toggle_y, toggle_w, toggle_h);

        let tool_y = header_rect.origin.y + 48.0;
        let tool_h = 26.0_f32;
        let tool_w = 76.0_f32;
        let tool_gap = 6.0_f32;
        let mut tool_pill_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 5];
        for (idx, slot) in tool_pill_rects.iter_mut().enumerate() {
            let x = header_rect.origin.x + 12.0 + (idx as f32) * (tool_w + tool_gap);
            *slot = Rect::new(x, tool_y, tool_w, tool_h);
        }

        let readout_x = header_rect.origin.x + 12.0 + 5.0 * (tool_w + tool_gap) + 8.0;
        let readout_w = (header_rect.origin.x + header_rect.size.x - 12.0 - readout_x).max(120.0);
        let readout_rect = Rect::new(readout_x, tool_y, readout_w, tool_h);

        let footer_h = 44.0_f32;
        let footer_y = height - pad - footer_h;
        let footer_rect = Rect::new(pad, footer_y, inner_w, footer_h);

        let work_top = header_rect.origin.y + header_rect.size.y + 10.0;
        let work_h = (footer_y - 10.0 - work_top).max(160.0);
        let ruler_w = 78.0_f32;
        let beat_ruler_h = 24.0_f32;

        let ruler_corner_rect = Rect::new(pad, work_top, ruler_w, beat_ruler_h);
        let beat_ruler_rect = Rect::new(pad + ruler_w, work_top, inner_w - ruler_w, beat_ruler_h);
        let piano_ruler_rect =
            Rect::new(pad, work_top + beat_ruler_h, ruler_w, work_h - beat_ruler_h);
        let canvas_plot_rect = Rect::new(
            pad + ruler_w,
            work_top + beat_ruler_h,
            inner_w - ruler_w,
            work_h - beat_ruler_h,
        );

        let chip_y = footer_rect.origin.y + 9.0;
        let chip_h = 26.0_f32;
        let chip_w = 76.0_f32;
        let chip_gap = 6.0_f32;
        let voice_all_rect = Rect::new(footer_rect.origin.x + 12.0, chip_y, chip_w, chip_h);
        let mut voice_focus_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); VOCAL_BLOB_CANVAS_VOICE_LAYERS];
        for (idx, slot) in voice_focus_rects.iter_mut().enumerate() {
            let x = voice_all_rect.origin.x
                + voice_all_rect.size.x
                + chip_gap
                + (idx as f32) * (chip_w + chip_gap);
            *slot = Rect::new(x, chip_y, chip_w, chip_h);
        }

        Self {
            root_rect,
            header_rect,
            tool_pill_rects,
            toggle_harmony_rect,
            toggle_raw_curve_rect,
            toggle_sibilance_rect,
            readout_rect,
            ruler_corner_rect,
            beat_ruler_rect,
            piano_ruler_rect,
            canvas_plot_rect,
            footer_rect,
            voice_focus_rects,
            voice_all_rect,
        }
    }

    #[must_use]
    pub fn rect_contains(rect: Rect, point: Vec2) -> bool {
        point.x >= rect.origin.x
            && point.x <= rect.origin.x + rect.size.x
            && point.y >= rect.origin.y
            && point.y <= rect.origin.y + rect.size.y
    }

    #[must_use]
    pub fn beat_to_x(&self, beat: f32, visible_beats: f32) -> f32 {
        let span = visible_beats.max(1.0);
        let norm = (beat / span).clamp(0.0, 1.0);
        self.canvas_plot_rect.origin.x + norm * self.canvas_plot_rect.size.x
    }

    #[must_use]
    pub fn semitone_height(&self, min_midi: u8, max_midi: u8) -> f32 {
        let count = usize::from(max_midi.saturating_sub(min_midi)) + 1;
        self.canvas_plot_rect.size.y / (count.max(1) as f32)
    }

    #[must_use]
    pub fn midi_to_y(&self, midi: f32, min_midi: u8, max_midi: u8) -> f32 {
        let row_h = self.semitone_height(min_midi, max_midi);
        let max_f = f32::from(max_midi);
        let min_f = f32::from(min_midi);
        let clamped = midi.clamp(min_f, max_f);
        let y = self.canvas_plot_rect.origin.y + (max_f - clamped + 0.5) * row_h;
        y.clamp(
            self.canvas_plot_rect.origin.y + 2.0,
            self.canvas_plot_rect.origin.y + self.canvas_plot_rect.size.y - 2.0,
        )
    }

    #[must_use]
    pub fn blob_rect(
        &self,
        start_beat: f32,
        duration_beats: f32,
        target_midi: f32,
        state: &VocalPitchBlobCanvasState,
    ) -> Option<Rect> {
        let visible = state.visible_beats.max(1.0);
        let end_beat = start_beat + duration_beats.max(0.05);
        if end_beat <= 0.0 || start_beat >= visible {
            return None;
        }
        let min_f = f32::from(state.min_visible_midi);
        let max_f = f32::from(state.max_visible_midi);
        if target_midi < min_f - 0.5 || target_midi > max_f + 0.5 {
            return None;
        }
        let x0 = self.beat_to_x(start_beat.max(0.0), visible);
        let x1 = self.beat_to_x(end_beat.min(visible), visible);
        let w = (x1 - x0).max(8.0);
        let clamped_x0 = x0.min(self.canvas_plot_rect.origin.x + self.canvas_plot_rect.size.x - w);
        let row_h = self.semitone_height(state.min_visible_midi, state.max_visible_midi);
        let blob_h = (row_h * 0.74).clamp(10.0, 24.0);
        let center_y = self.midi_to_y(target_midi, state.min_visible_midi, state.max_visible_midi);
        let y0 = (center_y - blob_h * 0.5).clamp(
            self.canvas_plot_rect.origin.y + 1.0,
            self.canvas_plot_rect.origin.y + self.canvas_plot_rect.size.y - blob_h - 1.0,
        );
        Some(Rect::new(clamped_x0, y0, w, blob_h))
    }
}
