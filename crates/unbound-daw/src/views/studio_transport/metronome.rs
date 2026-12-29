use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, RawNodeDesc, Role, SliderDesc, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_transport::copy::{
    COPY_ACC_COUNT_IN, COPY_ACC_METRONOME, COPY_ACC_METRONOME_LEDS, COPY_ACC_METRONOME_VOL_DOWN,
    COPY_ACC_METRONOME_VOL_SLIDER, COPY_ACC_METRONOME_VOL_UP, COPY_BTN_METRONOME,
    COPY_BTN_METRONOME_NARROW, COPY_COUNT_IN_OFF, COPY_COUNT_IN_OFF_NARROW, COPY_COUNT_IN_ONE,
    COPY_COUNT_IN_ONE_NARROW, COPY_COUNT_IN_TWO, COPY_COUNT_IN_TWO_NARROW, format_metronome_volume,
};
use crate::views::studio_transport::state::{
    KEY_STUDIO_COUNT_IN_BTN, KEY_STUDIO_METRONOME_GROUP, KEY_STUDIO_METRONOME_LED_CANVAS,
    KEY_STUDIO_METRONOME_TOGGLE_BTN, KEY_STUDIO_METRONOME_VOL_DOWN_BTN,
    KEY_STUDIO_METRONOME_VOL_SLIDER, KEY_STUDIO_METRONOME_VOL_UP_BTN, StudioTransportAction,
};
use crate::views::studio_transport::timecode::MusicalTimecode;

pub const DEFAULT_METRONOME_VOLUME_PERCENT: u8 = 75;
pub const METRONOME_VOLUME_STEP_PERCENT: i8 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CountInBars {
    #[default]
    Off,
    OneBar,
    TwoBars,
}

impl CountInBars {
    pub const fn bars(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::OneBar => 1,
            Self::TwoBars => 2,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::OneBar,
            Self::OneBar => Self::TwoBars,
            Self::TwoBars => Self::Off,
        }
    }

    pub const fn label(self, narrow: bool) -> &'static str {
        match (self, narrow) {
            (Self::Off, false) => COPY_COUNT_IN_OFF,
            (Self::OneBar, false) => COPY_COUNT_IN_ONE,
            (Self::TwoBars, false) => COPY_COUNT_IN_TWO,
            (Self::Off, true) => COPY_COUNT_IN_OFF_NARROW,
            (Self::OneBar, true) => COPY_COUNT_IN_ONE_NARROW,
            (Self::TwoBars, true) => COPY_COUNT_IN_TWO_NARROW,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MetronomeBeatKind {
    #[default]
    Silent,
    Downbeat,
    Subbeat,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetronomeState {
    pub enabled: bool,
    pub count_in: CountInBars,
    pub volume_percent: u8,
    pub active_beat: MetronomeBeatKind,
    pub current_beat_index: u8,
    pub beat_pulse: f32,
    pub count_in_remaining_beats: u8,
}

impl Default for MetronomeState {
    fn default() -> Self {
        Self {
            enabled: false,
            count_in: CountInBars::Off,
            volume_percent: DEFAULT_METRONOME_VOLUME_PERCENT,
            active_beat: MetronomeBeatKind::Silent,
            current_beat_index: 1,
            beat_pulse: 0.0,
            count_in_remaining_beats: 0,
        }
    }
}

impl MetronomeState {
    pub fn toggle_enabled(&mut self) {
        self.enabled = !self.enabled;
        if !self.enabled {
            self.active_beat = MetronomeBeatKind::Silent;
            self.beat_pulse = 0.0;
        }
    }

    pub fn cycle_count_in(&mut self) -> CountInBars {
        self.count_in = self.count_in.next();
        if self.count_in == CountInBars::Off {
            self.count_in_remaining_beats = 0;
        }
        self.count_in
    }

    pub fn set_count_in(&mut self, bars: CountInBars) {
        self.count_in = bars;
        if bars == CountInBars::Off {
            self.count_in_remaining_beats = 0;
        }
    }

    pub fn set_volume_percent(&mut self, percent: u8) {
        self.volume_percent = percent.min(100);
    }

    pub fn step_volume(&mut self, delta: i8) {
        let next = i16::from(self.volume_percent) + i16::from(delta);
        self.volume_percent = next.clamp(0, 100) as u8;
    }

    pub fn volume_gain(&self) -> f32 {
        f32::from(self.volume_percent) / 100.0
    }

    pub fn start_count_in(&mut self, numerator: u8) {
        let beats = self.count_in.bars().saturating_mul(numerator.clamp(1, 16));
        self.count_in_remaining_beats = beats;
        if beats > 0 {
            self.active_beat = MetronomeBeatKind::Downbeat;
            self.current_beat_index = 1;
            self.beat_pulse = 1.0;
        }
    }

    pub fn advance_count_in_beat(&mut self, numerator: u8) -> bool {
        if self.count_in_remaining_beats == 0 {
            return false;
        }
        self.count_in_remaining_beats -= 1;
        if self.count_in_remaining_beats == 0 {
            self.active_beat = MetronomeBeatKind::Silent;
            self.beat_pulse = 0.0;
            return false;
        }
        let num = numerator.clamp(1, 16);
        let next_idx = (self.current_beat_index % num) + 1;
        self.current_beat_index = next_idx;
        self.active_beat = if next_idx == 1 {
            MetronomeBeatKind::Downbeat
        } else {
            MetronomeBeatKind::Subbeat
        };
        self.beat_pulse = 1.0;
        true
    }

    pub fn sync_from_musical_position(&mut self, pos: &MusicalTimecode, is_playing: bool) {
        if !is_playing || (!self.enabled && self.count_in_remaining_beats == 0) {
            self.active_beat = MetronomeBeatKind::Silent;
            self.beat_pulse = 0.0;
            self.current_beat_index = pos.beat.max(1);
            return;
        }
        self.current_beat_index = pos.beat.max(1);
        self.active_beat = if pos.beat == 1 {
            MetronomeBeatKind::Downbeat
        } else {
            MetronomeBeatKind::Subbeat
        };
        let beat_ticks = u32::from(pos.tick);
        self.beat_pulse = (1.0 - (beat_ticks as f32 / 960.0)).clamp(0.25, 1.0);
    }
}

pub fn build_metronome_led_commands(
    state: &MetronomeState,
    numerator: u8,
    dark: bool,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let beat_count = usize::from(numerator.clamp(1, 8));
    let w = width.max(40.0);
    let h = height.max(16.0);
    let mut cmds = Vec::with_capacity(beat_count + 2);

    let bg = if dark {
        Draw2dColor::Rgba([20, 25, 35, 255])
    } else {
        Draw2dColor::Rgba([224, 230, 240, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([54, 62, 80, 255])
    } else {
        Draw2dColor::Rgba([180, 190, 206, 255])
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = 4.0;
    let gap = 3.0;
    let total_gap = gap * (beat_count.saturating_sub(1) as f32);
    let led_w = ((w - pad * 2.0 - total_gap) / (beat_count as f32)).max(4.0);
    let led_h = (h - pad * 2.0).max(6.0);

    let inactive = if dark {
        Draw2dColor::Rgba([48, 56, 72, 255])
    } else {
        Draw2dColor::Rgba([188, 196, 210, 255])
    };
    let downbeat_on = if dark {
        Draw2dColor::Rgba([248, 178, 54, 255])
    } else {
        Draw2dColor::Rgba([212, 128, 14, 255])
    };
    let subbeat_on = if dark {
        Draw2dColor::Rgba([72, 214, 152, 255])
    } else {
        Draw2dColor::Rgba([24, 150, 96, 255])
    };

    for idx in 0..beat_count {
        let beat_num = (idx + 1) as u8;
        let is_lit =
            state.active_beat != MetronomeBeatKind::Silent && state.current_beat_index == beat_num;
        let fill = if is_lit {
            if beat_num == 1 {
                downbeat_on
            } else {
                subbeat_on
            }
        } else {
            inactive
        };
        let opacity = if is_lit {
            state.beat_pulse.clamp(0.45, 1.0)
        } else {
            0.75
        };
        let x = pad + (idx as f32) * (led_w + gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, pad, led_w, led_h),
            radii: [2.5; 4],
            fill,
            stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
            stroke_width: 0.0,
            opacity,
        });
    }

    cmds
}

pub fn build_metronome_control_strip(
    state: &MetronomeState,
    numerator: u8,
    narrow: bool,
    dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let group_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(4.0, 2.0, 4.0, 2.0))
        .gap(if narrow { 3.0 } else { 5.0 });

    view.container(KEY_STUDIO_METRONOME_GROUP, group_desc, |group| {
        let metro_label = if narrow {
            COPY_BTN_METRONOME_NARROW
        } else {
            COPY_BTN_METRONOME
        };
        let metro_btn = ButtonDesc::toggle_button(metro_label, state.enabled)
            .compact()
            .with_accessible_name(COPY_ACC_METRONOME);
        group.button_action(
            KEY_STUDIO_METRONOME_TOGGLE_BTN,
            metro_btn,
            StudioTransportAction::ToggleMetronome,
        );

        let count_in_btn = ButtonDesc::new(Rect::ZERO, state.count_in.label(narrow))
            .with_variant(if state.count_in == CountInBars::Off {
                ButtonVariant::Subtle
            } else {
                ButtonVariant::Secondary
            })
            .compact()
            .with_accessible_name(COPY_ACC_COUNT_IN);
        group.button_action(
            KEY_STUDIO_COUNT_IN_BTN,
            count_in_btn,
            StudioTransportAction::CycleCountIn,
        );

        let led_w = if narrow { 44.0 } else { 56.0 };
        let led_h = 20.0;
        let led_cmds = build_metronome_led_commands(state, numerator, dark, led_w, led_h);
        group.canvas_draw_list(
            KEY_STUDIO_METRONOME_LED_CANVAS,
            Some(Vec2::new(led_w, led_h)),
            led_cmds,
        );
        group.declare_semantic(
            KEY_STUDIO_METRONOME_LED_CANVAS,
            Role::Status,
            COPY_ACC_METRONOME_LEDS,
        );

        let vol_down = ButtonDesc::new(Rect::ZERO, "-")
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_ACC_METRONOME_VOL_DOWN);
        group.button_action(
            KEY_STUDIO_METRONOME_VOL_DOWN_BTN,
            vol_down,
            StudioTransportAction::StepMetronomeVolume(-METRONOME_VOLUME_STEP_PERCENT),
        );

        if !narrow {
            let mut slider =
                SliderDesc::new(Rect::ZERO, "", f32::from(state.volume_percent), 0.0, 100.0);
            slider.accessible_name = Some(COPY_ACC_METRONOME_VOL_SLIDER.to_string());
            group.slider_action_sized(KEY_STUDIO_METRONOME_VOL_SLIDER, slider, 64.0, |next| {
                let pct = if next.is_finite() {
                    next.round().clamp(0.0, 100.0) as u8
                } else {
                    DEFAULT_METRONOME_VOLUME_PERCENT
                };
                StudioTransportAction::SetMetronomeVolumePercent(pct)
            });
        }

        group.badge(
            ui_key!("studio_metronome_vol_badge"),
            BadgeDesc::label(format_metronome_volume(state.volume_percent)),
        );

        let vol_up = ButtonDesc::new(Rect::ZERO, "+")
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_ACC_METRONOME_VOL_UP);
        group.button_action(
            KEY_STUDIO_METRONOME_VOL_UP_BTN,
            vol_up,
            StudioTransportAction::StepMetronomeVolume(METRONOME_VOLUME_STEP_PERCENT),
        );
    });
}
