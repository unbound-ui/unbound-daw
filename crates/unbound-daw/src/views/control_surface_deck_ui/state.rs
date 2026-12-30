use unbound_ui::math::{Rect, Vec2};

use crate::views::control_surface_deck_ui::copy::{
    COPY_EXTENDED_CHANNEL_NAMES, COPY_STATUS_BANK_SHIFTED, COPY_STATUS_FADER_MOVED,
    COPY_STATUS_LED_TOGGLED, COPY_STATUS_MASTER_MOVED, COPY_STATUS_READY,
    COPY_STATUS_TRANSPORT_CHANGED, COPY_STATUS_VPOT_CHANGED, COPY_VPOT_BOOST_CUT, COPY_VPOT_SINGLE,
    COPY_VPOT_SPREAD, COPY_VPOT_WRAP,
};
use crate::views::studio_theme::ssot::{DawThemeId, SSOT_TRACK_SWATCH_COUNT};

pub const CONTROL_SURFACE_BANK_SIZE: usize = 8;
pub const CONTROL_SURFACE_MAX_TRACKS: usize = 32;
pub const CONTROL_SURFACE_DECK_MAX_PRIMITIVES: usize = 1350;
pub const VPOT_LED_COUNT: usize = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VPotLedMode {
    Single,
    BoostCut,
    Wrap,
    Spread,
}

impl VPotLedMode {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Single => COPY_VPOT_SINGLE,
            Self::BoostCut => COPY_VPOT_BOOST_CUT,
            Self::Wrap => COPY_VPOT_WRAP,
            Self::Spread => COPY_VPOT_SPREAD,
        }
    }

    #[must_use]
    pub fn active_led_mask(self, norm: f32) -> [bool; VPOT_LED_COUNT] {
        let clamped = if norm.is_finite() {
            norm.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let pos =
            ((clamped * (VPOT_LED_COUNT - 1) as f32).round() as usize).min(VPOT_LED_COUNT - 1);
        let center = VPOT_LED_COUNT / 2;
        let mut mask = [false; VPOT_LED_COUNT];

        match self {
            Self::Single => {
                mask[pos] = true;
            }
            Self::BoostCut => {
                let lo = pos.min(center);
                let hi = pos.max(center);
                for slot in mask.iter_mut().take(hi + 1).skip(lo) {
                    *slot = true;
                }
            }
            Self::Wrap => {
                for slot in mask.iter_mut().take(pos + 1) {
                    *slot = true;
                }
            }
            Self::Spread => {
                let radius = ((clamped * center as f32).round() as usize).min(center);
                let lo = center.saturating_sub(radius);
                let hi = (center + radius).min(VPOT_LED_COUNT - 1);
                for slot in mask.iter_mut().take(hi + 1).skip(lo) {
                    *slot = true;
                }
            }
        }
        mask
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedState {
    Off,
    On,
    Blinking,
}

impl LedState {
    #[must_use]
    pub fn is_lit(self, blink_phase: f32) -> bool {
        match self {
            Self::Off => false,
            Self::On => true,
            Self::Blinking => {
                let phase = if blink_phase.is_finite() {
                    blink_phase.rem_euclid(1.0)
                } else {
                    0.0
                };
                phase < 0.55
            }
        }
    }

    #[must_use]
    pub const fn cycle_toggle(self) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On => Self::Off,
            Self::Blinking => Self::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripLedKind {
    Mute,
    Solo,
    RecArm,
    Select,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TakeoverHint {
    Synced,
    MoveUp { target_norm: f32 },
    MoveDown { target_norm: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportButtonKind {
    Rewind,
    FastForward,
    Stop,
    Play,
    Record,
    Loop,
}

pub const ALL_TRANSPORT_BUTTONS: [TransportButtonKind; 6] = [
    TransportButtonKind::Rewind,
    TransportButtonKind::FastForward,
    TransportButtonKind::Stop,
    TransportButtonKind::Play,
    TransportButtonKind::Record,
    TransportButtonKind::Loop,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimecodeDisplay {
    pub digits: [u8; 10],
    pub smpte_mode: bool,
}

impl TimecodeDisplay {
    #[must_use]
    pub const fn beats_default() -> Self {
        Self {
            digits: [0, 0, 4, 2, 0, 1, 0, 2, 4, 0],
            smpte_mode: false,
        }
    }

    #[must_use]
    pub const fn smpte_default() -> Self {
        Self {
            digits: [0, 1, 0, 2, 1, 8, 1, 4, 0, 0],
            smpte_mode: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStripState {
    pub name: String,
    pub fader_norm: f32,
    pub fader_touched: bool,
    pub takeover: TakeoverHint,
    pub vpot_norm: f32,
    pub vpot_mode: VPotLedMode,
    pub mute: LedState,
    pub solo: LedState,
    pub rec_arm: LedState,
    pub select: LedState,
    pub meter_peak: f32,
    pub swatch_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasterStripState {
    pub fader_norm: f32,
    pub fader_touched: bool,
    pub takeover: TakeoverHint,
    pub meter_left: f32,
    pub meter_right: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportState {
    pub playing: bool,
    pub recording: bool,
    pub looping: bool,
    pub rewinding: bool,
    pub forwarding: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlSurfaceDeckState {
    pub theme_id: DawThemeId,
    pub connected: bool,
    pub bank_offset: usize,
    pub total_tracks: usize,
    pub strips: Vec<ChannelStripState>,
    pub master: MasterStripState,
    pub transport: TransportState,
    pub timecode: TimecodeDisplay,
    pub blink_phase: f32,
    pub status_message: String,
}

impl ControlSurfaceDeckState {
    #[must_use]
    pub fn default_idle(theme_id: DawThemeId) -> Self {
        let mut strips = Vec::with_capacity(CONTROL_SURFACE_MAX_TRACKS);
        for idx in 0..CONTROL_SURFACE_MAX_TRACKS {
            let name = COPY_EXTENDED_CHANNEL_NAMES[idx % COPY_EXTENDED_CHANNEL_NAMES.len()];
            strips.push(ChannelStripState {
                name: name.to_string(),
                fader_norm: 0.75,
                fader_touched: false,
                takeover: TakeoverHint::Synced,
                vpot_norm: 0.5,
                vpot_mode: VPotLedMode::BoostCut,
                mute: LedState::Off,
                solo: LedState::Off,
                rec_arm: LedState::Off,
                select: if idx == 0 {
                    LedState::On
                } else {
                    LedState::Off
                },
                meter_peak: 0.0,
                swatch_index: idx % SSOT_TRACK_SWATCH_COUNT,
            });
        }
        Self {
            theme_id,
            connected: false,
            bank_offset: 0,
            total_tracks: CONTROL_SURFACE_MAX_TRACKS,
            strips,
            master: MasterStripState {
                fader_norm: 0.75,
                fader_touched: false,
                takeover: TakeoverHint::Synced,
                meter_left: 0.0,
                meter_right: 0.0,
            },
            transport: TransportState {
                playing: false,
                recording: false,
                looping: false,
                rewinding: false,
                forwarding: false,
            },
            timecode: TimecodeDisplay {
                digits: [0, 0, 1, 1, 0, 0, 0, 0, 0, 0],
                smpte_mode: false,
            },
            blink_phase: 0.0,
            status_message: COPY_STATUS_READY.to_string(),
        }
    }

    #[must_use]
    pub fn studio_mix_showcase(theme_id: DawThemeId) -> Self {
        let mut state = Self::default_idle(theme_id);
        state.connected = true;
        state.timecode = TimecodeDisplay::beats_default();
        state.transport = TransportState {
            playing: true,
            recording: false,
            looping: true,
            rewinding: false,
            forwarding: false,
        };
        state.master = MasterStripState {
            fader_norm: 0.74,
            fader_touched: false,
            takeover: TakeoverHint::Synced,
            meter_left: 0.78,
            meter_right: 0.74,
        };

        struct StripShowcasePreset {
            fader_norm: f32,
            fader_touched: bool,
            takeover: TakeoverHint,
            vpot_norm: f32,
            vpot_mode: VPotLedMode,
            mute: LedState,
            solo: LedState,
            rec_arm: LedState,
            select: LedState,
            meter_peak: f32,
        }

        let presets = [
            StripShowcasePreset {
                fader_norm: 0.78,
                fader_touched: false,
                takeover: TakeoverHint::Synced,
                vpot_norm: 0.50,
                vpot_mode: VPotLedMode::Single,
                mute: LedState::Off,
                solo: LedState::Off,
                rec_arm: LedState::Off,
                select: LedState::On,
                meter_peak: 0.82,
            },
            StripShowcasePreset {
                fader_norm: 0.42,
                fader_touched: false,
                takeover: TakeoverHint::MoveUp { target_norm: 0.72 },
                vpot_norm: 0.36,
                vpot_mode: VPotLedMode::BoostCut,
                mute: LedState::Off,
                solo: LedState::Off,
                rec_arm: LedState::Off,
                select: LedState::Off,
                meter_peak: 0.64,
            },
            StripShowcasePreset {
                fader_norm: 0.71,
                fader_touched: true,
                takeover: TakeoverHint::Synced,
                vpot_norm: 0.64,
                vpot_mode: VPotLedMode::Wrap,
                mute: LedState::Off,
                solo: LedState::On,
                rec_arm: LedState::Off,
                select: LedState::On,
                meter_peak: 0.76,
            },
            StripShowcasePreset {
                fader_norm: 0.65,
                fader_touched: false,
                takeover: TakeoverHint::Synced,
                vpot_norm: 0.72,
                vpot_mode: VPotLedMode::Spread,
                mute: LedState::Off,
                solo: LedState::Off,
                rec_arm: LedState::Off,
                select: LedState::Off,
                meter_peak: 0.58,
            },
            StripShowcasePreset {
                fader_norm: 0.54,
                fader_touched: false,
                takeover: TakeoverHint::Synced,
                vpot_norm: 0.25,
                vpot_mode: VPotLedMode::BoostCut,
                mute: LedState::On,
                solo: LedState::Off,
                rec_arm: LedState::Off,
                select: LedState::Off,
                meter_peak: 0.12,
            },
            StripShowcasePreset {
                fader_norm: 0.84,
                fader_touched: false,
                takeover: TakeoverHint::MoveDown { target_norm: 0.52 },
                vpot_norm: 0.80,
                vpot_mode: VPotLedMode::Wrap,
                mute: LedState::Off,
                solo: LedState::Off,
                rec_arm: LedState::Off,
                select: LedState::Off,
                meter_peak: 0.68,
            },
            StripShowcasePreset {
                fader_norm: 0.76,
                fader_touched: true,
                takeover: TakeoverHint::Synced,
                vpot_norm: 0.50,
                vpot_mode: VPotLedMode::Single,
                mute: LedState::Off,
                solo: LedState::Blinking,
                rec_arm: LedState::Blinking,
                select: LedState::On,
                meter_peak: 0.88,
            },
            StripShowcasePreset {
                fader_norm: 0.60,
                fader_touched: false,
                takeover: TakeoverHint::Synced,
                vpot_norm: 0.60,
                vpot_mode: VPotLedMode::Spread,
                mute: LedState::Off,
                solo: LedState::Off,
                rec_arm: LedState::On,
                select: LedState::Off,
                meter_peak: 0.45,
            },
        ];

        for (i, p) in presets.iter().enumerate() {
            if let Some(strip) = state.strips.get_mut(i) {
                strip.fader_norm = p.fader_norm;
                strip.fader_touched = p.fader_touched;
                strip.takeover = p.takeover;
                strip.vpot_norm = p.vpot_norm;
                strip.vpot_mode = p.vpot_mode;
                strip.mute = p.mute;
                strip.solo = p.solo;
                strip.rec_arm = p.rec_arm;
                strip.select = p.select;
                strip.meter_peak = p.meter_peak;
            }
        }
        state.blink_phase = 0.2;
        state
    }

    #[must_use]
    pub fn full_load_stress_showcase(theme_id: DawThemeId) -> Self {
        let mut state = Self::studio_mix_showcase(theme_id);
        state.transport = TransportState {
            playing: true,
            recording: true,
            looping: true,
            rewinding: true,
            forwarding: true,
        };
        state.master = MasterStripState {
            fader_norm: 0.55,
            fader_touched: true,
            takeover: TakeoverHint::MoveUp { target_norm: 0.82 },
            meter_left: 0.94,
            meter_right: 0.91,
        };
        for (idx, strip) in state
            .strips
            .iter_mut()
            .enumerate()
            .take(CONTROL_SURFACE_BANK_SIZE)
        {
            strip.fader_touched = true;
            strip.vpot_mode = VPotLedMode::Wrap;
            strip.vpot_norm = 1.0;
            strip.mute = LedState::On;
            strip.solo = LedState::Blinking;
            strip.rec_arm = LedState::Blinking;
            strip.select = LedState::On;
            strip.meter_peak = 0.92;
            strip.takeover = if idx % 2 == 0 {
                TakeoverHint::MoveUp { target_norm: 0.86 }
            } else {
                TakeoverHint::MoveDown { target_norm: 0.28 }
            };
        }
        state
    }

    #[must_use]
    pub fn visible_strip(&self, slot: usize) -> Option<&ChannelStripState> {
        if slot >= CONTROL_SURFACE_BANK_SIZE {
            return None;
        }
        self.strips.get(self.bank_offset.saturating_add(slot))
    }

    #[must_use]
    pub fn visible_strip_mut(&mut self, slot: usize) -> Option<&mut ChannelStripState> {
        if slot >= CONTROL_SURFACE_BANK_SIZE {
            return None;
        }
        self.strips.get_mut(self.bank_offset.saturating_add(slot))
    }

    #[must_use]
    pub fn max_bank_offset(&self) -> usize {
        self.total_tracks
            .min(self.strips.len())
            .saturating_sub(CONTROL_SURFACE_BANK_SIZE)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlSurfaceDeckAction {
    SetChannelFader {
        slot: usize,
        norm: f32,
        touched: bool,
    },
    SetMasterFader {
        norm: f32,
        touched: bool,
    },
    StepChannelVPot {
        slot: usize,
        delta: f32,
    },
    ToggleChannelLed {
        slot: usize,
        kind: StripLedKind,
    },
    ShiftBank {
        delta_tracks: isize,
    },
    PressTransport(TransportButtonKind),
    ToggleTimecodeMode,
    AdvanceAnimation {
        dt_sec: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ControlSurfaceDeckRenderStats {
    pub chrome_primitives: usize,
    pub lcd_primitives: usize,
    pub strip_primitives: usize,
    pub master_primitives: usize,
    pub bottom_bar_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlSurfaceDeckLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub timecode_rect: Rect,
    pub lcd_bar_rect: Rect,
    pub lcd_channel_rects: [Rect; CONTROL_SURFACE_BANK_SIZE],
    pub lcd_master_rect: Rect,
    pub strip_rects: [Rect; CONTROL_SURFACE_BANK_SIZE],
    pub vpot_rects: [Rect; CONTROL_SURFACE_BANK_SIZE],
    pub led_mute_rects: [Rect; CONTROL_SURFACE_BANK_SIZE],
    pub led_solo_rects: [Rect; CONTROL_SURFACE_BANK_SIZE],
    pub led_arm_rects: [Rect; CONTROL_SURFACE_BANK_SIZE],
    pub led_select_rects: [Rect; CONTROL_SURFACE_BANK_SIZE],
    pub fader_track_rects: [Rect; CONTROL_SURFACE_BANK_SIZE],
    pub master_strip_rect: Rect,
    pub master_fader_track_rect: Rect,
    pub bottom_bar_rect: Rect,
    pub bank_prev_rect: Rect,
    pub nudge_left_rect: Rect,
    pub bank_window_rect: Rect,
    pub nudge_right_rect: Rect,
    pub bank_next_rect: Rect,
    pub transport_rects: [Rect; 6],
    pub footer_rect: Rect,
}

impl ControlSurfaceDeckLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = viewport_size.x.max(960.0);
        let height = viewport_size.y.max(660.0);
        let pad = 14.0;
        let gap = 8.0;
        let inner_w = width - pad * 2.0;

        let header_h = 56.0;
        let lcd_h = 62.0;
        let bottom_bar_h = 60.0;
        let footer_h = 28.0;

        let header_rect = Rect::new(pad, pad, inner_w, header_h);
        let timecode_w = (inner_w * 0.30).clamp(300.0, 380.0);
        let timecode_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - timecode_w - 10.0,
            header_rect.origin.y + 8.0,
            timecode_w,
            header_h - 16.0,
        );

        let lcd_y = header_rect.origin.y + header_rect.size.y + gap;
        let lcd_bar_rect = Rect::new(pad, lcd_y, inner_w, lcd_h);

        let strips_y = lcd_bar_rect.origin.y + lcd_bar_rect.size.y + gap;
        let footer_y = height - pad - footer_h;
        let bottom_bar_y = footer_y - gap - bottom_bar_h;
        let strips_h = (bottom_bar_y - gap - strips_y).max(320.0);

        let master_gap = 12.0;
        let strip_gap = 6.0;
        let master_w = (inner_w * 0.135).clamp(132.0, 174.0);
        let channels_total_w = inner_w - master_w - master_gap;
        let strip_w = ((channels_total_w - strip_gap * (CONTROL_SURFACE_BANK_SIZE - 1) as f32)
            / CONTROL_SURFACE_BANK_SIZE as f32)
            .max(88.0);

        let mut lcd_channel_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); CONTROL_SURFACE_BANK_SIZE];
        let mut strip_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); CONTROL_SURFACE_BANK_SIZE];
        let mut vpot_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); CONTROL_SURFACE_BANK_SIZE];
        let mut led_mute_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); CONTROL_SURFACE_BANK_SIZE];
        let mut led_solo_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); CONTROL_SURFACE_BANK_SIZE];
        let mut led_arm_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); CONTROL_SURFACE_BANK_SIZE];
        let mut led_select_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); CONTROL_SURFACE_BANK_SIZE];
        let mut fader_track_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); CONTROL_SURFACE_BANK_SIZE];

        let lcd_inner_y = lcd_bar_rect.origin.y + 6.0;
        let lcd_inner_h = lcd_bar_rect.size.y - 12.0;

        for col in 0..CONTROL_SURFACE_BANK_SIZE {
            let x = pad + col as f32 * (strip_w + strip_gap);
            lcd_channel_rects[col] = Rect::new(x, lcd_inner_y, strip_w, lcd_inner_h);
            let srect = Rect::new(x, strips_y, strip_w, strips_h);
            strip_rects[col] = srect;

            let vpot_y = srect.origin.y + 24.0;
            let vpot_h = 84.0;
            vpot_rects[col] = Rect::new(srect.origin.x + 6.0, vpot_y, srect.size.x - 12.0, vpot_h);

            let led_y = vpot_y + vpot_h + 6.0;
            let led_gap = 4.0;
            let led_w = ((srect.size.x - 12.0 - led_gap) * 0.5).max(30.0);
            let led_h = 22.0;
            led_mute_rects[col] = Rect::new(srect.origin.x + 6.0, led_y, led_w, led_h);
            led_solo_rects[col] =
                Rect::new(srect.origin.x + 6.0 + led_w + led_gap, led_y, led_w, led_h);
            led_arm_rects[col] =
                Rect::new(srect.origin.x + 6.0, led_y + led_h + led_gap, led_w, led_h);
            led_select_rects[col] = Rect::new(
                srect.origin.x + 6.0 + led_w + led_gap,
                led_y + led_h + led_gap,
                led_w,
                led_h,
            );

            let fader_top = led_y + led_h * 2.0 + led_gap + 14.0;
            let fader_bottom = srect.origin.y + srect.size.y - 30.0;
            let fader_h = (fader_bottom - fader_top).max(120.0);
            fader_track_rects[col] = Rect::new(
                srect.origin.x + 10.0,
                fader_top,
                srect.size.x - 20.0,
                fader_h,
            );
        }

        let master_x = pad + channels_total_w + master_gap;
        let lcd_master_rect = Rect::new(master_x, lcd_inner_y, master_w, lcd_inner_h);
        let master_strip_rect = Rect::new(master_x, strips_y, master_w, strips_h);
        let master_fader_top = master_strip_rect.origin.y + 112.0;
        let master_fader_bottom = master_strip_rect.origin.y + master_strip_rect.size.y - 30.0;
        let master_fader_track_rect = Rect::new(
            master_strip_rect.origin.x + 14.0,
            master_fader_top,
            master_strip_rect.size.x - 54.0,
            (master_fader_bottom - master_fader_top).max(140.0),
        );

        let bottom_bar_rect = Rect::new(pad, bottom_bar_y, inner_w, bottom_bar_h);
        let btn_y = bottom_bar_rect.origin.y + 11.0;
        let btn_h = bottom_bar_rect.size.y - 22.0;
        let bank_btn_w = 82.0;
        let nudge_btn_w = 78.0;
        let window_pill_w = 128.0;
        let b_gap = 6.0;
        let bx0 = bottom_bar_rect.origin.x + 10.0;
        let bank_prev_rect = Rect::new(bx0, btn_y, bank_btn_w, btn_h);
        let nudge_left_rect = Rect::new(
            bank_prev_rect.origin.x + bank_prev_rect.size.x + b_gap,
            btn_y,
            nudge_btn_w,
            btn_h,
        );
        let bank_window_rect = Rect::new(
            nudge_left_rect.origin.x + nudge_left_rect.size.x + b_gap,
            btn_y,
            window_pill_w,
            btn_h,
        );
        let nudge_right_rect = Rect::new(
            bank_window_rect.origin.x + bank_window_rect.size.x + b_gap,
            btn_y,
            nudge_btn_w,
            btn_h,
        );
        let bank_next_rect = Rect::new(
            nudge_right_rect.origin.x + nudge_right_rect.size.x + b_gap,
            btn_y,
            bank_btn_w,
            btn_h,
        );

        let t_btn_w = 74.0;
        let t_gap = 8.0;
        let t_total_w = t_btn_w * 6.0 + t_gap * 5.0;
        let t_start_x = (bottom_bar_rect.origin.x + bottom_bar_rect.size.x - 12.0 - t_total_w)
            .max(bank_next_rect.origin.x + bank_next_rect.size.x + 14.0);
        let mut transport_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 6];
        for (i, rect) in transport_rects.iter_mut().enumerate() {
            *rect = Rect::new(
                t_start_x + i as f32 * (t_btn_w + t_gap),
                btn_y,
                t_btn_w,
                btn_h,
            );
        }

        let footer_rect = Rect::new(pad, footer_y, inner_w, footer_h);

        Self {
            root_rect: Rect::new(0.0, 0.0, width, height),
            header_rect,
            timecode_rect,
            lcd_bar_rect,
            lcd_channel_rects,
            lcd_master_rect,
            strip_rects,
            vpot_rects,
            led_mute_rects,
            led_solo_rects,
            led_arm_rects,
            led_select_rects,
            fader_track_rects,
            master_strip_rect,
            master_fader_track_rect,
            bottom_bar_rect,
            bank_prev_rect,
            nudge_left_rect,
            bank_window_rect,
            nudge_right_rect,
            bank_next_rect,
            transport_rects,
            footer_rect,
        }
    }
}

pub fn apply_deck_action(state: &mut ControlSurfaceDeckState, action: &ControlSurfaceDeckAction) {
    match *action {
        ControlSurfaceDeckAction::SetChannelFader {
            slot,
            norm,
            touched,
        } => {
            let clamped = if norm.is_finite() {
                norm.clamp(0.0, 1.0)
            } else {
                0.75
            };
            if let Some(strip) = state.visible_strip_mut(slot) {
                strip.fader_norm = clamped;
                strip.fader_touched = touched;
                match strip.takeover {
                    TakeoverHint::MoveUp { target_norm } if clamped >= target_norm - 0.02 => {
                        strip.takeover = TakeoverHint::Synced;
                    }
                    TakeoverHint::MoveDown { target_norm } if clamped <= target_norm + 0.02 => {
                        strip.takeover = TakeoverHint::Synced;
                    }
                    _ => {}
                }
            }
            state.status_message = COPY_STATUS_FADER_MOVED.to_string();
        }
        ControlSurfaceDeckAction::SetMasterFader { norm, touched } => {
            let clamped = if norm.is_finite() {
                norm.clamp(0.0, 1.0)
            } else {
                0.75
            };
            state.master.fader_norm = clamped;
            state.master.fader_touched = touched;
            match state.master.takeover {
                TakeoverHint::MoveUp { target_norm } if clamped >= target_norm - 0.02 => {
                    state.master.takeover = TakeoverHint::Synced;
                }
                TakeoverHint::MoveDown { target_norm } if clamped <= target_norm + 0.02 => {
                    state.master.takeover = TakeoverHint::Synced;
                }
                _ => {}
            }
            state.status_message = COPY_STATUS_MASTER_MOVED.to_string();
        }
        ControlSurfaceDeckAction::StepChannelVPot { slot, delta } => {
            let step = if delta.is_finite() { delta } else { 0.0 };
            if let Some(strip) = state.visible_strip_mut(slot) {
                strip.vpot_norm = (strip.vpot_norm + step).clamp(0.0, 1.0);
            }
            state.status_message = COPY_STATUS_VPOT_CHANGED.to_string();
        }
        ControlSurfaceDeckAction::ToggleChannelLed { slot, kind } => {
            if let Some(strip) = state.visible_strip_mut(slot) {
                match kind {
                    StripLedKind::Mute => strip.mute = strip.mute.cycle_toggle(),
                    StripLedKind::Solo => strip.solo = strip.solo.cycle_toggle(),
                    StripLedKind::RecArm => strip.rec_arm = strip.rec_arm.cycle_toggle(),
                    StripLedKind::Select => strip.select = strip.select.cycle_toggle(),
                }
            }
            state.status_message = COPY_STATUS_LED_TOGGLED.to_string();
        }
        ControlSurfaceDeckAction::ShiftBank { delta_tracks } => {
            let max_off = state.max_bank_offset() as isize;
            let next = (state.bank_offset as isize + delta_tracks).clamp(0, max_off) as usize;
            state.bank_offset = next;
            state.status_message = COPY_STATUS_BANK_SHIFTED.to_string();
        }
        ControlSurfaceDeckAction::PressTransport(kind) => {
            match kind {
                TransportButtonKind::Play => {
                    state.transport.playing = !state.transport.playing;
                    state.transport.rewinding = false;
                    state.transport.forwarding = false;
                }
                TransportButtonKind::Stop => {
                    state.transport.playing = false;
                    state.transport.recording = false;
                    state.transport.rewinding = false;
                    state.transport.forwarding = false;
                }
                TransportButtonKind::Record => {
                    state.transport.recording = !state.transport.recording;
                    if state.transport.recording {
                        state.transport.playing = true;
                    }
                }
                TransportButtonKind::Loop => {
                    state.transport.looping = !state.transport.looping;
                }
                TransportButtonKind::Rewind => {
                    state.transport.rewinding = !state.transport.rewinding;
                    state.transport.forwarding = false;
                }
                TransportButtonKind::FastForward => {
                    state.transport.forwarding = !state.transport.forwarding;
                    state.transport.rewinding = false;
                }
            }
            state.status_message = COPY_STATUS_TRANSPORT_CHANGED.to_string();
        }
        ControlSurfaceDeckAction::ToggleTimecodeMode => {
            state.timecode = if state.timecode.smpte_mode {
                TimecodeDisplay::beats_default()
            } else {
                TimecodeDisplay::smpte_default()
            };
            state.status_message = COPY_STATUS_TRANSPORT_CHANGED.to_string();
        }
        ControlSurfaceDeckAction::AdvanceAnimation { dt_sec } => {
            let dt = if dt_sec.is_finite() {
                dt_sec.clamp(0.0, 2.0)
            } else {
                0.0
            };
            state.blink_phase = (state.blink_phase + dt * 1.4).rem_euclid(1.0);
        }
    }
}
