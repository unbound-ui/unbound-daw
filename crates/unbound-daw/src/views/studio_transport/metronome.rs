use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_transport::copy::{
    COPY_COUNT_IN_OFF, COPY_COUNT_IN_ONE, COPY_COUNT_IN_SHORT_OFF, COPY_COUNT_IN_SHORT_ONE,
    COPY_COUNT_IN_SHORT_TWO, COPY_COUNT_IN_TWO,
};
use crate::views::studio_transport::timecode::{MusicalPosition, TimeSignatureSpec};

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
            (Self::Off, true) => COPY_COUNT_IN_SHORT_OFF,
            (Self::OneBar, true) => COPY_COUNT_IN_SHORT_ONE,
            (Self::TwoBars, true) => COPY_COUNT_IN_SHORT_TWO,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetronomeState {
    pub enabled: bool,
    pub count_in: CountInBars,
    pub volume: f32,
    pub accent_first_beat: bool,
    pub count_in_remaining_beats: u8,
}

impl Default for MetronomeState {
    fn default() -> Self {
        Self {
            enabled: false,
            count_in: CountInBars::Off,
            volume: 0.72,
            accent_first_beat: true,
            count_in_remaining_beats: 0,
        }
    }
}

impl MetronomeState {
    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
    }

    pub fn cycle_count_in(&mut self) {
        self.count_in = self.count_in.next();
    }

    pub fn set_count_in(&mut self, bars: CountInBars) {
        self.count_in = bars;
    }

    pub fn set_volume(&mut self, value: f32) {
        if value.is_finite() {
            self.volume = value.clamp(0.0, 1.0);
        }
    }

    pub fn begin_count_in(&mut self, beats_per_bar: u8) {
        self.count_in_remaining_beats = self.count_in.bars().saturating_mul(beats_per_bar.max(1));
    }

    pub fn advance_count_in_beat(&mut self) -> bool {
        if self.count_in_remaining_beats > 0 {
            self.count_in_remaining_beats -= 1;
            true
        } else {
            false
        }
    }

    pub fn cancel_count_in(&mut self) {
        self.count_in_remaining_beats = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeatLedSnapshot {
    pub total_beats: u8,
    pub active_beat: Option<u8>,
    pub is_downbeat: bool,
    pub is_count_in: bool,
}

pub fn compute_beat_led_snapshot(
    metronome: &MetronomeState,
    is_playing: bool,
    pos: MusicalPosition,
    time_sig: TimeSignatureSpec,
) -> BeatLedSnapshot {
    let total_beats = time_sig.numerator.clamp(2, 8);
    if metronome.count_in_remaining_beats > 0 {
        let elapsed = total_beats.saturating_sub(
            ((metronome.count_in_remaining_beats - 1) % total_beats) + 1,
        );
        return BeatLedSnapshot {
            total_beats,
            active_beat: Some(elapsed),
            is_downbeat: elapsed == 0,
            is_count_in: true,
        };
    }

    if !metronome.enabled || !is_playing {
        return BeatLedSnapshot {
            total_beats,
            active_beat: None,
            is_downbeat: false,
            is_count_in: false,
        };
    }

    let active = pos.beat_index_in_bar % total_beats;
    BeatLedSnapshot {
        total_beats,
        active_beat: Some(active),
        is_downbeat: active == 0 && metronome.accent_first_beat,
        is_count_in: false,
    }
}

pub fn build_metronome_led_commands(
    snapshot: BeatLedSnapshot,
    dark: bool,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let bg = if dark {
        Draw2dColor::Rgba([20, 24, 34, 255])
    } else {
        Draw2dColor::Rgba([232, 236, 244, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([54, 62, 80, 255])
    } else {
        Draw2dColor::Rgba([192, 200, 214, 255])
    };
    let inactive_fill = if dark {
        Draw2dColor::Rgba([52, 60, 76, 255])
    } else {
        Draw2dColor::Rgba([186, 194, 208, 255])
    };
    let downbeat_fill = if dark {
        Draw2dColor::Rgba([248, 186, 62, 255])
    } else {
        Draw2dColor::Rgba([218, 134, 16, 255])
    };
    let weak_beat_fill = if dark {
        Draw2dColor::Rgba([62, 204, 174, 255])
    } else {
        Draw2dColor::Rgba([22, 152, 128, 255])
    };
    let count_in_fill = if dark {
        Draw2dColor::Rgba([242, 96, 86, 255])
    } else {
        Draw2dColor::Rgba([208, 52, 46, 255])
    };

    let count = usize::from(snapshot.total_beats.max(2));
    let mut cmds = Vec::with_capacity(count + 2);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, width, height),
        radius: 6.0,
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let padding_x = 8.0_f32;
    let usable_w = (width - padding_x * 2.0).max(8.0);
    let step = usable_w / (count as f32);
    let radius = (height * 0.27).clamp(3.0, 5.0);
    let cy = height * 0.5;

    for idx in 0..count {
        let cx = padding_x + step * (idx as f32 + 0.5);
        let is_active = snapshot.active_beat == Some(idx as u8);
        let fill = if !is_active {
            inactive_fill
        } else if snapshot.is_count_in {
            count_in_fill
        } else if idx == 0 && snapshot.is_downbeat {
            downbeat_fill
        } else {
            weak_beat_fill
        };
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: if is_active { radius + 0.6 } else { radius },
            fill,
            stroke: border,
            stroke_width: if is_active { 0.0 } else { 0.8 },
            opacity: if is_active { 1.0 } else { 0.72 },
        });
    }

    cmds
}
