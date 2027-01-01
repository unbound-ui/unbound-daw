use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PPQ: u32 = 960;
const MAX_STRING_COUNT: usize = 12;
const MAX_CAPO_FRET: i8 = 24;
const MAX_FRET: u8 = 24;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_TEMPO_BPM_X100: u32 = 2_000;
const MAX_TEMPO_BPM_X100: u32 = 40_000;
const MAX_ALLOWED_SPREAD_TICKS: u32 = 3_840;
const MAX_JITTER_TICKS: u32 = 240;
const MIN_SWING_RATIO_BPS: u16 = 5_000;
const MAX_SWING_RATIO_BPS: u16 = 8_500;
const MAX_ACCENT_BOOST: i8 = 64;
const MIN_ACCENT_BOOST: i8 = -64;
const MAX_MUTE_SCALE_BPS: u16 = 10_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn ppq() -> u32 {
    PPQ
}

pub fn max_string_count() -> usize {
    MAX_STRING_COUNT
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StrummerError {
    EmptyTuning,
    TooManyStrings {
        count: usize,
        max: usize,
    },
    OpenPitchOutOfRange {
        string_index: usize,
        pitch: u8,
    },
    CapoOutOfRange {
        capo: i8,
        max: i8,
    },
    StringIndexOutOfRange {
        string_index: usize,
        string_count: usize,
    },
    FretOutOfRange {
        string_index: usize,
        fret: u8,
        max_fret: u8,
    },
    ComputedPitchOutOfRange {
        string_index: usize,
        open_pitch: u8,
        capo: i8,
        fret: u8,
        raw_pitch: i32,
    },
    InvalidTempoBpm {
        bpm_x100: u32,
    },
    InvalidSpreadClamping {
        min_ticks: u32,
        max_ticks: u32,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidAccentBoost {
        boost: i8,
    },
    InvalidMuteVelocityScale {
        scale_bps: u16,
    },
    InvalidNoteDuration {
        ticks: u32,
    },
    InvalidMuteDuration {
        ticks: u32,
    },
    EmptyVoicing,
    InvalidSwingRatio {
        ratio_bps: u16,
    },
    InvalidJitterTicks {
        jitter_ticks: u32,
    },
    InvalidChokeTick {
        choke_tick: u64,
        strum_start_tick: u64,
    },
    EmptyStrokePattern,
    NonMonotonicStrokeStart {
        previous_tick: u64,
        current_tick: u64,
    },
}

impl fmt::Display for StrummerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTuning => write!(f, "定弦配置不能为空，至少需要包含一根弦"),
            Self::TooManyStrings { count, max } => {
                write!(f, "弦数 {} 超出最大允许上限 {} 弦", count, max)
            }
            Self::OpenPitchOutOfRange {
                string_index,
                pitch,
            } => write!(
                f,
                "第 {} 弦的空弦音高 {} 超出标准音高范围（0 至 127）",
                string_index, pitch
            ),
            Self::CapoOutOfRange { capo, max } => {
                write!(f, "变调夹偏移 {} 超出允许范围（0 至 {} 品）", capo, max)
            }
            Self::StringIndexOutOfRange {
                string_index,
                string_count,
            } => write!(
                f,
                "弦索引 {} 越界，当前定弦仅包含 {} 根弦",
                string_index, string_count
            ),
            Self::FretOutOfRange {
                string_index,
                fret,
                max_fret,
            } => write!(
                f,
                "第 {} 弦的品位 {} 超出最大品数限制 {}",
                string_index, fret, max_fret
            ),
            Self::ComputedPitchOutOfRange {
                string_index,
                open_pitch,
                capo,
                fret,
                raw_pitch,
            } => write!(
                f,
                "第 {} 弦合成音高 {} 越界（空弦 {}、变调夹 {}、品位 {}）",
                string_index, raw_pitch, open_pitch, capo, fret
            ),
            Self::InvalidTempoBpm { bpm_x100 } => write!(
                f,
                "曲速参数 {}（百分之一拍每分）超出允许范围（{} 至 {}）",
                bpm_x100, MIN_TEMPO_BPM_X100, MAX_TEMPO_BPM_X100
            ),
            Self::InvalidSpreadClamping {
                min_ticks,
                max_ticks,
            } => write!(
                f,
                "扫弦跨度钳制区间无效：最小 {} 刻、最大 {} 刻（上限 {} 刻）",
                min_ticks, max_ticks, MAX_ALLOWED_SPREAD_TICKS
            ),
            Self::InvalidVelocity { velocity } => {
                write!(f, "基础力度 {} 无效，必须在 1 至 127 之间", velocity)
            }
            Self::InvalidAccentBoost { boost } => write!(
                f,
                "重音弦力度增益 {} 超出允许范围（{} 至 {}）",
                boost, MIN_ACCENT_BOOST, MAX_ACCENT_BOOST
            ),
            Self::InvalidMuteVelocityScale { scale_bps } => write!(
                f,
                "闷音切弦力度比例 {} 超出允许范围（1 至 {}）",
                scale_bps, MAX_MUTE_SCALE_BPS
            ),
            Self::InvalidNoteDuration { ticks } => {
                write!(f, "音符默认延音时值 {} 无效，必须大于 0 刻", ticks)
            }
            Self::InvalidMuteDuration { ticks } => {
                write!(f, "闷音切弦时值 {} 无效，必须大于 0 刻", ticks)
            }
            Self::EmptyVoicing => write!(f, "和弦声部未包含任何可发声的弦"),
            Self::InvalidSwingRatio { ratio_bps } => write!(
                f,
                "摇摆扫弦比例 {} 超出允许范围（{} 至 {}）",
                ratio_bps, MIN_SWING_RATIO_BPS, MAX_SWING_RATIO_BPS
            ),
            Self::InvalidJitterTicks { jitter_ticks } => write!(
                f,
                "确定性抖动幅度 {} 刻超出最大上限 {} 刻",
                jitter_ticks, MAX_JITTER_TICKS
            ),
            Self::InvalidChokeTick {
                choke_tick,
                strum_start_tick,
            } => write!(
                f,
                "切弦止音时刻 {} 早于扫弦起始时刻 {}",
                choke_tick, strum_start_tick
            ),
            Self::EmptyStrokePattern => write!(f, "扫弦织体序列不能为空"),
            Self::NonMonotonicStrokeStart {
                previous_tick,
                current_tick,
            } => write!(
                f,
                "扫弦织体起始时刻非递增：前序 {} 刻大于当前 {} 刻",
                previous_tick, current_tick
            ),
        }
    }
}

impl Error for StrummerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumDirection {
    Downstroke,
    Upstroke,
    Alternate {
        stroke_index: u64,
        start_with_downstroke: bool,
    },
    FingerstyleInsideOut,
    FingerstyleOutsideIn,
    MuteChuck {
        downstroke: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimingCurve {
    Linear,
    Accelerando,
    Decelerando,
    Swing { ratio_bps: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringFingering {
    Muted,
    Fretted(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringTuning {
    open_pitches: Vec<u8>,
    capo: i8,
}

impl StringTuning {
    pub fn from_open_pitches(open_pitches: Vec<u8>, capo: i8) -> Result<Self, StrummerError> {
        let tuning = Self { open_pitches, capo };
        tuning.validate()?;
        Ok(tuning)
    }

    pub fn standard_guitar_6(capo: i8) -> Result<Self, StrummerError> {
        Self::from_open_pitches(vec![40, 45, 50, 55, 59, 64], capo)
    }

    pub fn drop_d_guitar_6(capo: i8) -> Result<Self, StrummerError> {
        Self::from_open_pitches(vec![38, 45, 50, 55, 59, 64], capo)
    }

    pub fn twelve_string_guitar(capo: i8) -> Result<Self, StrummerError> {
        Self::from_open_pitches(vec![40, 52, 45, 57, 50, 62, 55, 67, 59, 59, 64, 64], capo)
    }

    pub fn open_pitches(&self) -> &[u8] {
        &self.open_pitches
    }

    pub fn capo(&self) -> i8 {
        self.capo
    }

    pub fn string_count(&self) -> usize {
        self.open_pitches.len()
    }

    pub fn validate(&self) -> Result<(), StrummerError> {
        if self.open_pitches.is_empty() {
            return Err(StrummerError::EmptyTuning);
        }
        if self.open_pitches.len() > MAX_STRING_COUNT {
            return Err(StrummerError::TooManyStrings {
                count: self.open_pitches.len(),
                max: MAX_STRING_COUNT,
            });
        }
        if self.capo < 0 || self.capo > MAX_CAPO_FRET {
            return Err(StrummerError::CapoOutOfRange {
                capo: self.capo,
                max: MAX_CAPO_FRET,
            });
        }
        for (idx, &pitch) in self.open_pitches.iter().enumerate() {
            if pitch > MAX_MIDI_PITCH {
                return Err(StrummerError::OpenPitchOutOfRange {
                    string_index: idx,
                    pitch,
                });
            }
        }
        Ok(())
    }

    pub fn resolve_pitch(&self, string_index: usize, fret: u8) -> Result<u8, StrummerError> {
        self.validate()?;
        let Some(&open_pitch) = self.open_pitches.get(string_index) else {
            return Err(StrummerError::StringIndexOutOfRange {
                string_index,
                string_count: self.open_pitches.len(),
            });
        };
        if fret > MAX_FRET {
            return Err(StrummerError::FretOutOfRange {
                string_index,
                fret,
                max_fret: MAX_FRET,
            });
        }
        let raw_pitch = i32::from(open_pitch) + i32::from(self.capo) + i32::from(fret);
        if !(0..=i32::from(MAX_MIDI_PITCH)).contains(&raw_pitch) {
            return Err(StrummerError::ComputedPitchOutOfRange {
                string_index,
                open_pitch,
                capo: self.capo,
                fret,
                raw_pitch,
            });
        }
        Ok(raw_pitch as u8)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuitarVoicing {
    string_states: BTreeMap<usize, StringFingering>,
    accent_strings: BTreeSet<usize>,
}

impl GuitarVoicing {
    pub fn new() -> Self {
        Self {
            string_states: BTreeMap::new(),
            accent_strings: BTreeSet::new(),
        }
    }

    pub fn from_frets(frets: &[Option<u8>]) -> Self {
        let mut voicing = Self::new();
        for (idx, entry) in frets.iter().enumerate() {
            match entry {
                Some(fret) => {
                    voicing.set_string(idx, StringFingering::Fretted(*fret));
                }
                None => {
                    voicing.set_string(idx, StringFingering::Muted);
                }
            }
        }
        voicing
    }

    pub fn set_string(&mut self, string_index: usize, fingering: StringFingering) {
        self.string_states.insert(string_index, fingering);
    }

    pub fn set_accent(&mut self, string_index: usize, enabled: bool) {
        if enabled {
            self.accent_strings.insert(string_index);
        } else {
            self.accent_strings.remove(&string_index);
        }
    }

    pub fn string_states(&self) -> &BTreeMap<usize, StringFingering> {
        &self.string_states
    }

    pub fn accent_strings(&self) -> &BTreeSet<usize> {
        &self.accent_strings
    }

    pub fn active_string_notes(
        &self,
        tuning: &StringTuning,
    ) -> Result<Vec<ActiveStringNote>, StrummerError> {
        tuning.validate()?;
        for &accent_idx in &self.accent_strings {
            if accent_idx >= tuning.string_count() {
                return Err(StrummerError::StringIndexOutOfRange {
                    string_index: accent_idx,
                    string_count: tuning.string_count(),
                });
            }
        }
        let mut notes = Vec::new();
        for (&string_index, &fingering) in &self.string_states {
            if string_index >= tuning.string_count() {
                return Err(StrummerError::StringIndexOutOfRange {
                    string_index,
                    string_count: tuning.string_count(),
                });
            }
            if let StringFingering::Fretted(fret) = fingering {
                let midi_pitch = tuning.resolve_pitch(string_index, fret)?;
                notes.push(ActiveStringNote {
                    string_index,
                    fret,
                    midi_pitch,
                    is_accent: self.accent_strings.contains(&string_index),
                });
            }
        }
        if notes.is_empty() {
            return Err(StrummerError::EmptyVoicing);
        }
        Ok(notes)
    }
}

impl Default for GuitarVoicing {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveStringNote {
    pub string_index: usize,
    pub fret: u8,
    pub midi_pitch: u8,
    pub is_accent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrumTimingConfig {
    pub tempo_bpm_x100: u32,
    pub spread_ticks: u32,
    pub min_spread_ticks: u32,
    pub max_spread_ticks: u32,
    pub curve: TimingCurve,
    pub jitter_max_ticks: u32,
    pub seed: u64,
    pub note_duration_ticks: u32,
    pub mute_chuck_duration_ticks: u32,
}

impl StrumTimingConfig {
    pub fn validate(&self) -> Result<(), StrummerError> {
        if self.tempo_bpm_x100 < MIN_TEMPO_BPM_X100 || self.tempo_bpm_x100 > MAX_TEMPO_BPM_X100 {
            return Err(StrummerError::InvalidTempoBpm {
                bpm_x100: self.tempo_bpm_x100,
            });
        }
        if self.min_spread_ticks > self.max_spread_ticks
            || self.max_spread_ticks > MAX_ALLOWED_SPREAD_TICKS
        {
            return Err(StrummerError::InvalidSpreadClamping {
                min_ticks: self.min_spread_ticks,
                max_ticks: self.max_spread_ticks,
            });
        }
        if let TimingCurve::Swing { ratio_bps } = self.curve
            && !(MIN_SWING_RATIO_BPS..=MAX_SWING_RATIO_BPS).contains(&ratio_bps)
        {
            return Err(StrummerError::InvalidSwingRatio { ratio_bps });
        }
        if self.jitter_max_ticks > MAX_JITTER_TICKS {
            return Err(StrummerError::InvalidJitterTicks {
                jitter_ticks: self.jitter_max_ticks,
            });
        }
        if self.note_duration_ticks == 0 {
            return Err(StrummerError::InvalidNoteDuration {
                ticks: self.note_duration_ticks,
            });
        }
        if self.mute_chuck_duration_ticks == 0 {
            return Err(StrummerError::InvalidMuteDuration {
                ticks: self.mute_chuck_duration_ticks,
            });
        }
        Ok(())
    }

    pub fn clamped_spread_ticks(&self) -> Result<u32, StrummerError> {
        self.validate()?;
        Ok(self
            .spread_ticks
            .clamp(self.min_spread_ticks, self.max_spread_ticks))
    }
}

impl Default for StrumTimingConfig {
    fn default() -> Self {
        Self {
            tempo_bpm_x100: 12_000,
            spread_ticks: 96,
            min_spread_ticks: 0,
            max_spread_ticks: 960,
            curve: TimingCurve::Linear,
            jitter_max_ticks: 0,
            seed: 0x51a7_2027_0071_0001,
            note_duration_ticks: 960,
            mute_chuck_duration_ticks: 45,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityConfig {
    pub base_velocity: u8,
    pub velocity_tilt: i16,
    pub accent_boost: i8,
    pub mute_chuck_velocity_scale_bps: u16,
}

impl VelocityConfig {
    pub fn validate(&self) -> Result<(), StrummerError> {
        if self.base_velocity == 0 || self.base_velocity > MAX_MIDI_VELOCITY {
            return Err(StrummerError::InvalidVelocity {
                velocity: self.base_velocity,
            });
        }
        if self.accent_boost < MIN_ACCENT_BOOST || self.accent_boost > MAX_ACCENT_BOOST {
            return Err(StrummerError::InvalidAccentBoost {
                boost: self.accent_boost,
            });
        }
        if self.mute_chuck_velocity_scale_bps == 0
            || self.mute_chuck_velocity_scale_bps > MAX_MUTE_SCALE_BPS
        {
            return Err(StrummerError::InvalidMuteVelocityScale {
                scale_bps: self.mute_chuck_velocity_scale_bps,
            });
        }
        Ok(())
    }

    pub fn compute_step_velocity(
        &self,
        step_index: usize,
        total_notes: usize,
        is_accent: bool,
        is_mute_chuck: bool,
    ) -> Result<u8, StrummerError> {
        self.validate()?;
        let tilt_delta = if total_notes <= 1 {
            0
        } else {
            let numerator = i64::from(self.velocity_tilt) * (step_index as i64);
            let denominator = (total_notes - 1) as i64;
            if numerator >= 0 {
                (numerator + denominator / 2) / denominator
            } else {
                (numerator - denominator / 2) / denominator
            }
        };
        let mut raw = i64::from(self.base_velocity) + tilt_delta;
        if is_accent {
            raw += i64::from(self.accent_boost);
        }
        if is_mute_chuck {
            raw = (raw * i64::from(self.mute_chuck_velocity_scale_bps) + 5_000) / 10_000;
        }
        Ok(raw.clamp(1, i64::from(MAX_MIDI_VELOCITY)) as u8)
    }
}

impl Default for VelocityConfig {
    fn default() -> Self {
        Self {
            base_velocity: 96,
            velocity_tilt: -12,
            accent_boost: 16,
            mute_chuck_velocity_scale_bps: 6_500,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChokeConfig {
    pub choke_tick: Option<u64>,
    pub all_strings_off_on_next_strum: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiEventKind {
    NoteOff,
    NoteOn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrumMidiEvent {
    pub tick: u64,
    pub kind: MidiEventKind,
    pub string_index: usize,
    pub pitch: u8,
    pub velocity: u8,
}

impl StrumMidiEvent {
    fn sort_key(&self) -> (u64, MidiEventKind, usize, u8, u8) {
        (
            self.tick,
            self.kind,
            self.string_index,
            self.pitch,
            self.velocity,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumStrokeRequest {
    pub start_tick: u64,
    pub voicing: GuitarVoicing,
    pub direction: StrumDirection,
    pub choke: ChokeConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumSequencePlan {
    pub events: Vec<StrumMidiEvent>,
    pub ordered_notes: Vec<ActiveStringNote>,
    pub effective_spread_ticks: u32,
    pub digest_fnv1a64: u64,
    pub active_strings_by_pitch: BTreeMap<u8, BTreeSet<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiStrummerSpec {
    pub tuning: StringTuning,
    pub timing: StrumTimingConfig,
    pub velocity: VelocityConfig,
}

impl MidiStrummerSpec {
    pub fn new(
        tuning: StringTuning,
        timing: StrumTimingConfig,
        velocity: VelocityConfig,
    ) -> Result<Self, StrummerError> {
        tuning.validate()?;
        timing.validate()?;
        velocity.validate()?;
        Ok(Self {
            tuning,
            timing,
            velocity,
        })
    }

    pub fn render_single_strum(
        &self,
        start_tick: u64,
        voicing: &GuitarVoicing,
        direction: StrumDirection,
        choke: &ChokeConfig,
    ) -> Result<StrumSequencePlan, StrummerError> {
        self.tuning.validate()?;
        let spread = self.timing.clamped_spread_ticks()?;
        self.velocity.validate()?;
        if let Some(choke_tick) = choke.choke_tick
            && choke_tick < start_tick
        {
            return Err(StrummerError::InvalidChokeTick {
                choke_tick,
                strum_start_tick: start_tick,
            });
        }
        let active_notes = voicing.active_string_notes(&self.tuning)?;
        let ordered_notes = order_strings_for_direction(&active_notes, direction);
        let is_mute_chuck = matches!(direction, StrumDirection::MuteChuck { .. });
        let base_duration = if is_mute_chuck {
            u64::from(self.timing.mute_chuck_duration_ticks)
        } else {
            u64::from(self.timing.note_duration_ticks)
        };
        let mut prng = SplitMix64::new(self.timing.seed ^ start_tick.rotate_left(17));
        let mut events = Vec::with_capacity(ordered_notes.len() * 2);
        let mut active_strings_by_pitch: BTreeMap<u8, BTreeSet<usize>> = BTreeMap::new();
        let total = ordered_notes.len();
        for (step_idx, note) in ordered_notes.iter().enumerate() {
            let curve_offset = curve_offset_ticks(step_idx, total, spread, self.timing.curve);
            let jitter_delta = if self.timing.jitter_max_ticks == 0 {
                0_i64
            } else {
                i64::from(prng.next_signed_offset(self.timing.jitter_max_ticks))
            };
            let raw_on = (start_tick as i128) + i128::from(curve_offset) + i128::from(jitter_delta);
            let note_on_tick = if raw_on < i128::from(start_tick) {
                start_tick
            } else {
                raw_on as u64
            };
            let natural_off = note_on_tick.saturating_add(base_duration);
            let note_off_tick = match choke.choke_tick {
                Some(limit_tick) => {
                    if limit_tick <= note_on_tick {
                        note_on_tick
                    } else {
                        natural_off.min(limit_tick)
                    }
                }
                None => natural_off,
            };
            let vel = self.velocity.compute_step_velocity(
                step_idx,
                total,
                note.is_accent,
                is_mute_chuck,
            )?;
            events.push(StrumMidiEvent {
                tick: note_on_tick,
                kind: MidiEventKind::NoteOn,
                string_index: note.string_index,
                pitch: note.midi_pitch,
                velocity: vel,
            });
            events.push(StrumMidiEvent {
                tick: note_off_tick,
                kind: MidiEventKind::NoteOff,
                string_index: note.string_index,
                pitch: note.midi_pitch,
                velocity: 0,
            });
            active_strings_by_pitch
                .entry(note.midi_pitch)
                .or_default()
                .insert(note.string_index);
        }
        sort_midi_events(&mut events);
        let digest_fnv1a64 = compute_events_fnv1a64(&events);
        Ok(StrumSequencePlan {
            events,
            ordered_notes,
            effective_spread_ticks: spread,
            digest_fnv1a64,
            active_strings_by_pitch,
        })
    }

    pub fn render_strum_pattern(
        &self,
        strokes: &[StrumStrokeRequest],
        all_strings_off_between_strokes: bool,
    ) -> Result<StrumSequencePlan, StrummerError> {
        if strokes.is_empty() {
            return Err(StrummerError::EmptyStrokePattern);
        }
        self.tuning.validate()?;
        let spread = self.timing.clamped_spread_ticks()?;
        self.velocity.validate()?;
        for pair in strokes.windows(2) {
            if pair[1].start_tick < pair[0].start_tick {
                return Err(StrummerError::NonMonotonicStrokeStart {
                    previous_tick: pair[0].start_tick,
                    current_tick: pair[1].start_tick,
                });
            }
        }
        let mut all_events = Vec::new();
        let mut all_ordered_notes = Vec::new();
        let mut active_strings_by_pitch: BTreeMap<u8, BTreeSet<usize>> = BTreeMap::new();
        for (idx, stroke) in strokes.iter().enumerate() {
            let next_start = strokes.get(idx + 1).map(|next| next.start_tick);
            let mut effective_choke = stroke.choke;
            if (all_strings_off_between_strokes || stroke.choke.all_strings_off_on_next_strum)
                && let Some(next_tick) = next_start
            {
                effective_choke.choke_tick = match effective_choke.choke_tick {
                    Some(existing) => Some(existing.min(next_tick)),
                    None => Some(next_tick),
                };
            }
            let plan = self.render_single_strum(
                stroke.start_tick,
                &stroke.voicing,
                stroke.direction,
                &effective_choke,
            )?;
            all_events.extend(plan.events);
            all_ordered_notes.extend(plan.ordered_notes);
            for (pitch, strings) in plan.active_strings_by_pitch {
                active_strings_by_pitch
                    .entry(pitch)
                    .or_default()
                    .extend(strings);
            }
        }
        sort_midi_events(&mut all_events);
        let digest_fnv1a64 = compute_events_fnv1a64(&all_events);
        Ok(StrumSequencePlan {
            events: all_events,
            ordered_notes: all_ordered_notes,
            effective_spread_ticks: spread,
            digest_fnv1a64,
            active_strings_by_pitch,
        })
    }
}

pub fn ticks_to_ms_x1000(ticks: u32, tempo_bpm_x100: u32) -> Result<u64, StrummerError> {
    if !(MIN_TEMPO_BPM_X100..=MAX_TEMPO_BPM_X100).contains(&tempo_bpm_x100) {
        return Err(StrummerError::InvalidTempoBpm {
            bpm_x100: tempo_bpm_x100,
        });
    }
    let numerator = u128::from(ticks) * 6_000_000_000_u128;
    let denominator = u128::from(PPQ) * u128::from(tempo_bpm_x100);
    let rounded = (numerator + denominator / 2) / denominator;
    Ok(rounded as u64)
}

pub fn ticks_to_ms_rounded(ticks: u32, tempo_bpm_x100: u32) -> Result<u32, StrummerError> {
    let us = ticks_to_ms_x1000(ticks, tempo_bpm_x100)?;
    Ok(((us + 500) / 1_000) as u32)
}

pub fn ms_to_ticks_rounded(ms: u32, tempo_bpm_x100: u32) -> Result<u32, StrummerError> {
    if !(MIN_TEMPO_BPM_X100..=MAX_TEMPO_BPM_X100).contains(&tempo_bpm_x100) {
        return Err(StrummerError::InvalidTempoBpm {
            bpm_x100: tempo_bpm_x100,
        });
    }
    let numerator = u128::from(ms) * u128::from(PPQ) * u128::from(tempo_bpm_x100);
    let denominator = 6_000_000_u128;
    let rounded = (numerator + denominator / 2) / denominator;
    Ok(rounded as u32)
}

pub fn order_strings_for_direction(
    notes: &[ActiveStringNote],
    direction: StrumDirection,
) -> Vec<ActiveStringNote> {
    let mut sorted = notes.to_vec();
    sorted.sort_by_key(|item| item.string_index);
    match direction {
        StrumDirection::Downstroke => sorted,
        StrumDirection::Upstroke => {
            sorted.reverse();
            sorted
        }
        StrumDirection::Alternate {
            stroke_index,
            start_with_downstroke,
        } => {
            let is_down = if stroke_index.is_multiple_of(2) {
                start_with_downstroke
            } else {
                !start_with_downstroke
            };
            if !is_down {
                sorted.reverse();
            }
            sorted
        }
        StrumDirection::MuteChuck { downstroke } => {
            if !downstroke {
                sorted.reverse();
            }
            sorted
        }
        StrumDirection::FingerstyleOutsideIn => {
            let mut result = Vec::with_capacity(sorted.len());
            let mut left = 0usize;
            let mut right = sorted.len();
            while left < right {
                result.push(sorted[left]);
                left += 1;
                if left < right {
                    right -= 1;
                    result.push(sorted[right]);
                }
            }
            result
        }
        StrumDirection::FingerstyleInsideOut => {
            let len = sorted.len();
            if len <= 1 {
                return sorted;
            }
            let mut result = Vec::with_capacity(len);
            let mid_left = (len - 1) / 2;
            let mut left_cursor = Some(mid_left);
            let mut right_cursor = mid_left + 1;
            let mut take_left = true;
            while result.len() < len {
                if take_left {
                    if let Some(idx) = left_cursor {
                        result.push(sorted[idx]);
                        left_cursor = idx.checked_sub(1);
                    } else if right_cursor < len {
                        result.push(sorted[right_cursor]);
                        right_cursor += 1;
                    }
                } else if right_cursor < len {
                    result.push(sorted[right_cursor]);
                    right_cursor += 1;
                } else if let Some(idx) = left_cursor {
                    result.push(sorted[idx]);
                    left_cursor = idx.checked_sub(1);
                }
                take_left = !take_left;
            }
            result
        }
    }
}

pub fn curve_offset_ticks(
    step_index: usize,
    total_notes: usize,
    total_spread_ticks: u32,
    curve: TimingCurve,
) -> u32 {
    if total_notes <= 1 || step_index == 0 || total_spread_ticks == 0 {
        return 0;
    }
    let last_step = total_notes - 1;
    let clamped_step = step_index.min(last_step);
    if clamped_step == last_step {
        return total_spread_ticks;
    }
    let k = clamped_step as u128;
    let n = last_step as u128;
    let spread = u128::from(total_spread_ticks);
    match curve {
        TimingCurve::Linear => ((spread * k + n / 2) / n) as u32,
        TimingCurve::Accelerando => {
            let inv = n - k;
            let num = spread * (n * n - inv * inv);
            let den = n * n;
            ((num + den / 2) / den) as u32
        }
        TimingCurve::Decelerando => {
            let num = spread * k * k;
            let den = n * n;
            ((num + den / 2) / den) as u32
        }
        TimingCurve::Swing { ratio_bps } => {
            let long_weight = u128::from(ratio_bps);
            let short_weight = 10_000_u128.saturating_sub(long_weight);
            let mut total_weight = 0_u128;
            let mut prefix_weight = 0_u128;
            for seg in 0..last_step {
                let weight = if seg % 2 == 0 {
                    long_weight
                } else {
                    short_weight
                };
                total_weight += weight;
                if seg < clamped_step {
                    prefix_weight += weight;
                }
            }
            if total_weight == 0 {
                0
            } else {
                ((spread * prefix_weight + total_weight / 2) / total_weight) as u32
            }
        }
    }
}

pub fn sort_midi_events(events: &mut [StrumMidiEvent]) {
    events.sort_by_key(StrumMidiEvent::sort_key);
}

pub fn compute_events_fnv1a64(events: &[StrumMidiEvent]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for event in events {
        hash = fnv1a_update_bytes(hash, &event.tick.to_le_bytes());
        let kind_byte = match event.kind {
            MidiEventKind::NoteOff => 0_u8,
            MidiEventKind::NoteOn => 1_u8,
        };
        hash = fnv1a_update_bytes(hash, &[kind_byte]);
        hash = fnv1a_update_bytes(hash, &(event.string_index as u64).to_le_bytes());
        hash = fnv1a_update_bytes(hash, &[event.pitch, event.velocity]);
    }
    hash
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_signed_offset(&mut self, max_abs: u32) -> i32 {
        if max_abs == 0 {
            return 0;
        }
        let span = u64::from(max_abs) * 2 + 1;
        let sample = self.next_u64() % span;
        (sample as i64 - i64::from(max_abs)) as i32
    }
}

#[cfg(test)]
mod tests;
