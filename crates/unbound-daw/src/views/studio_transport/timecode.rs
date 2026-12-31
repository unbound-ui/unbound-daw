use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, PPQ, RoundingMode, SampleRate, Tick,
    TimeSignature, Timebase,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_transport::copy::format_bpm_readout;

const MICROS_PER_MINUTE: u128 = 60_000_000;
const MILLIS_PER_SECOND: u64 = 1_000;
const SECONDS_PER_MINUTE: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimebaseDisplayPriority {
    #[default]
    MusicalPrimary,
    PhysicalPrimary,
}

impl TimebaseDisplayPriority {
    pub const fn toggled(self) -> Self {
        match self {
            Self::MusicalPrimary => Self::PhysicalPrimary,
            Self::PhysicalPrimary => Self::MusicalPrimary,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalTimecode {
    pub bar: u64,
    pub beat: u8,
    pub tick: u16,
    pub numerator: u8,
    pub denominator: u8,
}

impl MusicalTimecode {
    pub fn from_tick(tick: u64, numerator: u8, denominator: u8) -> Self {
        let safe_num = numerator.clamp(1, 32);
        let beat_unit = BeatUnit::from_denominator(denominator).unwrap_or(BeatUnit::Quarter);
        let Ok(sig) = TimeSignature::new(safe_num, beat_unit)
            .or_else(|_| TimeSignature::new(4, BeatUnit::Quarter))
        else {
            return Self {
                bar: 1,
                beat: 1,
                tick: 0,
                numerator: 4,
                denominator: 4,
            };
        };
        let bbt = sig.tick_to_bar_beat_tick(Tick::new(tick));
        Self {
            bar: bbt.bar,
            beat: bbt.beat,
            tick: bbt.tick,
            numerator: sig.numerator(),
            denominator: sig.beat_unit().denominator(),
        }
    }

    pub fn format_lcd(&self) -> String {
        format!("{:03}:{}:{:03}", self.bar, self.beat, self.tick)
    }

    pub fn format_time_signature(&self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }

    pub const fn is_downbeat(&self) -> bool {
        self.beat == 1 && self.tick == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalTimecode {
    pub minutes: u64,
    pub seconds: u8,
    pub millis: u16,
    pub total_millis: u64,
    pub sample_frame: u64,
}

impl PhysicalTimecode {
    pub fn from_tick_exact(tick: u64, bpm_milli: u32, sample_rate_hz: u32) -> Self {
        let safe_bpm = bpm_milli.clamp(MIN_BPM_MILLI, MAX_BPM_MILLI);
        let safe_sr = sample_rate_hz.max(1);
        let sample_frame = BpmMilli::new(safe_bpm)
            .ok()
            .zip(TimeSignature::new(4, BeatUnit::Quarter).ok())
            .zip(SampleRate::new(safe_sr).ok())
            .and_then(|((bpm, sig), sr)| {
                Timebase::new(bpm, sig)
                    .tick_to_sample(Tick::new(tick), sr, RoundingMode::Nearest)
                    .ok()
                    .map(|f| f.get())
            })
            .unwrap_or(0);

        let denom = u128::from(PPQ) * u128::from(safe_bpm);
        let numer = u128::from(tick) * MICROS_PER_MINUTE;
        let total_millis = ((numer + denom / 2) / denom).min(u128::from(u64::MAX)) as u64;
        Self::from_total_millis(total_millis, sample_frame)
    }

    pub fn from_sample_frame(sample_frame: u64, sample_rate_hz: u32) -> Self {
        let safe_sr = u128::from(sample_rate_hz.max(1));
        let numer = u128::from(sample_frame) * 1_000;
        let total_millis = ((numer + safe_sr / 2) / safe_sr).min(u128::from(u64::MAX)) as u64;
        Self::from_total_millis(total_millis, sample_frame)
    }

    fn from_total_millis(total_millis: u64, sample_frame: u64) -> Self {
        let total_secs = total_millis / MILLIS_PER_SECOND;
        let millis = (total_millis % MILLIS_PER_SECOND) as u16;
        let minutes = total_secs / SECONDS_PER_MINUTE;
        let seconds = (total_secs % SECONDS_PER_MINUTE) as u8;
        Self {
            minutes,
            seconds,
            millis,
            total_millis,
            sample_frame,
        }
    }

    pub fn format_lcd(&self) -> String {
        format!("{:02}:{:02}.{:03}", self.minutes, self.seconds, self.millis)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DualTimecodeReadout {
    pub musical: MusicalTimecode,
    pub physical: PhysicalTimecode,
    pub priority: TimebaseDisplayPriority,
    pub loop_start_bar: u64,
    pub loop_end_bar: u64,
    pub loop_enabled: bool,
}

impl DualTimecodeReadout {
    #[allow(clippy::too_many_arguments)]
    pub fn compute(
        playhead_tick: u64,
        bpm_milli: u32,
        sample_rate_hz: u32,
        numerator: u8,
        denominator: u8,
        loop_start_tick: u64,
        loop_end_tick: u64,
        loop_enabled: bool,
        priority: TimebaseDisplayPriority,
    ) -> Self {
        let musical = MusicalTimecode::from_tick(playhead_tick, numerator, denominator);
        let physical = PhysicalTimecode::from_tick_exact(playhead_tick, bpm_milli, sample_rate_hz);
        let start_pos = MusicalTimecode::from_tick(loop_start_tick, numerator, denominator);
        let end_pos =
            MusicalTimecode::from_tick(loop_end_tick.max(loop_start_tick), numerator, denominator);
        Self {
            musical,
            physical,
            priority,
            loop_start_bar: start_pos.bar,
            loop_end_bar: end_pos.bar,
            loop_enabled,
        }
    }

    pub fn primary_text(&self) -> String {
        match self.priority {
            TimebaseDisplayPriority::MusicalPrimary => self.musical.format_lcd(),
            TimebaseDisplayPriority::PhysicalPrimary => self.physical.format_lcd(),
        }
    }

    pub fn secondary_text(&self) -> String {
        match self.priority {
            TimebaseDisplayPriority::MusicalPrimary => self.physical.format_lcd(),
            TimebaseDisplayPriority::PhysicalPrimary => self.musical.format_lcd(),
        }
    }

    pub fn loop_range_text(&self) -> String {
        format!("{:03}–{:03}", self.loop_start_bar, self.loop_end_bar)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_dual_timecode_lcd_commands(
    readout: &DualTimecodeReadout,
    bpm_milli: u32,
    is_playing: bool,
    is_recording: bool,
    dark: bool,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let w = width.max(168.0);
    let h = height.max(38.0);
    let mut cmds = Vec::with_capacity(14);

    let bg = if dark {
        Draw2dColor::Rgba([14, 18, 26, 255])
    } else {
        Draw2dColor::Rgba([232, 237, 245, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([54, 64, 84, 255])
    } else {
        Draw2dColor::Rgba([176, 186, 204, 255])
    };
    let bevel = if dark {
        Draw2dColor::Rgba([30, 38, 52, 220])
    } else {
        Draw2dColor::Rgba([255, 255, 255, 210])
    };
    let primary_fg = if dark {
        Draw2dColor::Rgba([128, 232, 255, 255])
    } else {
        Draw2dColor::Rgba([12, 74, 130, 255])
    };
    let secondary_fg = if dark {
        Draw2dColor::Rgba([170, 186, 210, 230])
    } else {
        Draw2dColor::Rgba([62, 76, 98, 230])
    };
    let pill_bg = if dark {
        Draw2dColor::Rgba([24, 31, 44, 255])
    } else {
        Draw2dColor::Rgba([216, 224, 236, 255])
    };
    let loop_accent = if readout.loop_enabled {
        if dark {
            Draw2dColor::Rgba([92, 218, 168, 255])
        } else {
            Draw2dColor::Rgba([18, 134, 88, 255])
        }
    } else {
        secondary_fg
    };
    let status_dot = if is_recording {
        Draw2dColor::Rgba([238, 72, 72, 255])
    } else if is_playing {
        Draw2dColor::Rgba([68, 214, 142, 255])
    } else if dark {
        Draw2dColor::Rgba([92, 104, 126, 255])
    } else {
        Draw2dColor::Rgba([138, 150, 170, 255])
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(6.0, 1.5),
        end: Vec2::new(w - 6.0, 1.5),
        color: bevel,
        width: 1.0,
        opacity: 0.75,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(8.0, h * 0.5 - 3.5, 7.0, 7.0),
        radii: [3.5; 4],
        fill: status_dot,
        stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let right_col_w = if w >= 220.0 { 88.0 } else { 66.0 };
    let readout_x = 20.0;
    let readout_w = (w - readout_x - right_col_w - 8.0).max(74.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(readout_x, 3.0, readout_w, 19.0),
        readout.primary_text(),
        15.0,
        primary_fg,
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(readout_x, 22.0, readout_w, 14.0),
        readout.secondary_text(),
        10.5,
        secondary_fg,
    ));

    let sep_x = w - right_col_w - 4.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(sep_x, 5.0),
        end: Vec2::new(sep_x, h - 5.0),
        color: border,
        width: 1.0,
        opacity: 0.7,
    });

    let meta_x = sep_x + 6.0;
    let meta_w = (right_col_w - 6.0).max(52.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(meta_x, 4.0, meta_w, 14.0),
        radii: [3.0; 4],
        fill: pill_bg,
        stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let top_meta = if w >= 220.0 {
        format!(
            "{} · {}",
            readout.musical.format_time_signature(),
            format_bpm_readout(bpm_milli)
        )
    } else {
        readout.musical.format_time_signature()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(meta_x + 4.0, 5.0, (meta_w - 6.0).max(30.0), 12.0),
        top_meta,
        9.5,
        secondary_fg,
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(meta_x, 21.0, meta_w, 14.0),
        radii: [3.0; 4],
        fill: pill_bg,
        stroke: if readout.loop_enabled {
            loop_accent
        } else {
            Draw2dColor::Rgba([0, 0, 0, 0])
        },
        stroke_width: if readout.loop_enabled { 0.8 } else { 0.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(meta_x + 4.0, 22.0, (meta_w - 6.0).max(30.0), 12.0),
        readout.loop_range_text(),
        9.5,
        loop_accent,
    ));

    cmds
}
