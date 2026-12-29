use unbound_daw_core::timebase::PPQ;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrimaryTimebase {
    #[default]
    Musical,
    Physical,
}

impl PrimaryTimebase {
    pub const fn toggle(self) -> Self {
        match self {
            Self::Musical => Self::Physical,
            Self::Physical => Self::Musical,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureSpec {
    pub numerator: u8,
    pub denominator: u8,
}

impl Default for TimeSignatureSpec {
    fn default() -> Self {
        Self::four_four()
    }
}

impl TimeSignatureSpec {
    pub const fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub const fn new(numerator: u8, denominator: u8) -> Self {
        let safe_num = if numerator == 0 { 4 } else { numerator };
        let safe_den = match denominator {
            2 | 4 | 8 | 16 => denominator,
            _ => 4,
        };
        Self {
            numerator: safe_num,
            denominator: safe_den,
        }
    }

    pub const fn ticks_per_beat(self) -> u64 {
        (PPQ * 4) / (self.denominator as u64)
    }

    pub const fn ticks_per_bar(self) -> u64 {
        self.ticks_per_beat() * (self.numerator as u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MusicalPosition {
    pub bar: u32,
    pub beat: u8,
    pub sub_tick: u16,
    pub beat_index_in_bar: u8,
    pub beat_fraction: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalTimecode {
    pub minutes: u32,
    pub seconds: u8,
    pub millis: u16,
    pub total_millis: u64,
    pub sample_frame: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualTimebaseReadout {
    pub musical: MusicalPosition,
    pub physical: PhysicalTimecode,
    pub musical_display: String,
    pub physical_display: String,
    pub sample_display: String,
    pub loop_range_display: Option<String>,
}

pub fn compute_musical_position(
    playhead_tick: u64,
    time_sig: TimeSignatureSpec,
) -> MusicalPosition {
    let ticks_per_beat = time_sig.ticks_per_beat().max(1);
    let ticks_per_bar = time_sig.ticks_per_bar().max(ticks_per_beat);

    let bar_zero = playhead_tick / ticks_per_bar;
    let rem_in_bar = playhead_tick % ticks_per_bar;
    let beat_zero = rem_in_bar / ticks_per_beat;
    let sub_tick = rem_in_bar % ticks_per_beat;

    let beat_fraction = (sub_tick as f32 / ticks_per_beat as f32).clamp(0.0, 0.999);

    MusicalPosition {
        bar: (bar_zero + 1).min(u64::from(u32::MAX)) as u32,
        beat: (beat_zero + 1).min(u64::from(u8::MAX)) as u8,
        sub_tick: sub_tick.min(u64::from(u16::MAX)) as u16,
        beat_index_in_bar: beat_zero.min(u64::from(u8::MAX)) as u8,
        beat_fraction,
    }
}

pub fn compute_physical_timecode(
    playhead_tick: u64,
    bpm_milli: u32,
    sample_rate_hz: u32,
) -> PhysicalTimecode {
    let safe_bpm = u128::from(bpm_milli.max(1));
    let safe_sr = u128::from(sample_rate_hz.max(1));
    let denom = u128::from(PPQ) * safe_bpm;

    let millis_num = u128::from(playhead_tick) * 60_000_000_u128;
    let total_millis_u128 = (millis_num + denom / 2) / denom;
    let total_millis = total_millis_u128.min(u128::from(u64::MAX)) as u64;

    let sample_num = u128::from(playhead_tick) * 60_000_u128 * safe_sr;
    let sample_frame_u128 = (sample_num + denom / 2) / denom;
    let sample_frame = sample_frame_u128.min(u128::from(u64::MAX)) as u64;

    let minutes = (total_millis / 60_000).min(u64::from(u32::MAX)) as u32;
    let seconds = ((total_millis / 1_000) % 60) as u8;
    let millis = (total_millis % 1_000) as u16;

    PhysicalTimecode {
        minutes,
        seconds,
        millis,
        total_millis,
        sample_frame,
    }
}

pub fn format_musical_position(pos: MusicalPosition) -> String {
    format!("{:03}:{}:{:03}", pos.bar, pos.beat, pos.sub_tick)
}

pub fn format_physical_timecode(tc: PhysicalTimecode) -> String {
    format!("{:02}:{:02}.{:03}", tc.minutes, tc.seconds, tc.millis)
}

pub fn format_loop_bar_range(
    loop_range_ticks: (u64, u64),
    time_sig: TimeSignatureSpec,
) -> String {
    let start = compute_musical_position(loop_range_ticks.0, time_sig);
    let end = compute_musical_position(loop_range_ticks.1, time_sig);
    format!(
        "循环 {}:{}- {}:{}",
        start.bar, start.beat, end.bar, end.beat
    )
}

pub fn compute_dual_timebase_readout(
    playhead_tick: u64,
    bpm_milli: u32,
    time_sig: TimeSignatureSpec,
    sample_rate_hz: u32,
    loop_range_ticks: Option<(u64, u64)>,
) -> DualTimebaseReadout {
    let musical = compute_musical_position(playhead_tick, time_sig);
    let physical = compute_physical_timecode(playhead_tick, bpm_milli, sample_rate_hz);
    let musical_display = format_musical_position(musical);
    let physical_display = format_physical_timecode(physical);
    let sample_display = format!("第 {} 采样", physical.sample_frame);
    let loop_range_display = loop_range_ticks.map(|range| format_loop_bar_range(range, time_sig));

    DualTimebaseReadout {
        musical,
        physical,
        musical_display,
        physical_display,
        sample_display,
        loop_range_display,
    }
}
