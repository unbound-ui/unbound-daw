use unbound_ui::math::Rect;

use crate::views::reverb_decay_console_ui::copy::{
    COPY_PRESET_CANYON_ECHO, COPY_PRESET_CHAMBER_WOOD, COPY_PRESET_DRY_VOCAL_BOOTH,
    COPY_PRESET_FOREST_STAGE, COPY_PRESET_JAZZ_CLUB, COPY_PRESET_NATURAL_PLATE,
    COPY_PRESET_OPERA_HOUSE, COPY_PRESET_POP_STUDIO, COPY_PRESET_STONE_CATHEDRAL,
    COPY_PRESET_VIENNA_HALL, COPY_PRESET_VINTAGE_SPRING, COPY_PRESET_WAREHOUSE,
    COPY_STATUS_BINAURAL_OFF, COPY_STATUS_BINAURAL_ON, COPY_STATUS_FADER_RESET,
    COPY_STATUS_FADER_UPDATED, COPY_STATUS_LOCK_OFF, COPY_STATUS_LOCK_ON, COPY_STATUS_PRESET_RESET,
    COPY_STATUS_PRESET_SWITCHED, COPY_STATUS_PRESET_SWITCHED_LOCKED, COPY_STATUS_READY,
    COPY_STATUS_RT60_UPDATED, COPY_STATUS_SLOT_A, COPY_STATUS_SLOT_B, COPY_STATUS_SLOT_COPIED,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const MAX_REVERB_DECAY_CONSOLE_PRIMITIVES: usize = 1050;
pub const PRESET_BAR_MAX_PRIMITIVES: usize = 160;
pub const RT60_CURVE_MAX_PRIMITIVES: usize = 360;
pub const FADER_CONSOLE_MAX_PRIMITIVES: usize = 440;
pub const FOOTER_BAR_MAX_PRIMITIVES: usize = 50;
pub const FLOORPLAN_BUDGET_PRIMITIVES: usize = 1300;
pub const SPATIALREV_COMBINED_MAX_PRIMITIVES: usize = 2400;

pub const FADER_COUNT: usize = 8;
pub const BUILTIN_PRESET_COUNT: usize = 12;

pub const RT60_MIN_HZ: f32 = 63.0;
pub const RT60_MAX_HZ: f32 = 16_000.0;
pub const RT60_MIN_S: f32 = 0.15;
pub const RT60_MAX_S: f32 = 12.0;
pub const LOW_XOVER_MIN_HZ: f32 = 90.0;
pub const LOW_XOVER_MAX_HZ: f32 = 2_400.0;
pub const HIGH_XOVER_MIN_HZ: f32 = 1_200.0;
pub const HIGH_XOVER_MAX_HZ: f32 = 12_000.0;
pub const CROSSOVER_MIN_GAP_HZ: f32 = 120.0;
pub const SHIFT_FINE_SCALE: f32 = 0.1;

#[must_use]
pub const fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut idx = 0usize;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3u64);
        idx += 1;
    }
    hash
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareSlot {
    SlotA,
    SlotB,
}

impl CompareSlot {
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rt60DragHandle {
    LowNode,
    MidNode,
    HighNode,
    LowCrossover,
    HighCrossover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleFaderId {
    PreDelay,
    EarlyLateBalance,
    Diffusion,
    ModRate,
    ModDepth,
    HighDamping,
    StereoWidth,
    DryWet,
}

impl ConsoleFaderId {
    pub const ALL: [Self; FADER_COUNT] = [
        Self::PreDelay,
        Self::EarlyLateBalance,
        Self::Diffusion,
        Self::ModRate,
        Self::ModDepth,
        Self::HighDamping,
        Self::StereoWidth,
        Self::DryWet,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::PreDelay => 0,
            Self::EarlyLateBalance => 1,
            Self::Diffusion => 2,
            Self::ModRate => 3,
            Self::ModDepth => 4,
            Self::HighDamping => 5,
            Self::StereoWidth => 6,
            Self::DryWet => 7,
        }
    }

    #[must_use]
    pub const fn range(self) -> (f32, f32) {
        match self {
            Self::PreDelay => (0.0, 250.0),
            Self::EarlyLateBalance => (-12.0, 12.0),
            Self::Diffusion => (0.0, 100.0),
            Self::ModRate => (0.05, 5.0),
            Self::ModDepth => (0.0, 50.0),
            Self::HighDamping => (0.0, 100.0),
            Self::StereoWidth => (0.0, 200.0),
            Self::DryWet => (0.0, 100.0),
        }
    }

    #[must_use]
    pub fn value_to_norm(self, value: f32) -> f32 {
        let (min_v, max_v) = self.range();
        let safe = if value.is_finite() { value } else { min_v };
        ((safe.clamp(min_v, max_v) - min_v) / (max_v - min_v)).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn norm_to_value(self, norm: f32) -> f32 {
        let (min_v, max_v) = self.range();
        let safe = if norm.is_finite() {
            norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        min_v + safe * (max_v - min_v)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverbDecayParams {
    pub rt60_low_s: f32,
    pub rt60_mid_s: f32,
    pub rt60_high_s: f32,
    pub low_crossover_hz: f32,
    pub high_crossover_hz: f32,
    pub fader_values: [f32; FADER_COUNT],
}

impl ReverbDecayParams {
    pub fn validate_and_clamp(&mut self) {
        self.rt60_low_s = sanitize_clamp(self.rt60_low_s, RT60_MIN_S, RT60_MAX_S, 2.4);
        self.rt60_mid_s = sanitize_clamp(self.rt60_mid_s, RT60_MIN_S, RT60_MAX_S, 1.9);
        self.rt60_high_s = sanitize_clamp(self.rt60_high_s, RT60_MIN_S, RT60_MAX_S, 1.1);
        self.low_crossover_hz = sanitize_clamp(
            self.low_crossover_hz,
            LOW_XOVER_MIN_HZ,
            LOW_XOVER_MAX_HZ,
            260.0,
        );
        self.high_crossover_hz = sanitize_clamp(
            self.high_crossover_hz,
            HIGH_XOVER_MIN_HZ,
            HIGH_XOVER_MAX_HZ,
            4_200.0,
        );
        if self.low_crossover_hz + CROSSOVER_MIN_GAP_HZ > self.high_crossover_hz {
            self.high_crossover_hz =
                (self.low_crossover_hz + CROSSOVER_MIN_GAP_HZ).min(HIGH_XOVER_MAX_HZ);
            if self.low_crossover_hz + CROSSOVER_MIN_GAP_HZ > self.high_crossover_hz {
                self.low_crossover_hz =
                    (self.high_crossover_hz - CROSSOVER_MIN_GAP_HZ).max(LOW_XOVER_MIN_HZ);
            }
        }
        for fader in ConsoleFaderId::ALL {
            let idx = fader.index();
            let (min_v, max_v) = fader.range();
            let fallback = (min_v + max_v) * 0.5;
            self.fader_values[idx] = sanitize_clamp(self.fader_values[idx], min_v, max_v, fallback);
        }
    }

    #[must_use]
    pub fn fader_value(&self, fader: ConsoleFaderId) -> f32 {
        self.fader_values[fader.index()]
    }

    #[must_use]
    pub fn fader_norm(&self, fader: ConsoleFaderId) -> f32 {
        fader.value_to_norm(self.fader_value(fader))
    }

    pub fn set_fader_value(&mut self, fader: ConsoleFaderId, value: f32) {
        let (min_v, max_v) = fader.range();
        let fallback = self.fader_values[fader.index()];
        self.fader_values[fader.index()] = sanitize_clamp(value, min_v, max_v, fallback);
    }

    pub fn set_fader_norm(&mut self, fader: ConsoleFaderId, norm: f32) {
        let value = fader.norm_to_value(norm);
        self.set_fader_value(fader, value);
    }

    #[must_use]
    pub fn dry_wet_pct(&self) -> f32 {
        self.fader_value(ConsoleFaderId::DryWet)
    }

    #[must_use]
    pub fn pre_delay_ms(&self) -> f32 {
        self.fader_value(ConsoleFaderId::PreDelay)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticIrPreset {
    pub id: &'static str,
    pub display_name: &'static str,
    pub defaults: ReverbDecayParams,
}

const BUILTIN_PRESETS: [AcousticIrPreset; BUILTIN_PRESET_COUNT] = [
    AcousticIrPreset {
        id: "vienna_symphony_hall",
        display_name: COPY_PRESET_VIENNA_HALL,
        defaults: ReverbDecayParams {
            rt60_low_s: 2.85,
            rt60_mid_s: 2.35,
            rt60_high_s: 1.45,
            low_crossover_hz: 260.0,
            high_crossover_hz: 4_200.0,
            fader_values: [28.0, 1.5, 84.0, 0.55, 11.0, 58.0, 125.0, 36.0],
        },
    },
    AcousticIrPreset {
        id: "wood_chamber_hall",
        display_name: COPY_PRESET_CHAMBER_WOOD,
        defaults: ReverbDecayParams {
            rt60_low_s: 1.65,
            rt60_mid_s: 1.42,
            rt60_high_s: 0.96,
            low_crossover_hz: 240.0,
            high_crossover_hz: 3_800.0,
            fader_values: [16.0, 2.5, 76.0, 0.45, 8.5, 48.0, 110.0, 30.0],
        },
    },
    AcousticIrPreset {
        id: "stone_cathedral",
        display_name: COPY_PRESET_STONE_CATHEDRAL,
        defaults: ReverbDecayParams {
            rt60_low_s: 6.40,
            rt60_mid_s: 5.20,
            rt60_high_s: 2.65,
            low_crossover_hz: 310.0,
            high_crossover_hz: 3_400.0,
            fader_values: [54.0, -2.5, 92.0, 0.35, 14.0, 72.0, 148.0, 48.0],
        },
    },
    AcousticIrPreset {
        id: "dry_vocal_booth",
        display_name: COPY_PRESET_DRY_VOCAL_BOOTH,
        defaults: ReverbDecayParams {
            rt60_low_s: 0.52,
            rt60_mid_s: 0.44,
            rt60_high_s: 0.32,
            low_crossover_hz: 200.0,
            high_crossover_hz: 5_000.0,
            fader_values: [8.0, 4.5, 56.0, 0.25, 4.0, 36.0, 88.0, 18.0],
        },
    },
    AcousticIrPreset {
        id: "natural_plate",
        display_name: COPY_PRESET_NATURAL_PLATE,
        defaults: ReverbDecayParams {
            rt60_low_s: 1.95,
            rt60_mid_s: 2.15,
            rt60_high_s: 1.72,
            low_crossover_hz: 300.0,
            high_crossover_hz: 5_600.0,
            fader_values: [14.0, -1.0, 88.0, 0.85, 16.0, 34.0, 132.0, 34.0],
        },
    },
    AcousticIrPreset {
        id: "jazz_club",
        display_name: COPY_PRESET_JAZZ_CLUB,
        defaults: ReverbDecayParams {
            rt60_low_s: 1.18,
            rt60_mid_s: 0.94,
            rt60_high_s: 0.62,
            low_crossover_hz: 220.0,
            high_crossover_hz: 3_500.0,
            fader_values: [12.0, 3.0, 70.0, 0.60, 7.5, 56.0, 102.0, 26.0],
        },
    },
    AcousticIrPreset {
        id: "vintage_spring",
        display_name: COPY_PRESET_VINTAGE_SPRING,
        defaults: ReverbDecayParams {
            rt60_low_s: 1.40,
            rt60_mid_s: 1.85,
            rt60_high_s: 1.12,
            low_crossover_hz: 340.0,
            high_crossover_hz: 4_600.0,
            fader_values: [22.0, -1.5, 62.0, 1.45, 22.0, 44.0, 96.0, 32.0],
        },
    },
    AcousticIrPreset {
        id: "pop_studio",
        display_name: COPY_PRESET_POP_STUDIO,
        defaults: ReverbDecayParams {
            rt60_low_s: 1.32,
            rt60_mid_s: 1.24,
            rt60_high_s: 0.88,
            low_crossover_hz: 250.0,
            high_crossover_hz: 4_800.0,
            fader_values: [20.0, 1.0, 79.0, 0.72, 10.0, 45.0, 118.0, 28.0],
        },
    },
    AcousticIrPreset {
        id: "industrial_warehouse",
        display_name: COPY_PRESET_WAREHOUSE,
        defaults: ReverbDecayParams {
            rt60_low_s: 4.50,
            rt60_mid_s: 3.45,
            rt60_high_s: 1.90,
            low_crossover_hz: 280.0,
            high_crossover_hz: 3_600.0,
            fader_values: [42.0, -3.0, 86.0, 0.42, 13.5, 64.0, 155.0, 42.0],
        },
    },
    AcousticIrPreset {
        id: "forest_amphitheater",
        display_name: COPY_PRESET_FOREST_STAGE,
        defaults: ReverbDecayParams {
            rt60_low_s: 1.05,
            rt60_mid_s: 0.86,
            rt60_high_s: 0.48,
            low_crossover_hz: 230.0,
            high_crossover_hz: 3_200.0,
            fader_values: [32.0, 2.0, 68.0, 0.90, 9.0, 68.0, 140.0, 24.0],
        },
    },
    AcousticIrPreset {
        id: "opera_house",
        display_name: COPY_PRESET_OPERA_HOUSE,
        defaults: ReverbDecayParams {
            rt60_low_s: 2.35,
            rt60_mid_s: 1.95,
            rt60_high_s: 1.28,
            low_crossover_hz: 270.0,
            high_crossover_hz: 4_100.0,
            fader_values: [24.0, 1.8, 82.0, 0.50, 9.5, 52.0, 122.0, 34.0],
        },
    },
    AcousticIrPreset {
        id: "canyon_echo",
        display_name: COPY_PRESET_CANYON_ECHO,
        defaults: ReverbDecayParams {
            rt60_low_s: 8.60,
            rt60_mid_s: 6.90,
            rt60_high_s: 3.10,
            low_crossover_hz: 320.0,
            high_crossover_hz: 2_900.0,
            fader_values: [95.0, -4.0, 74.0, 0.30, 18.0, 76.0, 168.0, 44.0],
        },
    },
];

#[must_use]
pub const fn builtin_presets() -> &'static [AcousticIrPreset; BUILTIN_PRESET_COUNT] {
    &BUILTIN_PRESETS
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverbDecaySlotSnapshot {
    pub preset_index: usize,
    pub params: ReverbDecayParams,
}

impl ReverbDecaySlotSnapshot {
    #[must_use]
    pub fn from_preset(preset_index: usize) -> Self {
        let idx = preset_index % BUILTIN_PRESET_COUNT;
        let mut params = BUILTIN_PRESETS[idx].defaults;
        params.validate_and_clamp();
        Self {
            preset_index: idx,
            params,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReverbDecayConsoleState {
    pub theme_id: DawThemeId,
    pub active_slot: CompareSlot,
    pub slot_a: ReverbDecaySlotSnapshot,
    pub slot_b: ReverbDecaySlotSnapshot,
    pub lock_dry_wet: bool,
    pub binaural_monitor: bool,
    pub selected_fader: Option<ConsoleFaderId>,
    pub active_rt60_handle: Option<Rt60DragHandle>,
    pub status_message: String,
}

impl ReverbDecayConsoleState {
    #[must_use]
    pub fn demo_full_load(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            active_slot: CompareSlot::SlotA,
            slot_a: ReverbDecaySlotSnapshot::from_preset(0),
            slot_b: ReverbDecaySlotSnapshot::from_preset(2),
            lock_dry_wet: true,
            binaural_monitor: false,
            selected_fader: Some(ConsoleFaderId::Diffusion),
            active_rt60_handle: Some(Rt60DragHandle::MidNode),
            status_message: COPY_STATUS_READY.to_string(),
        }
    }

    #[must_use]
    pub const fn active_snapshot(&self) -> &ReverbDecaySlotSnapshot {
        match self.active_slot {
            CompareSlot::SlotA => &self.slot_a,
            CompareSlot::SlotB => &self.slot_b,
        }
    }

    pub fn active_snapshot_mut(&mut self) -> &mut ReverbDecaySlotSnapshot {
        match self.active_slot {
            CompareSlot::SlotA => &mut self.slot_a,
            CompareSlot::SlotB => &mut self.slot_b,
        }
    }

    #[must_use]
    pub const fn active_preset(&self) -> &'static AcousticIrPreset {
        let idx = self.active_snapshot().preset_index % BUILTIN_PRESET_COUNT;
        &BUILTIN_PRESETS[idx]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReverbDecayConsoleAction {
    SelectPreset(usize),
    PrevPreset,
    NextPreset,
    SelectCompareSlot(CompareSlot),
    CopyActiveToOtherSlot,
    ToggleLockDryWet,
    ToggleBinauralMonitor,
    SetRt60Band {
        handle: Rt60DragHandle,
        rt60_s: f32,
    },
    DragRt60Node {
        handle: Rt60DragHandle,
        delta_s: f32,
        fine: bool,
    },
    SetCrossoverHz {
        is_high: bool,
        freq_hz: f32,
    },
    DragCrossover {
        is_high: bool,
        delta_log: f32,
        fine: bool,
    },
    SelectFader(ConsoleFaderId),
    SetFaderNorm {
        fader: ConsoleFaderId,
        norm: f32,
    },
    DragFaderDelta {
        fader: ConsoleFaderId,
        delta_norm: f32,
        fine: bool,
    },
    ResetFaderDefault(ConsoleFaderId),
    ResetActivePresetDefaults,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderStripRects {
    pub card_rect: Rect,
    pub track_rect: Rect,
    pub readout_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverbDecayConsoleLayoutMetrics {
    pub bounds: Rect,
    pub preset_bar_rect: Rect,
    pub prev_preset_rect: Rect,
    pub preset_pill_rect: Rect,
    pub next_preset_rect: Rect,
    pub slot_a_rect: Rect,
    pub slot_b_rect: Rect,
    pub copy_slot_rect: Rect,
    pub lock_dry_wet_rect: Rect,
    pub binaural_rect: Rect,
    pub reset_preset_rect: Rect,
    pub rt60_panel_rect: Rect,
    pub rt60_plot_rect: Rect,
    pub fader_panel_rect: Rect,
    pub fader_strips: [FaderStripRects; FADER_COUNT],
    pub footer_rect: Rect,
}

impl ReverbDecayConsoleLayoutMetrics {
    #[must_use]
    pub fn compute(bounds: Rect) -> Self {
        let pad = 12.0f32;
        let gap = 10.0f32;
        let inner_x = bounds.origin.x + pad;
        let inner_w = (bounds.size.x - pad * 2.0).max(600.0);

        let preset_h = 56.0f32;
        let footer_h = 38.0f32;
        let avail_h = (bounds.size.y - pad * 2.0 - preset_h - footer_h - gap * 3.0).max(360.0);
        let rt60_h = (avail_h * 0.45).round().clamp(210.0, 320.0);
        let fader_h = (avail_h - rt60_h).max(190.0);

        let preset_bar_rect = Rect::new(inner_x, bounds.origin.y + pad, inner_w, preset_h);
        let rt60_panel_rect = Rect::new(
            inner_x,
            preset_bar_rect.origin.y + preset_bar_rect.size.y + gap,
            inner_w,
            rt60_h,
        );
        let fader_panel_rect = Rect::new(
            inner_x,
            rt60_panel_rect.origin.y + rt60_panel_rect.size.y + gap,
            inner_w,
            fader_h,
        );
        let footer_rect = Rect::new(
            inner_x,
            fader_panel_rect.origin.y + fader_panel_rect.size.y + gap,
            inner_w,
            footer_h,
        );

        let btn_h = 30.0f32;
        let btn_y = preset_bar_rect.origin.y + (preset_bar_rect.size.y - btn_h) * 0.5;
        let right_edge = preset_bar_rect.origin.x + preset_bar_rect.size.x - 10.0;

        let reset_w = 78.0f32;
        let binaural_w = 104.0f32;
        let lock_w = 114.0f32;
        let copy_w = 74.0f32;
        let slot_w = 64.0f32;
        let btn_gap = 6.0f32;

        let reset_preset_rect = Rect::new(right_edge - reset_w, btn_y, reset_w, btn_h);
        let binaural_rect = Rect::new(
            reset_preset_rect.origin.x - btn_gap - binaural_w,
            btn_y,
            binaural_w,
            btn_h,
        );
        let lock_dry_wet_rect = Rect::new(
            binaural_rect.origin.x - btn_gap - lock_w,
            btn_y,
            lock_w,
            btn_h,
        );
        let copy_slot_rect = Rect::new(
            lock_dry_wet_rect.origin.x - btn_gap - copy_w,
            btn_y,
            copy_w,
            btn_h,
        );
        let slot_b_rect = Rect::new(
            copy_slot_rect.origin.x - btn_gap - slot_w,
            btn_y,
            slot_w,
            btn_h,
        );
        let slot_a_rect = Rect::new(
            slot_b_rect.origin.x - btn_gap - slot_w,
            btn_y,
            slot_w,
            btn_h,
        );

        let title_reserved = if inner_w >= 1120.0 { 196.0 } else { 164.0 };
        let nav_w = 42.0f32;
        let preset_area_x = preset_bar_rect.origin.x + title_reserved;
        let preset_area_max_x = slot_a_rect.origin.x - 10.0;
        let preset_pill_w =
            (preset_area_max_x - preset_area_x - nav_w * 2.0 - btn_gap * 2.0).clamp(120.0, 260.0);

        let prev_preset_rect = Rect::new(preset_area_x, btn_y, nav_w, btn_h);
        let preset_pill_rect = Rect::new(
            prev_preset_rect.origin.x + nav_w + btn_gap,
            btn_y,
            preset_pill_w,
            btn_h,
        );
        let next_preset_rect = Rect::new(
            preset_pill_rect.origin.x + preset_pill_w + btn_gap,
            btn_y,
            nav_w,
            btn_h,
        );

        let rt60_plot_rect = Rect::new(
            rt60_panel_rect.origin.x + 56.0,
            rt60_panel_rect.origin.y + 40.0,
            (rt60_panel_rect.size.x - 76.0).max(320.0),
            (rt60_panel_rect.size.y - 68.0).max(120.0),
        );

        let strip_pad_x = 12.0f32;
        let strip_top = fader_panel_rect.origin.y + 38.0;
        let strip_h = (fader_panel_rect.size.y - 50.0).max(130.0);
        let strip_gap = 8.0f32;
        let strip_w = ((fader_panel_rect.size.x
            - strip_pad_x * 2.0
            - strip_gap * (FADER_COUNT as f32 - 1.0))
            / (FADER_COUNT as f32))
            .max(60.0);

        let mut fader_strips = [FaderStripRects {
            card_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            track_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            readout_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        }; FADER_COUNT];

        for (idx, slot) in fader_strips.iter_mut().enumerate() {
            let x = fader_panel_rect.origin.x + strip_pad_x + (idx as f32) * (strip_w + strip_gap);
            let card_rect = Rect::new(x, strip_top, strip_w, strip_h);
            let readout_h = 26.0f32;
            let readout_rect = Rect::new(
                card_rect.origin.x + 6.0,
                card_rect.origin.y + card_rect.size.y - readout_h - 8.0,
                (card_rect.size.x - 12.0).max(44.0),
                readout_h,
            );
            let track_top = card_rect.origin.y + 34.0;
            let track_bottom = readout_rect.origin.y - 10.0;
            let track_w = 10.0f32;
            let track_rect = Rect::new(
                card_rect.origin.x + (card_rect.size.x - track_w) * 0.5,
                track_top,
                track_w,
                (track_bottom - track_top).max(48.0),
            );
            *slot = FaderStripRects {
                card_rect,
                track_rect,
                readout_rect,
            };
        }

        Self {
            bounds,
            preset_bar_rect,
            prev_preset_rect,
            preset_pill_rect,
            next_preset_rect,
            slot_a_rect,
            slot_b_rect,
            copy_slot_rect,
            lock_dry_wet_rect,
            binaural_rect,
            reset_preset_rect,
            rt60_panel_rect,
            rt60_plot_rect,
            fader_panel_rect,
            fader_strips,
            footer_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReverbDecayConsoleRenderStats {
    pub preset_bar_primitives: usize,
    pub rt60_curve_primitives: usize,
    pub fader_console_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

fn sanitize_clamp(value: f32, min_v: f32, max_v: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_v, max_v)
    } else {
        fallback.clamp(min_v, max_v)
    }
}

pub fn apply_reverb_decay_console_action(
    state: &mut ReverbDecayConsoleState,
    action: &ReverbDecayConsoleAction,
) {
    match *action {
        ReverbDecayConsoleAction::SelectPreset(preset_index) => {
            let locked_dw = if state.lock_dry_wet {
                Some(state.active_snapshot().params.dry_wet_pct())
            } else {
                None
            };
            let mut next_snapshot = ReverbDecaySlotSnapshot::from_preset(preset_index);
            if let Some(dw) = locked_dw {
                next_snapshot
                    .params
                    .set_fader_value(ConsoleFaderId::DryWet, dw);
            }
            *state.active_snapshot_mut() = next_snapshot;
            state.status_message = if state.lock_dry_wet {
                COPY_STATUS_PRESET_SWITCHED_LOCKED.to_string()
            } else {
                COPY_STATUS_PRESET_SWITCHED.to_string()
            };
        }
        ReverbDecayConsoleAction::PrevPreset => {
            let curr = state.active_snapshot().preset_index;
            let prev = (curr + BUILTIN_PRESET_COUNT - 1) % BUILTIN_PRESET_COUNT;
            apply_reverb_decay_console_action(state, &ReverbDecayConsoleAction::SelectPreset(prev));
        }
        ReverbDecayConsoleAction::NextPreset => {
            let curr = state.active_snapshot().preset_index;
            let next = (curr + 1) % BUILTIN_PRESET_COUNT;
            apply_reverb_decay_console_action(state, &ReverbDecayConsoleAction::SelectPreset(next));
        }
        ReverbDecayConsoleAction::SelectCompareSlot(slot) => {
            let locked_dw = if state.lock_dry_wet {
                Some(state.active_snapshot().params.dry_wet_pct())
            } else {
                None
            };
            state.active_slot = slot;
            if let Some(dw) = locked_dw {
                state
                    .active_snapshot_mut()
                    .params
                    .set_fader_value(ConsoleFaderId::DryWet, dw);
            }
            state.status_message = match slot {
                CompareSlot::SlotA => COPY_STATUS_SLOT_A.to_string(),
                CompareSlot::SlotB => COPY_STATUS_SLOT_B.to_string(),
            };
        }
        ReverbDecayConsoleAction::CopyActiveToOtherSlot => {
            let snapshot = *state.active_snapshot();
            match state.active_slot.other() {
                CompareSlot::SlotA => state.slot_a = snapshot,
                CompareSlot::SlotB => state.slot_b = snapshot,
            }
            state.status_message = COPY_STATUS_SLOT_COPIED.to_string();
        }
        ReverbDecayConsoleAction::ToggleLockDryWet => {
            state.lock_dry_wet = !state.lock_dry_wet;
            state.status_message = if state.lock_dry_wet {
                COPY_STATUS_LOCK_ON.to_string()
            } else {
                COPY_STATUS_LOCK_OFF.to_string()
            };
        }
        ReverbDecayConsoleAction::ToggleBinauralMonitor => {
            state.binaural_monitor = !state.binaural_monitor;
            state.status_message = if state.binaural_monitor {
                COPY_STATUS_BINAURAL_ON.to_string()
            } else {
                COPY_STATUS_BINAURAL_OFF.to_string()
            };
        }
        ReverbDecayConsoleAction::SetRt60Band { handle, rt60_s } => {
            state.active_rt60_handle = Some(handle);
            let params = &mut state.active_snapshot_mut().params;
            match handle {
                Rt60DragHandle::LowNode => {
                    params.rt60_low_s =
                        sanitize_clamp(rt60_s, RT60_MIN_S, RT60_MAX_S, params.rt60_low_s);
                }
                Rt60DragHandle::MidNode => {
                    params.rt60_mid_s =
                        sanitize_clamp(rt60_s, RT60_MIN_S, RT60_MAX_S, params.rt60_mid_s);
                }
                Rt60DragHandle::HighNode => {
                    params.rt60_high_s =
                        sanitize_clamp(rt60_s, RT60_MIN_S, RT60_MAX_S, params.rt60_high_s);
                }
                Rt60DragHandle::LowCrossover | Rt60DragHandle::HighCrossover => {}
            }
            params.validate_and_clamp();
            state.status_message = COPY_STATUS_RT60_UPDATED.to_string();
        }
        ReverbDecayConsoleAction::DragRt60Node {
            handle,
            delta_s,
            fine,
        } => {
            let scale = if fine { SHIFT_FINE_SCALE } else { 1.0 };
            let delta = if delta_s.is_finite() {
                delta_s * scale
            } else {
                0.0
            };
            let current = match handle {
                Rt60DragHandle::LowNode => state.active_snapshot().params.rt60_low_s,
                Rt60DragHandle::MidNode => state.active_snapshot().params.rt60_mid_s,
                Rt60DragHandle::HighNode => state.active_snapshot().params.rt60_high_s,
                Rt60DragHandle::LowCrossover | Rt60DragHandle::HighCrossover => return,
            };
            apply_reverb_decay_console_action(
                state,
                &ReverbDecayConsoleAction::SetRt60Band {
                    handle,
                    rt60_s: current + delta,
                },
            );
        }
        ReverbDecayConsoleAction::SetCrossoverHz { is_high, freq_hz } => {
            state.active_rt60_handle = Some(if is_high {
                Rt60DragHandle::HighCrossover
            } else {
                Rt60DragHandle::LowCrossover
            });
            let params = &mut state.active_snapshot_mut().params;
            if is_high {
                let min_allowed =
                    (params.low_crossover_hz + CROSSOVER_MIN_GAP_HZ).max(HIGH_XOVER_MIN_HZ);
                params.high_crossover_hz = sanitize_clamp(
                    freq_hz,
                    min_allowed,
                    HIGH_XOVER_MAX_HZ,
                    params.high_crossover_hz,
                );
            } else {
                let max_allowed =
                    (params.high_crossover_hz - CROSSOVER_MIN_GAP_HZ).min(LOW_XOVER_MAX_HZ);
                params.low_crossover_hz = sanitize_clamp(
                    freq_hz,
                    LOW_XOVER_MIN_HZ,
                    max_allowed,
                    params.low_crossover_hz,
                );
            }
            params.validate_and_clamp();
            state.status_message = COPY_STATUS_RT60_UPDATED.to_string();
        }
        ReverbDecayConsoleAction::DragCrossover {
            is_high,
            delta_log,
            fine,
        } => {
            let scale = if fine { SHIFT_FINE_SCALE } else { 1.0 };
            let delta = if delta_log.is_finite() {
                delta_log * scale
            } else {
                0.0
            };
            let current_hz = if is_high {
                state.active_snapshot().params.high_crossover_hz
            } else {
                state.active_snapshot().params.low_crossover_hz
            };
            let next_hz = current_hz * 2.0f32.powf(delta);
            apply_reverb_decay_console_action(
                state,
                &ReverbDecayConsoleAction::SetCrossoverHz {
                    is_high,
                    freq_hz: next_hz,
                },
            );
        }
        ReverbDecayConsoleAction::SelectFader(fader) => {
            state.selected_fader = Some(fader);
        }
        ReverbDecayConsoleAction::SetFaderNorm { fader, norm } => {
            state.selected_fader = Some(fader);
            state
                .active_snapshot_mut()
                .params
                .set_fader_norm(fader, norm);
            state.status_message = COPY_STATUS_FADER_UPDATED.to_string();
        }
        ReverbDecayConsoleAction::DragFaderDelta {
            fader,
            delta_norm,
            fine,
        } => {
            state.selected_fader = Some(fader);
            let scale = if fine { SHIFT_FINE_SCALE } else { 1.0 };
            let delta = if delta_norm.is_finite() {
                delta_norm * scale
            } else {
                0.0
            };
            let curr = state.active_snapshot().params.fader_norm(fader);
            state
                .active_snapshot_mut()
                .params
                .set_fader_norm(fader, (curr + delta).clamp(0.0, 1.0));
            state.status_message = COPY_STATUS_FADER_UPDATED.to_string();
        }
        ReverbDecayConsoleAction::ResetFaderDefault(fader) => {
            state.selected_fader = Some(fader);
            let preset_default = state.active_preset().defaults.fader_value(fader);
            state
                .active_snapshot_mut()
                .params
                .set_fader_value(fader, preset_default);
            state.status_message = COPY_STATUS_FADER_RESET.to_string();
        }
        ReverbDecayConsoleAction::ResetActivePresetDefaults => {
            let preset_idx = state.active_snapshot().preset_index;
            let locked_dw = if state.lock_dry_wet {
                Some(state.active_snapshot().params.dry_wet_pct())
            } else {
                None
            };
            let mut reset_snap = ReverbDecaySlotSnapshot::from_preset(preset_idx);
            if let Some(dw) = locked_dw {
                reset_snap
                    .params
                    .set_fader_value(ConsoleFaderId::DryWet, dw);
            }
            *state.active_snapshot_mut() = reset_snap;
            state.status_message = COPY_STATUS_PRESET_RESET.to_string();
        }
    }
}
