use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_pad_matrix_ui::copy::{
    COPY_RR_CYCLE, COPY_RR_OFF, COPY_RR_PING_PONG, COPY_RR_RANDOM, COPY_STATUS_AUTO_SLICED,
    COPY_STATUS_EXPORTED_MIDI, COPY_STATUS_MAPPED_16_PADS, COPY_STATUS_READY, DEFAULT_PAD_LABELS,
    format_pad_triggered_status, format_slice_moved_status,
};

pub type Draw2dRect = Rect;
pub type Draw2dCommandList = Vec<Draw2dCommand>;

pub const DRUM_PAD_MATRIX_MAX_PRIMITIVES: usize = 1250;
pub const PAD_BANK_COUNT: usize = 4;
pub const PADS_PER_BANK: usize = 16;
pub const PAD_GRID_COLS: usize = 4;
pub const PAD_GRID_ROWS: usize = 4;
pub const MAX_SLICE_MARKERS: usize = 16;
pub const MAX_CHOKE_GROUP: u8 = 16;
pub const QUICK_PARAM_COUNT: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PadBank {
    #[default]
    BankA,
    BankB,
    BankC,
    BankD,
}

impl PadBank {
    pub const ALL: [Self; PAD_BANK_COUNT] = [Self::BankA, Self::BankB, Self::BankC, Self::BankD];

    #[must_use]
    pub const fn index(self) -> u8 {
        match self {
            Self::BankA => 0,
            Self::BankB => 1,
            Self::BankC => 2,
            Self::BankD => 3,
        }
    }

    #[must_use]
    pub const fn from_index(index: u8) -> Self {
        match index % 4 {
            0 => Self::BankA,
            1 => Self::BankB,
            2 => Self::BankC,
            _ => Self::BankD,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PadRoundRobinMode {
    #[default]
    Off,
    Cycle,
    PingPong,
    DeterministicRandom,
}

impl PadRoundRobinMode {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::Cycle,
            Self::Cycle => Self::PingPong,
            Self::PingPong => Self::DeterministicRandom,
            Self::DeterministicRandom => Self::Off,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Off => COPY_RR_OFF,
            Self::Cycle => COPY_RR_CYCLE,
            Self::PingPong => COPY_RR_PING_PONG,
            Self::DeterministicRandom => COPY_RR_RANDOM,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadQuickParams {
    pub pitch_semitones: i8,
    pub decay_ms: u16,
    pub transient_attack_pct: i8,
    pub choke_group: u8,
    pub round_robin_mode: PadRoundRobinMode,
}

impl Default for PadQuickParams {
    fn default() -> Self {
        Self {
            pitch_semitones: 0,
            decay_ms: 280,
            transient_attack_pct: 0,
            choke_group: 0,
            round_robin_mode: PadRoundRobinMode::Off,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumPadMatrixViewState {
    pub active_bank: PadBank,
    pub selected_pad: u8,
    pub hovered_pad: Option<u8>,
    pub dragging_slice: Option<u8>,
    pub waveform_zoom: f32,
    pub quick_params: [PadQuickParams; PADS_PER_BANK],
    pub status_message: String,
}

impl Default for DrumPadMatrixViewState {
    fn default() -> Self {
        Self {
            active_bank: PadBank::BankA,
            selected_pad: 0,
            hovered_pad: None,
            dragging_slice: None,
            waveform_zoom: 1.0,
            quick_params: [PadQuickParams::default(); PADS_PER_BANK],
            status_message: COPY_STATUS_READY.to_string(),
        }
    }
}

impl DrumPadMatrixViewState {
    #[must_use]
    pub fn selected_quick_params(&self) -> PadQuickParams {
        let idx = (self.selected_pad as usize).min(PADS_PER_BANK - 1);
        self.quick_params[idx]
    }

    pub fn set_waveform_zoom(&mut self, zoom: f32) {
        if zoom.is_finite() {
            self.waveform_zoom = zoom.clamp(1.0, 8.0);
        }
    }

    pub fn begin_slice_drag(&mut self, slice_index: u8) {
        if (slice_index as usize) < MAX_SLICE_MARKERS {
            self.dragging_slice = Some(slice_index);
        }
    }

    pub fn end_slice_drag(&mut self) {
        self.dragging_slice = None;
    }

    pub fn apply_action(&mut self, action: &DrumPadMatrixAction) {
        match *action {
            DrumPadMatrixAction::SelectBank(bank_idx) => {
                self.active_bank = PadBank::from_index(bank_idx);
                self.dragging_slice = None;
            }
            DrumPadMatrixAction::SelectPad(pad_idx) => {
                self.selected_pad = pad_idx.min((PADS_PER_BANK - 1) as u8);
            }
            DrumPadMatrixAction::TriggerPad {
                pad_index,
                velocity,
            } => {
                let clamped = pad_index.min((PADS_PER_BANK - 1) as u8);
                self.selected_pad = clamped;
                self.status_message = format_pad_triggered_status(clamped, velocity.min(127));
            }
            DrumPadMatrixAction::TogglePadMute(pad_index) => {
                self.selected_pad = pad_index.min((PADS_PER_BANK - 1) as u8);
            }
            DrumPadMatrixAction::TogglePadSolo(pad_index) => {
                self.selected_pad = pad_index.min((PADS_PER_BANK - 1) as u8);
            }
            DrumPadMatrixAction::SetChokeGroup { pad_index, group } => {
                let idx = (pad_index as usize).min(PADS_PER_BANK - 1);
                self.selected_pad = idx as u8;
                self.quick_params[idx].choke_group = group.min(MAX_CHOKE_GROUP);
            }
            DrumPadMatrixAction::MoveSliceMarker {
                slice_index,
                norm_pos,
            } => {
                if (slice_index as usize) < MAX_SLICE_MARKERS {
                    self.dragging_slice = Some(slice_index);
                    let clamped = if norm_pos.is_finite() {
                        norm_pos.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    self.status_message = format_slice_moved_status(slice_index, clamped);
                }
            }
            DrumPadMatrixAction::AutoSliceLoop => {
                self.dragging_slice = None;
                self.status_message = COPY_STATUS_AUTO_SLICED.to_string();
            }
            DrumPadMatrixAction::MapSlicesTo16Pads => {
                self.dragging_slice = None;
                self.status_message = COPY_STATUS_MAPPED_16_PADS.to_string();
            }
            DrumPadMatrixAction::ExportSliceMidi => {
                self.dragging_slice = None;
                self.status_message = COPY_STATUS_EXPORTED_MIDI.to_string();
            }
            DrumPadMatrixAction::AdjustPadPitch {
                pad_index,
                delta_semitones,
            } => {
                let idx = (pad_index as usize).min(PADS_PER_BANK - 1);
                self.quick_params[idx].pitch_semitones = self.quick_params[idx]
                    .pitch_semitones
                    .saturating_add(delta_semitones)
                    .clamp(-24, 24);
            }
            DrumPadMatrixAction::AdjustPadDecay {
                pad_index,
                delta_ms,
            } => {
                let idx = (pad_index as usize).min(PADS_PER_BANK - 1);
                let current = i32::from(self.quick_params[idx].decay_ms);
                let next = (current + i32::from(delta_ms)).clamp(20, 4000);
                self.quick_params[idx].decay_ms = next as u16;
            }
            DrumPadMatrixAction::AdjustPadTransient {
                pad_index,
                delta_pct,
            } => {
                let idx = (pad_index as usize).min(PADS_PER_BANK - 1);
                self.quick_params[idx].transient_attack_pct = self.quick_params[idx]
                    .transient_attack_pct
                    .saturating_add(delta_pct)
                    .clamp(-100, 100);
            }
            DrumPadMatrixAction::CyclePadRoundRobin { pad_index } => {
                let idx = (pad_index as usize).min(PADS_PER_BANK - 1);
                self.quick_params[idx].round_robin_mode =
                    self.quick_params[idx].round_robin_mode.next();
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumPadTileViewModel {
    pub pad_index: u8,
    pub label: String,
    pub velocity_norm: f32,
    pub meter_peak: f32,
    pub choke_group: u8,
    pub layer_count: u8,
    pub muted: bool,
    pub soloed: bool,
    pub triggered: bool,
}

impl DrumPadTileViewModel {
    #[must_use]
    pub fn default_bank() -> [Self; PADS_PER_BANK] {
        std::array::from_fn(|i| Self {
            pad_index: i as u8,
            label: DEFAULT_PAD_LABELS[i].to_string(),
            velocity_norm: 0.78,
            meter_peak: 0.0,
            choke_group: if i == 2 || i == 3 { 1 } else { 0 },
            layer_count: 1,
            muted: false,
            soloed: false,
            triggered: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumSlicePreviewViewModel {
    pub peaks: Vec<f32>,
    pub slice_positions_norm: Vec<f32>,
    pub selected_slice: Option<u8>,
    pub source_bpm_text: String,
}

impl Default for DrumSlicePreviewViewModel {
    fn default() -> Self {
        Self {
            peaks: Vec::new(),
            slice_positions_norm: Vec::new(),
            selected_slice: None,
            source_bpm_text: "120.0 拍/分".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DrumPadMatrixAction {
    SelectBank(u8),
    TriggerPad { pad_index: u8, velocity: u8 },
    SelectPad(u8),
    TogglePadMute(u8),
    TogglePadSolo(u8),
    SetChokeGroup { pad_index: u8, group: u8 },
    MoveSliceMarker { slice_index: u8, norm_pos: f32 },
    AutoSliceLoop,
    MapSlicesTo16Pads,
    ExportSliceMidi,
    AdjustPadPitch { pad_index: u8, delta_semitones: i8 },
    AdjustPadDecay { pad_index: u8, delta_ms: i16 },
    AdjustPadTransient { pad_index: u8, delta_pct: i8 },
    CyclePadRoundRobin { pad_index: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumPadMatrixHitTarget {
    BankTab(u8),
    PadTile(u8),
    PadMuteBadge(u8),
    PadSoloBadge(u8),
    PadChokeBadge(u8),
    SliceMarkerHandle(u8),
    WaveformArea,
    AutoSliceButton,
    MapTo16PadsButton,
    ExportMidiButton,
    QuickParamPitch,
    QuickParamDecay,
    QuickParamTransient,
    QuickParamChoke,
    QuickParamRoundRobin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumPadMatrixLayoutMetrics {
    pub root_rect: Draw2dRect,
    pub header_rect: Draw2dRect,
    pub bank_tab_rects: [Draw2dRect; PAD_BANK_COUNT],
    pub pad_grid_rect: Draw2dRect,
    pub pad_rects: [Draw2dRect; PADS_PER_BANK],
    pub pad_mute_rects: [Draw2dRect; PADS_PER_BANK],
    pub pad_solo_rects: [Draw2dRect; PADS_PER_BANK],
    pub pad_choke_rects: [Option<Draw2dRect>; PADS_PER_BANK],
    pub quick_param_bar_rect: Draw2dRect,
    pub quick_param_rects: [Draw2dRect; QUICK_PARAM_COUNT],
    pub slice_panel_rect: Draw2dRect,
    pub waveform_rect: Draw2dRect,
    pub slice_handle_rects: [Option<Draw2dRect>; MAX_SLICE_MARKERS],
    pub slice_count: usize,
    pub auto_slice_btn_rect: Draw2dRect,
    pub map_pads_btn_rect: Draw2dRect,
    pub export_midi_btn_rect: Draw2dRect,
    pub primitive_count: usize,
}

impl DrumPadMatrixLayoutMetrics {
    #[must_use]
    pub fn compute(
        viewport: Draw2dRect,
        pads: &[DrumPadTileViewModel; PADS_PER_BANK],
        slice_positions_norm: &[f32],
    ) -> Self {
        let root_w = viewport.size.x.max(480.0);
        let root_h = viewport.size.y.max(360.0);
        let root_rect = Rect::new(viewport.origin.x, viewport.origin.y, root_w, root_h);

        let outer_pad = 10.0;
        let gap = 8.0;
        let inner_x = root_rect.origin.x + outer_pad;
        let inner_y = root_rect.origin.y + outer_pad;
        let inner_w = (root_w - outer_pad * 2.0).max(200.0);
        let inner_h = (root_h - outer_pad * 2.0).max(200.0);

        let header_h = 44.0;
        let header_rect = Rect::new(inner_x, inner_y, inner_w, header_h);

        let bank_btn_w = 56.0;
        let bank_btn_h = 26.0;
        let bank_gap = 6.0;
        let bank_group_w = bank_btn_w * PAD_BANK_COUNT as f32 + bank_gap * 3.0;
        let bank_start_x = (header_rect.origin.x + header_rect.size.x - bank_group_w - 10.0)
            .max(header_rect.origin.x + 180.0);
        let bank_y = header_rect.origin.y + (header_h - bank_btn_h) * 0.5;
        let bank_tab_rects = std::array::from_fn(|i| {
            Rect::new(
                bank_start_x + i as f32 * (bank_btn_w + bank_gap),
                bank_y,
                bank_btn_w,
                bank_btn_h,
            )
        });

        let body_y = header_rect.origin.y + header_h + gap;
        let body_h = (inner_h - header_h - gap).max(160.0);
        let stacked = inner_w < 860.0;

        let (left_col_rect, slice_panel_rect) = if stacked {
            let top_h = (body_h * 0.62).max(180.0);
            let bottom_h = (body_h - top_h - gap).max(110.0);
            (
                Rect::new(inner_x, body_y, inner_w, top_h),
                Rect::new(inner_x, body_y + top_h + gap, inner_w, bottom_h),
            )
        } else {
            let left_w = (inner_w * 0.56).max(360.0);
            let right_w = (inner_w - left_w - gap).max(240.0);
            (
                Rect::new(inner_x, body_y, left_w, body_h),
                Rect::new(inner_x + left_w + gap, body_y, right_w, body_h),
            )
        };

        let quick_bar_h = 62.0;
        let pad_grid_h = (left_col_rect.size.y - quick_bar_h - gap).max(140.0);
        let pad_grid_rect = Rect::new(
            left_col_rect.origin.x,
            left_col_rect.origin.y,
            left_col_rect.size.x,
            pad_grid_h,
        );
        let quick_param_bar_rect = Rect::new(
            left_col_rect.origin.x,
            pad_grid_rect.origin.y + pad_grid_h + gap,
            left_col_rect.size.x,
            quick_bar_h,
        );

        let pad_gap = 6.0;
        let pad_w = ((pad_grid_rect.size.x - pad_gap * 3.0) / PAD_GRID_COLS as f32).max(48.0);
        let pad_h = ((pad_grid_rect.size.y - pad_gap * 3.0) / PAD_GRID_ROWS as f32).max(36.0);

        let pad_rects: [Draw2dRect; PADS_PER_BANK] = std::array::from_fn(|i| {
            let row = i / PAD_GRID_COLS;
            let col = i % PAD_GRID_COLS;
            Rect::new(
                pad_grid_rect.origin.x + col as f32 * (pad_w + pad_gap),
                pad_grid_rect.origin.y + row as f32 * (pad_h + pad_gap),
                pad_w,
                pad_h,
            )
        });

        let badge_w = 20.0;
        let badge_h = 16.0;
        let pad_mute_rects: [Draw2dRect; PADS_PER_BANK] = std::array::from_fn(|i| {
            let r = pad_rects[i];
            Rect::new(
                r.origin.x + 6.0,
                r.origin.y + r.size.y - badge_h - 8.0,
                badge_w,
                badge_h,
            )
        });

        let pad_solo_rects: [Draw2dRect; PADS_PER_BANK] = std::array::from_fn(|i| {
            let r = pad_rects[i];
            Rect::new(
                r.origin.x + 6.0 + badge_w + 4.0,
                r.origin.y + r.size.y - badge_h - 8.0,
                badge_w,
                badge_h,
            )
        });

        let pad_choke_rects: [Option<Draw2dRect>; PADS_PER_BANK] = std::array::from_fn(|i| {
            if pads[i].choke_group == 0 {
                None
            } else {
                let r = pad_rects[i];
                let choke_w = 46.0_f32.min((r.size.x - 58.0).max(28.0));
                Some(Rect::new(
                    r.origin.x + r.size.x - choke_w - 6.0,
                    r.origin.y + r.size.y - badge_h - 8.0,
                    choke_w,
                    badge_h,
                ))
            }
        });

        let param_inner_x = quick_param_bar_rect.origin.x + 8.0;
        let param_inner_y = quick_param_bar_rect.origin.y + 22.0;
        let param_inner_w = (quick_param_bar_rect.size.x - 16.0).max(120.0);
        let param_gap = 6.0;
        let param_card_w = ((param_inner_w - param_gap * (QUICK_PARAM_COUNT - 1) as f32)
            / QUICK_PARAM_COUNT as f32)
            .max(36.0);
        let param_card_h = (quick_param_bar_rect.size.y - 28.0).max(24.0);
        let quick_param_rects = std::array::from_fn(|i| {
            Rect::new(
                param_inner_x + i as f32 * (param_card_w + param_gap),
                param_inner_y,
                param_card_w,
                param_card_h,
            )
        });

        let slice_inner_x = slice_panel_rect.origin.x + 10.0;
        let slice_inner_y = slice_panel_rect.origin.y + 10.0;
        let slice_inner_w = (slice_panel_rect.size.x - 20.0).max(160.0);
        let slice_header_h = 34.0;
        let slice_footer_h = 32.0;
        let waveform_y = slice_inner_y + slice_header_h + 6.0;
        let waveform_h =
            (slice_panel_rect.size.y - 20.0 - slice_header_h - slice_footer_h - 14.0).max(60.0);
        let waveform_rect = Rect::new(slice_inner_x, waveform_y, slice_inner_w, waveform_h);

        let slice_count = slice_positions_norm.len().min(MAX_SLICE_MARKERS);
        let handle_w = 18.0;
        let handle_h = 16.0;
        let slice_handle_rects = std::array::from_fn(|i| {
            if i < slice_count {
                let raw_pos = slice_positions_norm[i];
                let norm = if raw_pos.is_finite() {
                    raw_pos.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let cx = waveform_rect.origin.x + norm * waveform_rect.size.x;
                let hx = (cx - handle_w * 0.5).clamp(
                    waveform_rect.origin.x,
                    (waveform_rect.origin.x + waveform_rect.size.x - handle_w)
                        .max(waveform_rect.origin.x),
                );
                Some(Rect::new(
                    hx,
                    waveform_rect.origin.y + 2.0,
                    handle_w,
                    handle_h,
                ))
            } else {
                None
            }
        });

        let btn_y = waveform_rect.origin.y + waveform_rect.size.y + 8.0;
        let btn_h = 28.0;
        let btn_gap = 6.0;
        let btn_w = ((slice_inner_w - btn_gap * 2.0) / 3.0).max(56.0);
        let auto_slice_btn_rect = Rect::new(slice_inner_x, btn_y, btn_w, btn_h);
        let map_pads_btn_rect = Rect::new(slice_inner_x + btn_w + btn_gap, btn_y, btn_w, btn_h);
        let export_midi_btn_rect =
            Rect::new(slice_inner_x + (btn_w + btn_gap) * 2.0, btn_y, btn_w, btn_h);

        Self {
            root_rect,
            header_rect,
            bank_tab_rects,
            pad_grid_rect,
            pad_rects,
            pad_mute_rects,
            pad_solo_rects,
            pad_choke_rects,
            quick_param_bar_rect,
            quick_param_rects,
            slice_panel_rect,
            waveform_rect,
            slice_handle_rects,
            slice_count,
            auto_slice_btn_rect,
            map_pads_btn_rect,
            export_midi_btn_rect,
            primitive_count: 0,
        }
    }
}

#[must_use]
fn rect_contains(rect: Draw2dRect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_drum_pad_matrix(
    metrics: &DrumPadMatrixLayoutMetrics,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<DrumPadMatrixHitTarget> {
    if !pointer_x.is_finite() || !pointer_y.is_finite() {
        return None;
    }
    if !rect_contains(metrics.root_rect, pointer_x, pointer_y) {
        return None;
    }

    for (idx, rect) in metrics.bank_tab_rects.iter().enumerate() {
        if rect_contains(*rect, pointer_x, pointer_y) {
            return Some(DrumPadMatrixHitTarget::BankTab(idx as u8));
        }
    }

    if rect_contains(metrics.auto_slice_btn_rect, pointer_x, pointer_y) {
        return Some(DrumPadMatrixHitTarget::AutoSliceButton);
    }
    if rect_contains(metrics.map_pads_btn_rect, pointer_x, pointer_y) {
        return Some(DrumPadMatrixHitTarget::MapTo16PadsButton);
    }
    if rect_contains(metrics.export_midi_btn_rect, pointer_x, pointer_y) {
        return Some(DrumPadMatrixHitTarget::ExportMidiButton);
    }

    for (idx, maybe_rect) in metrics.slice_handle_rects.iter().enumerate().rev() {
        if let Some(rect) = maybe_rect
            && rect_contains(*rect, pointer_x, pointer_y)
        {
            return Some(DrumPadMatrixHitTarget::SliceMarkerHandle(idx as u8));
        }
    }

    if rect_contains(metrics.waveform_rect, pointer_x, pointer_y) {
        return Some(DrumPadMatrixHitTarget::WaveformArea);
    }

    for i in 0..PADS_PER_BANK {
        if rect_contains(metrics.pad_mute_rects[i], pointer_x, pointer_y) {
            return Some(DrumPadMatrixHitTarget::PadMuteBadge(i as u8));
        }
        if rect_contains(metrics.pad_solo_rects[i], pointer_x, pointer_y) {
            return Some(DrumPadMatrixHitTarget::PadSoloBadge(i as u8));
        }
        if let Some(choke_rect) = metrics.pad_choke_rects[i]
            && rect_contains(choke_rect, pointer_x, pointer_y)
        {
            return Some(DrumPadMatrixHitTarget::PadChokeBadge(i as u8));
        }
        if rect_contains(metrics.pad_rects[i], pointer_x, pointer_y) {
            return Some(DrumPadMatrixHitTarget::PadTile(i as u8));
        }
    }

    let param_targets = [
        DrumPadMatrixHitTarget::QuickParamPitch,
        DrumPadMatrixHitTarget::QuickParamDecay,
        DrumPadMatrixHitTarget::QuickParamTransient,
        DrumPadMatrixHitTarget::QuickParamChoke,
        DrumPadMatrixHitTarget::QuickParamRoundRobin,
    ];
    for (idx, target) in param_targets.iter().enumerate() {
        if rect_contains(metrics.quick_param_rects[idx], pointer_x, pointer_y) {
            return Some(*target);
        }
    }

    None
}

#[must_use]
pub fn resolve_pointer_down_action(
    state: &DrumPadMatrixViewState,
    metrics: &DrumPadMatrixLayoutMetrics,
    pointer: Vec2,
) -> Option<DrumPadMatrixAction> {
    let target = hit_test_drum_pad_matrix(metrics, pointer.x, pointer.y)?;
    match target {
        DrumPadMatrixHitTarget::BankTab(bank_idx) => {
            Some(DrumPadMatrixAction::SelectBank(bank_idx))
        }
        DrumPadMatrixHitTarget::PadTile(pad_idx) => {
            let rect = metrics.pad_rects[pad_idx as usize];
            let norm_y = if rect.size.y > 0.0 {
                1.0 - ((pointer.y - rect.origin.y) / rect.size.y).clamp(0.0, 1.0)
            } else {
                0.8
            };
            let velocity = (24.0 + norm_y * 103.0).round().clamp(1.0, 127.0) as u8;
            Some(DrumPadMatrixAction::TriggerPad {
                pad_index: pad_idx,
                velocity,
            })
        }
        DrumPadMatrixHitTarget::PadMuteBadge(pad_idx) => {
            Some(DrumPadMatrixAction::TogglePadMute(pad_idx))
        }
        DrumPadMatrixHitTarget::PadSoloBadge(pad_idx) => {
            Some(DrumPadMatrixAction::TogglePadSolo(pad_idx))
        }
        DrumPadMatrixHitTarget::PadChokeBadge(pad_idx) => {
            let cur = state.quick_params[pad_idx as usize].choke_group;
            let next_group = if cur >= MAX_CHOKE_GROUP { 0 } else { cur + 1 };
            Some(DrumPadMatrixAction::SetChokeGroup {
                pad_index: pad_idx,
                group: next_group,
            })
        }
        DrumPadMatrixHitTarget::SliceMarkerHandle(slice_idx) => {
            let norm_pos = pointer_x_to_waveform_norm(metrics.waveform_rect, pointer.x);
            Some(DrumPadMatrixAction::MoveSliceMarker {
                slice_index: slice_idx,
                norm_pos,
            })
        }
        DrumPadMatrixHitTarget::WaveformArea => None,
        DrumPadMatrixHitTarget::AutoSliceButton => Some(DrumPadMatrixAction::AutoSliceLoop),
        DrumPadMatrixHitTarget::MapTo16PadsButton => Some(DrumPadMatrixAction::MapSlicesTo16Pads),
        DrumPadMatrixHitTarget::ExportMidiButton => Some(DrumPadMatrixAction::ExportSliceMidi),
        DrumPadMatrixHitTarget::QuickParamPitch => Some(DrumPadMatrixAction::AdjustPadPitch {
            pad_index: state.selected_pad,
            delta_semitones: 1,
        }),
        DrumPadMatrixHitTarget::QuickParamDecay => Some(DrumPadMatrixAction::AdjustPadDecay {
            pad_index: state.selected_pad,
            delta_ms: 40,
        }),
        DrumPadMatrixHitTarget::QuickParamTransient => {
            Some(DrumPadMatrixAction::AdjustPadTransient {
                pad_index: state.selected_pad,
                delta_pct: 5,
            })
        }
        DrumPadMatrixHitTarget::QuickParamChoke => {
            let cur = state.selected_quick_params().choke_group;
            let next_group = if cur >= MAX_CHOKE_GROUP { 0 } else { cur + 1 };
            Some(DrumPadMatrixAction::SetChokeGroup {
                pad_index: state.selected_pad,
                group: next_group,
            })
        }
        DrumPadMatrixHitTarget::QuickParamRoundRobin => {
            Some(DrumPadMatrixAction::CyclePadRoundRobin {
                pad_index: state.selected_pad,
            })
        }
    }
}

#[must_use]
pub fn resolve_slice_drag_action(
    state: &DrumPadMatrixViewState,
    metrics: &DrumPadMatrixLayoutMetrics,
    pointer_x: f32,
) -> Option<DrumPadMatrixAction> {
    let slice_index = state.dragging_slice?;
    if !pointer_x.is_finite() {
        return None;
    }
    let norm_pos = pointer_x_to_waveform_norm(metrics.waveform_rect, pointer_x);
    Some(DrumPadMatrixAction::MoveSliceMarker {
        slice_index,
        norm_pos,
    })
}

#[must_use]
pub fn pointer_x_to_waveform_norm(waveform_rect: Draw2dRect, pointer_x: f32) -> f32 {
    if waveform_rect.size.x <= 0.0 || !pointer_x.is_finite() {
        return 0.0;
    }
    ((pointer_x - waveform_rect.origin.x) / waveform_rect.size.x).clamp(0.0, 1.0)
}
