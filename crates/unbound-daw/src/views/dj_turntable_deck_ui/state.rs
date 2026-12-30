use std::f32::consts::TAU;

use unbound_ui::math::{Rect, Vec2};

use crate::views::dj_turntable_deck_ui::copy::{
    COPY_DEFAULT_HOT_CUE_LABELS, COPY_DEFAULT_TRACK_TITLES, COPY_STATUS_HOT_CUE_JUMPED,
    COPY_STATUS_KEY_LOCK_TOGGLED, COPY_STATUS_MASTER_CHANGED, COPY_STATUS_MODE_FOUR,
    COPY_STATUS_MODE_TWO, COPY_STATUS_PITCH_ADJUSTED, COPY_STATUS_PLAY_TOGGLED,
    COPY_STATUS_QUANTIZE_TOGGLED, COPY_STATUS_READY, COPY_STATUS_SLIP_TOGGLED,
    COPY_STATUS_SYNC_TOGGLED,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const DJ_TURNTABLE_DECK_MAX_PRIMITIVES: usize = 1300;
pub const MAX_DECKS: usize = 4;
pub const HOT_CUE_COUNT: usize = 8;
pub const WAVEFORM_BUCKET_COUNT: usize = 64;
pub const OVERVIEW_BUCKET_COUNT: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckViewMode {
    TwoDeck,
    FourDeck,
}

impl DeckViewMode {
    #[must_use]
    pub const fn visible_deck_count(self) -> usize {
        match self {
            Self::TwoDeck => 2,
            Self::FourDeck => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckId {
    A,
    B,
    C,
    D,
}

impl DeckId {
    pub const ALL: [Self; MAX_DECKS] = [Self::A, Self::B, Self::C, Self::D];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::A => 0,
            Self::B => 1,
            Self::C => 2,
            Self::D => 3,
        }
    }

    #[must_use]
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::A),
            1 => Some(Self::B),
            2 => Some(Self::C),
            3 => Some(Self::D),
            _ => None,
        }
    }

    #[must_use]
    pub const fn letter(self) -> char {
        match self {
            Self::A => 'A',
            Self::B => 'B',
            Self::C => 'C',
            Self::D => 'D',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveformTriBandBucket {
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotCueMarkerState {
    pub index: u8,
    pub label: String,
    pub normalized_window_pos: f32,
    pub normalized_track_pos: f32,
    pub color_index: usize,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatgridLineState {
    pub normalized_window_pos: f32,
    pub is_downbeat: bool,
    pub bar_number: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopRegionState {
    pub enabled: bool,
    pub start_window_pos: f32,
    pub end_window_pos: f32,
    pub start_track_pos: f32,
    pub end_track_pos: f32,
    pub length_beats: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TurntableDeckSnapshot {
    pub id: DeckId,
    pub track_title: String,
    pub camelot_key: String,
    pub bpm_milli: u32,
    pub pitch_percent: f32,
    pub pitch_range_percent: u8,
    pub playing: bool,
    pub is_master: bool,
    pub sync_enabled: bool,
    pub key_lock_enabled: bool,
    pub quantize_enabled: bool,
    pub slip_mode_enabled: bool,
    pub platter_angle_rad: f32,
    pub slip_angle_rad: f32,
    pub phase_error_beats: f32,
    pub playhead_track_ratio: f32,
    pub elapsed_seconds: f32,
    pub remaining_seconds: f32,
    pub loop_region: LoopRegionState,
    pub waveform_buckets: Vec<WaveformTriBandBucket>,
    pub overview_peaks: Vec<f32>,
    pub beatgrid_lines: Vec<BeatgridLineState>,
    pub hot_cues: [HotCueMarkerState; HOT_CUE_COUNT],
    pub active_hot_cue: Option<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DjTurntableDeckState {
    pub theme_id: DawThemeId,
    pub view_mode: DeckViewMode,
    pub master_deck: DeckId,
    pub master_bpm_milli: u32,
    pub decks: [TurntableDeckSnapshot; MAX_DECKS],
    pub status_message: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DjTurntableUiAction {
    SetViewMode(DeckViewMode),
    SetMasterDeck(DeckId),
    TogglePlay(DeckId),
    ToggleSync(DeckId),
    ToggleKeyLock(DeckId),
    ToggleQuantize(DeckId),
    ToggleSlipMode(DeckId),
    TriggerHotCue { deck: DeckId, cue_index: u8 },
    AdjustPitchPercent { deck: DeckId, delta_percent: f32 },
    AdvanceAnimation { dt_sec: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DjTurntableRenderStats {
    pub phase_header_primitives: usize,
    pub waveform_overview_primitives: usize,
    pub platter_transport_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeckCardLayout {
    pub card_rect: Rect,
    pub header_rect: Rect,
    pub master_badge_rect: Rect,
    pub platter_center: Vec2,
    pub platter_radius: f32,
    pub platter_hit_rect: Rect,
    pub waveform_rect: Rect,
    pub overview_rect: Rect,
    pub pitch_bar_rect: Rect,
    pub sync_rect: Rect,
    pub key_lock_rect: Rect,
    pub quantize_rect: Rect,
    pub slip_rect: Rect,
    pub hot_cue_rects: [Rect; HOT_CUE_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DjTurntableDeckLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub phase_meter_rect: Rect,
    pub mode_two_rect: Rect,
    pub mode_four_rect: Rect,
    pub deck_cards: [DeckCardLayout; MAX_DECKS],
    pub footer_rect: Rect,
}

impl DjTurntableDeckLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2, view_mode: DeckViewMode) -> Self {
        let width = viewport_size.x.max(960.0);
        let height = viewport_size.y.max(640.0);
        let pad = 12.0;
        let gap = 8.0;
        let header_h = 84.0;
        let footer_h = 28.0;

        let root_rect = Rect::new(0.0, 0.0, width, height);
        let header_rect = Rect::new(pad, pad, width - pad * 2.0, header_h);

        let left_block_w = (header_rect.size.x * 0.25).clamp(240.0, 310.0);
        let right_block_w = (header_rect.size.x * 0.19).clamp(180.0, 236.0);
        let phase_x = header_rect.origin.x + left_block_w + 10.0;
        let phase_w = (header_rect.size.x - left_block_w - right_block_w - 20.0).max(260.0);
        let phase_meter_rect = Rect::new(
            phase_x,
            header_rect.origin.y + 8.0,
            phase_w,
            header_h - 16.0,
        );

        let right_x = header_rect.origin.x + header_rect.size.x - right_block_w + 6.0;
        let btn_w = ((right_block_w - 18.0) * 0.5).max(76.0);
        let mode_two_rect = Rect::new(right_x, header_rect.origin.y + 12.0, btn_w, 28.0);
        let mode_four_rect = Rect::new(
            right_x + btn_w + 6.0,
            header_rect.origin.y + 12.0,
            btn_w,
            28.0,
        );

        let content_y = header_rect.origin.y + header_h + gap;
        let footer_rect = Rect::new(pad, height - pad - footer_h, width - pad * 2.0, footer_h);
        let content_h = (footer_rect.origin.y - gap - content_y).max(360.0);
        let content_w = width - pad * 2.0;

        let zero_card = DeckCardLayout::empty();
        let mut deck_cards = [zero_card; MAX_DECKS];

        match view_mode {
            DeckViewMode::TwoDeck => {
                let row_h = ((content_h - gap) * 0.5).max(170.0);
                for (idx, card_slot) in deck_cards.iter_mut().enumerate().take(2) {
                    let cy = content_y + idx as f32 * (row_h + gap);
                    let card_rect = Rect::new(pad, cy, content_w, row_h);
                    *card_slot = DeckCardLayout::compute_wide(card_rect);
                }
            }
            DeckViewMode::FourDeck => {
                let col_w = ((content_w - gap) * 0.5).max(420.0);
                let row_h = ((content_h - gap) * 0.5).max(170.0);
                for (idx, card_slot) in deck_cards.iter_mut().enumerate().take(MAX_DECKS) {
                    let col = idx % 2;
                    let row = idx / 2;
                    let cx = pad + col as f32 * (col_w + gap);
                    let cy = content_y + row as f32 * (row_h + gap);
                    let card_rect = Rect::new(cx, cy, col_w, row_h);
                    *card_slot = DeckCardLayout::compute_compact(card_rect);
                }
            }
        }

        Self {
            root_rect,
            header_rect,
            phase_meter_rect,
            mode_two_rect,
            mode_four_rect,
            deck_cards,
            footer_rect,
        }
    }
}

impl DeckCardLayout {
    #[must_use]
    const fn empty() -> Self {
        let z = Rect::new(0.0, 0.0, 0.0, 0.0);
        Self {
            card_rect: z,
            header_rect: z,
            master_badge_rect: z,
            platter_center: Vec2::new(0.0, 0.0),
            platter_radius: 0.0,
            platter_hit_rect: z,
            waveform_rect: z,
            overview_rect: z,
            pitch_bar_rect: z,
            sync_rect: z,
            key_lock_rect: z,
            quantize_rect: z,
            slip_rect: z,
            hot_cue_rects: [z; HOT_CUE_COUNT],
        }
    }

    #[must_use]
    fn compute_wide(card_rect: Rect) -> Self {
        let inner = 10.0;
        let header_h = 30.0;
        let header_rect = Rect::new(
            card_rect.origin.x + inner,
            card_rect.origin.y + 8.0,
            card_rect.size.x - inner * 2.0,
            header_h,
        );
        let master_badge_rect = Rect::new(
            header_rect.origin.x + 70.0,
            header_rect.origin.y + 4.0,
            56.0,
            22.0,
        );

        let body_y = header_rect.origin.y + header_h + 6.0;
        let body_h = (card_rect.origin.y + card_rect.size.y - inner - body_y).max(120.0);

        let left_w = (card_rect.size.x * 0.27).clamp(270.0, 340.0);
        let caps_h = 28.0;
        let platter_area_h = (body_h - caps_h - 8.0).max(96.0);
        let pitch_w = 46.0;
        let platter_box_w = (left_w - pitch_w - 10.0).max(110.0);
        let platter_radius = (platter_area_h.min(platter_box_w) * 0.45).clamp(44.0, 96.0);
        let platter_center = Vec2::new(
            card_rect.origin.x + inner + platter_box_w * 0.5,
            body_y + platter_area_h * 0.5,
        );
        let platter_hit_rect = Rect::new(
            platter_center.x - platter_radius,
            platter_center.y - platter_radius,
            platter_radius * 2.0,
            platter_radius * 2.0,
        );

        let pitch_bar_rect = Rect::new(
            card_rect.origin.x + inner + platter_box_w + 8.0,
            body_y + 10.0,
            pitch_w - 4.0,
            (platter_area_h - 20.0).max(70.0),
        );

        let caps_y = body_y + platter_area_h + 6.0;
        let cap_gap = 6.0;
        let cap_w = ((left_w - cap_gap * 3.0) / 4.0).max(48.0);
        let sync_rect = Rect::new(card_rect.origin.x + inner, caps_y, cap_w, caps_h);
        let key_lock_rect = Rect::new(sync_rect.origin.x + cap_w + cap_gap, caps_y, cap_w, caps_h);
        let quantize_rect = Rect::new(
            key_lock_rect.origin.x + cap_w + cap_gap,
            caps_y,
            cap_w,
            caps_h,
        );
        let slip_rect = Rect::new(
            quantize_rect.origin.x + cap_w + cap_gap,
            caps_y,
            cap_w,
            caps_h,
        );

        let right_x = card_rect.origin.x + inner + left_w + 12.0;
        let right_w = (card_rect.origin.x + card_rect.size.x - inner - right_x).max(260.0);
        let overview_h = 40.0;
        let overview_rect = Rect::new(right_x, body_y, right_w, overview_h);
        let waveform_y = overview_rect.origin.y + overview_h + 8.0;
        let waveform_h = (body_y + body_h - waveform_y).max(96.0);
        let waveform_rect = Rect::new(right_x, waveform_y, right_w, waveform_h);

        let hot_cue_rects = compute_hot_cue_hit_rects(waveform_rect);

        Self {
            card_rect,
            header_rect,
            master_badge_rect,
            platter_center,
            platter_radius,
            platter_hit_rect,
            waveform_rect,
            overview_rect,
            pitch_bar_rect,
            sync_rect,
            key_lock_rect,
            quantize_rect,
            slip_rect,
            hot_cue_rects,
        }
    }

    #[must_use]
    fn compute_compact(card_rect: Rect) -> Self {
        let inner = 8.0;
        let header_h = 26.0;
        let header_rect = Rect::new(
            card_rect.origin.x + inner,
            card_rect.origin.y + 6.0,
            card_rect.size.x - inner * 2.0,
            header_h,
        );
        let master_badge_rect = Rect::new(
            header_rect.origin.x + 62.0,
            header_rect.origin.y + 3.0,
            50.0,
            20.0,
        );

        let body_y = header_rect.origin.y + header_h + 6.0;
        let caps_h = 24.0;
        let body_h =
            (card_rect.origin.y + card_rect.size.y - inner - caps_h - 6.0 - body_y).max(96.0);

        let platter_box_w = (card_rect.size.x * 0.25).clamp(112.0, 152.0);
        let platter_radius = (body_h.min(platter_box_w) * 0.44).clamp(38.0, 68.0);
        let platter_center = Vec2::new(
            card_rect.origin.x + inner + platter_box_w * 0.5,
            body_y + body_h * 0.5,
        );
        let platter_hit_rect = Rect::new(
            platter_center.x - platter_radius,
            platter_center.y - platter_radius,
            platter_radius * 2.0,
            platter_radius * 2.0,
        );

        let right_x = card_rect.origin.x + inner + platter_box_w + 8.0;
        let right_w = (card_rect.origin.x + card_rect.size.x - inner - right_x).max(200.0);
        let overview_h = 32.0;
        let overview_rect = Rect::new(right_x, body_y, right_w, overview_h);
        let waveform_y = overview_rect.origin.y + overview_h + 6.0;
        let waveform_h = (body_y + body_h - waveform_y).max(74.0);
        let waveform_rect = Rect::new(right_x, waveform_y, right_w, waveform_h);

        let caps_y = body_y + body_h + 6.0;
        let pitch_w = (card_rect.size.x * 0.28).clamp(116.0, 176.0);
        let pitch_bar_rect = Rect::new(card_rect.origin.x + inner, caps_y, pitch_w, caps_h);

        let cap_start_x = pitch_bar_rect.origin.x + pitch_w + 8.0;
        let cap_avail_w = (card_rect.origin.x + card_rect.size.x - inner - cap_start_x).max(160.0);
        let cap_gap = 6.0;
        let cap_w = ((cap_avail_w - cap_gap * 3.0) / 4.0).max(36.0);
        let sync_rect = Rect::new(cap_start_x, caps_y, cap_w, caps_h);
        let key_lock_rect = Rect::new(sync_rect.origin.x + cap_w + cap_gap, caps_y, cap_w, caps_h);
        let quantize_rect = Rect::new(
            key_lock_rect.origin.x + cap_w + cap_gap,
            caps_y,
            cap_w,
            caps_h,
        );
        let slip_rect = Rect::new(
            quantize_rect.origin.x + cap_w + cap_gap,
            caps_y,
            cap_w,
            caps_h,
        );

        let hot_cue_rects = compute_hot_cue_hit_rects(waveform_rect);

        Self {
            card_rect,
            header_rect,
            master_badge_rect,
            platter_center,
            platter_radius,
            platter_hit_rect,
            waveform_rect,
            overview_rect,
            pitch_bar_rect,
            sync_rect,
            key_lock_rect,
            quantize_rect,
            slip_rect,
            hot_cue_rects,
        }
    }
}

#[must_use]
fn compute_hot_cue_hit_rects(waveform_rect: Rect) -> [Rect; HOT_CUE_COUNT] {
    let mut rects = [Rect::new(0.0, 0.0, 0.0, 0.0); HOT_CUE_COUNT];
    let step = waveform_rect.size.x / (HOT_CUE_COUNT as f32 + 1.0);
    for (i, slot) in rects.iter_mut().enumerate() {
        let cx = waveform_rect.origin.x + step * (i as f32 + 1.0);
        *slot = Rect::new(cx - 10.0, waveform_rect.origin.y + 2.0, 20.0, 20.0);
    }
    rects
}

impl DjTurntableDeckState {
    #[must_use]
    pub fn performance_showcase(theme_id: DawThemeId, view_mode: DeckViewMode) -> Self {
        let decks = [
            build_demo_deck(
                DeckId::A,
                COPY_DEFAULT_TRACK_TITLES[0],
                "8A",
                128_000,
                0.0,
                true,
                true,
                true,
                true,
                true,
                false,
                0.85,
                0.85,
                0.0,
                0.34,
                105.4,
                194.6,
                true,
                4.0,
                0.0,
            ),
            build_demo_deck(
                DeckId::B,
                COPY_DEFAULT_TRACK_TITLES[1],
                "9A",
                128_000,
                1.60,
                true,
                false,
                true,
                true,
                true,
                true,
                2.40,
                3.18,
                0.03,
                0.52,
                148.2,
                136.8,
                true,
                8.0,
                1.3,
            ),
            build_demo_deck(
                DeckId::C,
                COPY_DEFAULT_TRACK_TITLES[2],
                "8B",
                127_950,
                -0.80,
                true,
                false,
                true,
                true,
                false,
                true,
                4.15,
                4.72,
                -0.11,
                0.22,
                62.0,
                218.0,
                false,
                4.0,
                2.7,
            ),
            build_demo_deck(
                DeckId::D,
                COPY_DEFAULT_TRACK_TITLES[3],
                "7A",
                128_240,
                2.40,
                false,
                false,
                false,
                true,
                true,
                false,
                5.30,
                5.30,
                0.24,
                0.68,
                184.5,
                85.5,
                true,
                2.0,
                4.1,
            ),
        ];

        Self {
            theme_id,
            view_mode,
            master_deck: DeckId::A,
            master_bpm_milli: 128_000,
            decks,
            status_message: COPY_STATUS_READY.to_string(),
        }
    }

    #[must_use]
    pub fn full_load_stress_showcase(theme_id: DawThemeId, view_mode: DeckViewMode) -> Self {
        let mut state = Self::performance_showcase(theme_id, view_mode);
        for deck in &mut state.decks {
            deck.playing = true;
            deck.slip_mode_enabled = true;
            deck.sync_enabled = true;
            deck.key_lock_enabled = true;
            deck.quantize_enabled = true;
            deck.loop_region.enabled = true;
        }
        state
    }
}

#[allow(clippy::too_many_arguments)]
#[must_use]
fn build_demo_deck(
    id: DeckId,
    title: &str,
    camelot_key: &str,
    bpm_milli: u32,
    pitch_percent: f32,
    playing: bool,
    is_master: bool,
    sync_enabled: bool,
    key_lock_enabled: bool,
    quantize_enabled: bool,
    slip_mode_enabled: bool,
    platter_angle_rad: f32,
    slip_angle_rad: f32,
    phase_error_beats: f32,
    playhead_track_ratio: f32,
    elapsed_seconds: f32,
    remaining_seconds: f32,
    loop_enabled: bool,
    loop_beats: f32,
    wave_seed: f32,
) -> TurntableDeckSnapshot {
    let mut waveform_buckets = Vec::with_capacity(WAVEFORM_BUCKET_COUNT);
    for i in 0..WAVEFORM_BUCKET_COUNT {
        let t = i as f32 / WAVEFORM_BUCKET_COUNT as f32;
        let beat_pulse = ((t * 8.0 + wave_seed).sin().abs()).powf(1.4);
        let low = (0.34 + 0.56 * beat_pulse * (0.7 + 0.3 * (t * 6.0 + wave_seed).cos().abs()))
            .clamp(0.14, 0.96);
        let mid = (0.24 + 0.46 * ((t * 15.0 + wave_seed * 1.7).sin().abs())).clamp(0.10, 0.86);
        let high = (0.14 + 0.38 * ((t * 29.0 + wave_seed * 2.3).cos().abs())).clamp(0.06, 0.72);
        waveform_buckets.push(WaveformTriBandBucket { low, mid, high });
    }

    let mut overview_peaks = Vec::with_capacity(OVERVIEW_BUCKET_COUNT);
    for i in 0..OVERVIEW_BUCKET_COUNT {
        let t = i as f32 / OVERVIEW_BUCKET_COUNT as f32;
        let env = (0.22
            + 0.68
                * (t * std::f32::consts::PI).sin().abs()
                * (0.55 + 0.45 * (t * 14.0 + wave_seed).cos().abs()))
        .clamp(0.12, 0.95);
        overview_peaks.push(env);
    }

    let mut beatgrid_lines = Vec::with_capacity(16);
    for i in 0..16u32 {
        let pos = (i as f32 + 0.35) / 16.0;
        beatgrid_lines.push(BeatgridLineState {
            normalized_window_pos: pos,
            is_downbeat: i % 4 == 0,
            bar_number: 17 + (i / 4) + id.index() as u32 * 4,
        });
    }

    let hot_cues = std::array::from_fn(|idx| {
        let norm_win = (idx as f32 + 1.0) / (HOT_CUE_COUNT as f32 + 1.0);
        let norm_trk = (0.08 + idx as f32 * 0.11).clamp(0.05, 0.92);
        HotCueMarkerState {
            index: idx as u8,
            label: COPY_DEFAULT_HOT_CUE_LABELS[idx].to_string(),
            normalized_window_pos: norm_win,
            normalized_track_pos: norm_trk,
            color_index: idx,
            active: idx == 0,
        }
    });

    TurntableDeckSnapshot {
        id,
        track_title: title.to_string(),
        camelot_key: camelot_key.to_string(),
        bpm_milli,
        pitch_percent,
        pitch_range_percent: 8,
        playing,
        is_master,
        sync_enabled,
        key_lock_enabled,
        quantize_enabled,
        slip_mode_enabled,
        platter_angle_rad,
        slip_angle_rad,
        phase_error_beats,
        playhead_track_ratio,
        elapsed_seconds,
        remaining_seconds,
        loop_region: LoopRegionState {
            enabled: loop_enabled,
            start_window_pos: 0.36,
            end_window_pos: 0.64,
            start_track_pos: (playhead_track_ratio - 0.04).clamp(0.02, 0.84),
            end_track_pos: (playhead_track_ratio + 0.10).clamp(0.12, 0.96),
            length_beats: loop_beats,
        },
        waveform_buckets,
        overview_peaks,
        beatgrid_lines,
        hot_cues,
        active_hot_cue: Some(0),
    }
}

pub fn apply_turntable_action(state: &mut DjTurntableDeckState, action: &DjTurntableUiAction) {
    match *action {
        DjTurntableUiAction::SetViewMode(mode) => {
            state.view_mode = mode;
            state.status_message = match mode {
                DeckViewMode::TwoDeck => COPY_STATUS_MODE_TWO.to_string(),
                DeckViewMode::FourDeck => COPY_STATUS_MODE_FOUR.to_string(),
            };
        }
        DjTurntableUiAction::SetMasterDeck(target) => {
            state.master_deck = target;
            for deck in &mut state.decks {
                deck.is_master = deck.id == target;
                if deck.is_master {
                    deck.phase_error_beats = 0.0;
                    state.master_bpm_milli = deck.bpm_milli;
                }
            }
            state.status_message = COPY_STATUS_MASTER_CHANGED.to_string();
        }
        DjTurntableUiAction::TogglePlay(target) => {
            let deck = &mut state.decks[target.index()];
            deck.playing = !deck.playing;
            state.status_message = COPY_STATUS_PLAY_TOGGLED.to_string();
        }
        DjTurntableUiAction::ToggleSync(target) => {
            let master_bpm = state.master_bpm_milli;
            let deck = &mut state.decks[target.index()];
            deck.sync_enabled = !deck.sync_enabled;
            if deck.sync_enabled {
                deck.bpm_milli = master_bpm;
                deck.phase_error_beats *= 0.25;
            }
            state.status_message = COPY_STATUS_SYNC_TOGGLED.to_string();
        }
        DjTurntableUiAction::ToggleKeyLock(target) => {
            let deck = &mut state.decks[target.index()];
            deck.key_lock_enabled = !deck.key_lock_enabled;
            state.status_message = COPY_STATUS_KEY_LOCK_TOGGLED.to_string();
        }
        DjTurntableUiAction::ToggleQuantize(target) => {
            let deck = &mut state.decks[target.index()];
            deck.quantize_enabled = !deck.quantize_enabled;
            state.status_message = COPY_STATUS_QUANTIZE_TOGGLED.to_string();
        }
        DjTurntableUiAction::ToggleSlipMode(target) => {
            let deck = &mut state.decks[target.index()];
            deck.slip_mode_enabled = !deck.slip_mode_enabled;
            if deck.slip_mode_enabled {
                deck.slip_angle_rad = (deck.platter_angle_rad + 0.72).rem_euclid(TAU);
            } else {
                deck.slip_angle_rad = deck.platter_angle_rad;
            }
            state.status_message = COPY_STATUS_SLIP_TOGGLED.to_string();
        }
        DjTurntableUiAction::TriggerHotCue { deck, cue_index } => {
            let idx = (cue_index as usize).min(HOT_CUE_COUNT - 1);
            let target = &mut state.decks[deck.index()];
            for (i, cue) in target.hot_cues.iter_mut().enumerate() {
                cue.active = i == idx;
            }
            target.active_hot_cue = Some(idx as u8);
            target.playhead_track_ratio = target.hot_cues[idx].normalized_track_pos;
            target.platter_angle_rad = (target.platter_angle_rad + 0.95).rem_euclid(TAU);
            state.status_message = COPY_STATUS_HOT_CUE_JUMPED.to_string();
        }
        DjTurntableUiAction::AdjustPitchPercent {
            deck,
            delta_percent,
        } => {
            let target = &mut state.decks[deck.index()];
            let limit = f32::from(target.pitch_range_percent).max(8.0);
            target.pitch_percent = (target.pitch_percent + delta_percent).clamp(-limit, limit);
            let base = 128_000.0_f32;
            let scaled = (base * (1.0 + target.pitch_percent * 0.01)).round();
            target.bpm_milli = scaled.clamp(20_000.0, 300_000.0) as u32;
            state.status_message = COPY_STATUS_PITCH_ADJUSTED.to_string();
        }
        DjTurntableUiAction::AdvanceAnimation { dt_sec } => {
            if !dt_sec.is_finite() || dt_sec <= 0.0 {
                return;
            }
            let omega = 3.49_f32;
            for deck in &mut state.decks {
                if deck.playing {
                    let rate = 1.0 + deck.pitch_percent * 0.01;
                    deck.platter_angle_rad =
                        (deck.platter_angle_rad + omega * rate * dt_sec).rem_euclid(TAU);
                    if deck.slip_mode_enabled {
                        deck.slip_angle_rad =
                            (deck.slip_angle_rad + omega * dt_sec).rem_euclid(TAU);
                    } else {
                        deck.slip_angle_rad = deck.platter_angle_rad;
                    }
                    deck.elapsed_seconds += dt_sec * rate;
                    deck.remaining_seconds = (deck.remaining_seconds - dt_sec * rate).max(0.0);
                }
            }
        }
    }
}
