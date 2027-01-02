use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TremoloSlashCount {
    One = 1,
    Two = 2,
    Three = 3,
    Four = 4,
}

impl TremoloSlashCount {
    pub fn from_count(count: u8) -> Result<Self, TremoloSpecError> {
        match count {
            1 => Ok(Self::One),
            2 => Ok(Self::Two),
            3 => Ok(Self::Three),
            4 => Ok(Self::Four),
            other => Err(TremoloSpecError::InvalidSlashCount(other)),
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn note_denominator(self) -> u16 {
        match self {
            Self::One => 8,
            Self::Two => 16,
            Self::Three => 32,
            Self::Four => 64,
        }
    }

    pub fn divisor_per_quarter(self) -> u32 {
        match self {
            Self::One => 2,
            Self::Two => 4,
            Self::Three => 8,
            Self::Four => 16,
        }
    }

    pub fn subdivision_ticks(self, ppq: u32) -> Result<u64, TremoloSpecError> {
        if ppq == 0 {
            return Err(TremoloSpecError::InvalidPpq(ppq));
        }
        let divisor = self.divisor_per_quarter();
        if ppq % divisor != 0 {
            return Err(TremoloSpecError::PpqNotDivisible {
                ppq,
                slash_count: self.as_u8(),
                divisor,
            });
        }
        Ok(u64::from(ppq / divisor))
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::One => "一斜杠八分震音",
            Self::Two => "二斜杠十六分震音",
            Self::Three => "三斜杠三十二分震音",
            Self::Four => "四斜杠六十四分震音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TremoloKind {
    SingleNote,
    TwoNoteAlternate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TremoloMeteringMode {
    Measured,
    Unmeasured,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TremoloGlyphKind {
    ThreeSlashFree,
    FourSlashFree,
    ZStemBuzzRoll,
}

impl TremoloGlyphKind {
    pub fn symbol_name(self) -> &'static str {
        match self {
            Self::ThreeSlashFree => "tremolo_3_unmeasured",
            Self::FourSlashFree => "tremolo_4_unmeasured",
            Self::ZStemBuzzRoll => "tremolo_z_buzz_roll",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmeasuredTremoloMarker {
    pub glyph: TremoloGlyphKind,
    pub playback_rate_hz: Option<u32>,
    pub show_unmeasured_tag: bool,
}

impl UnmeasuredTremoloMarker {
    pub fn validate(&self) -> Result<(), TremoloSpecError> {
        if let Some(hz) = self.playback_rate_hz
            && (hz == 0 || hz > 60)
        {
            return Err(TremoloSpecError::InvalidPlaybackRateHz(hz));
        }
        Ok(())
    }

    pub fn tag_text(&self) -> Option<String> {
        if !self.show_unmeasured_tag {
            return None;
        }
        match self.playback_rate_hz {
            Some(hz) => Some(format!("未计量震音（{} Hz）", hz)),
            None => Some(String::from("未计量震音")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TremoloEventInput {
    pub event_id: String,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub kind: TremoloKind,
    pub slash_count: TremoloSlashCount,
    pub metering: TremoloMeteringMode,
    pub primary_pitches: Vec<u8>,
    pub secondary_pitches: Vec<u8>,
    pub unmeasured_marker: Option<UnmeasuredTremoloMarker>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TremoloStroke {
    pub index: u32,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitches: Vec<u8>,
    pub is_secondary: bool,
    pub is_unmeasured: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TremoloExpansionResult {
    pub event_id: String,
    pub kind: TremoloKind,
    pub metering: TremoloMeteringMode,
    pub slash_count: TremoloSlashCount,
    pub unit_ticks: u64,
    pub total_duration_ticks: u64,
    pub stroke_count: u32,
    pub strokes: Vec<TremoloStroke>,
    pub marker: Option<UnmeasuredTremoloMarker>,
    pub unmeasured_tag_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TremoloSpecError {
    InvalidSlashCount(u8),
    InvalidPpq(u32),
    PpqNotDivisible {
        ppq: u32,
        slash_count: u8,
        divisor: u32,
    },
    EmptyEventId,
    DuplicateEventId(String),
    ZeroDuration(String),
    EmptyPrimaryPitches(String),
    EmptySecondaryPitches(String),
    UnexpectedSecondaryPitches(String),
    PitchOutOfRange {
        event_id: String,
        pitch: u8,
    },
    DurationTooShort {
        event_id: String,
        duration_ticks: u64,
        unit_ticks: u64,
    },
    DurationNotAligned {
        event_id: String,
        duration_ticks: u64,
        unit_ticks: u64,
    },
    ExcessExistingBeams {
        existing_beams: u8,
        target_slashes: u8,
    },
    MissingUnmeasuredMarker(String),
    UnexpectedUnmeasuredMarker(String),
    InvalidPlaybackRateHz(u32),
    UnmeasuredSlashTooLow {
        event_id: String,
        slash_count: u8,
    },
}

impl fmt::Display for TremoloSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSlashCount(c) => {
                write!(f, "非法震音斜杠数：{}，仅支持 1/2/3/4", c)
            }
            Self::InvalidPpq(ppq) => {
                write!(f, "非法每四分音符刻度数：{}，必须大于 0", ppq)
            }
            Self::PpqNotDivisible {
                ppq,
                slash_count,
                divisor,
            } => write!(
                f,
                "每四分音符刻度数 {} 无法被 {} 斜杠细分因子 {} 整除",
                ppq, slash_count, divisor
            ),
            Self::EmptyEventId => write!(f, "震音事件标识不能为空"),
            Self::DuplicateEventId(id) => write!(f, "震音事件标识重复：{}", id),
            Self::ZeroDuration(id) => write!(f, "震音事件 {} 的时值必须大于 0", id),
            Self::EmptyPrimaryPitches(id) => {
                write!(f, "震音事件 {} 的主音组不能为空", id)
            }
            Self::EmptySecondaryPitches(id) => {
                write!(f, "双音震音事件 {} 的副音组不能为空", id)
            }
            Self::UnexpectedSecondaryPitches(id) => {
                write!(f, "单音震音事件 {} 不应包含副音组", id)
            }
            Self::PitchOutOfRange { event_id, pitch } => {
                write!(
                    f,
                    "震音事件 {} 包含越界 MIDI 音高：{}，合法范围为 0..=127",
                    event_id, pitch
                )
            }
            Self::DurationTooShort {
                event_id,
                duration_ticks,
                unit_ticks,
            } => write!(
                f,
                "震音事件 {} 的时值 {} 小于单次细分时长 {}",
                event_id, duration_ticks, unit_ticks
            ),
            Self::DurationNotAligned {
                event_id,
                duration_ticks,
                unit_ticks,
            } => write!(
                f,
                "计量震音事件 {} 的时值 {} 未按细分时长 {} 对齐",
                event_id, duration_ticks, unit_ticks
            ),
            Self::ExcessExistingBeams {
                existing_beams,
                target_slashes,
            } => write!(
                f,
                "既有符杠数 {} 不得大于或等于目标震音斜杠数 {}",
                existing_beams, target_slashes
            ),
            Self::MissingUnmeasuredMarker(id) => {
                write!(f, "未计量震音事件 {} 缺少未计量标记配置", id)
            }
            Self::UnexpectedUnmeasuredMarker(id) => {
                write!(f, "计量震音事件 {} 不应携带未计量标记配置", id)
            }
            Self::InvalidPlaybackRateHz(hz) => {
                write!(f, "非法未计量震音回放速率：{} Hz，合法范围为 1..=60 Hz", hz)
            }
            Self::UnmeasuredSlashTooLow {
                event_id,
                slash_count,
            } => write!(
                f,
                "未计量震音事件 {} 的斜杠数 {} 过低，至少需要 3 条斜杠",
                event_id, slash_count
            ),
        }
    }
}

impl Error for TremoloSpecError {}

pub fn effective_additional_slashes(
    existing_beams: u8,
    target: TremoloSlashCount,
) -> Result<u8, TremoloSpecError> {
    let target_slashes = target.as_u8();
    if existing_beams >= target_slashes {
        return Err(TremoloSpecError::ExcessExistingBeams {
            existing_beams,
            target_slashes,
        });
    }
    Ok(target_slashes - existing_beams)
}

fn validate_pitches(event_id: &str, pitches: &[u8]) -> Result<(), TremoloSpecError> {
    for &pitch in pitches {
        if pitch > 127 {
            return Err(TremoloSpecError::PitchOutOfRange {
                event_id: event_id.to_string(),
                pitch,
            });
        }
    }
    Ok(())
}

pub fn expand_tremolo_event(
    input: &TremoloEventInput,
    ppq: u32,
) -> Result<TremoloExpansionResult, TremoloSpecError> {
    if input.event_id.trim().is_empty() {
        return Err(TremoloSpecError::EmptyEventId);
    }
    if input.duration_ticks == 0 {
        return Err(TremoloSpecError::ZeroDuration(input.event_id.clone()));
    }
    if input.primary_pitches.is_empty() {
        return Err(TremoloSpecError::EmptyPrimaryPitches(
            input.event_id.clone(),
        ));
    }
    validate_pitches(&input.event_id, &input.primary_pitches)?;

    match input.kind {
        TremoloKind::SingleNote => {
            if !input.secondary_pitches.is_empty() {
                return Err(TremoloSpecError::UnexpectedSecondaryPitches(
                    input.event_id.clone(),
                ));
            }
        }
        TremoloKind::TwoNoteAlternate => {
            if input.secondary_pitches.is_empty() {
                return Err(TremoloSpecError::EmptySecondaryPitches(
                    input.event_id.clone(),
                ));
            }
            validate_pitches(&input.event_id, &input.secondary_pitches)?;
        }
    }

    let unit_ticks = input.slash_count.subdivision_ticks(ppq)?;

    match input.metering {
        TremoloMeteringMode::Measured => {
            if input.unmeasured_marker.is_some() {
                return Err(TremoloSpecError::UnexpectedUnmeasuredMarker(
                    input.event_id.clone(),
                ));
            }
            if input.duration_ticks < unit_ticks {
                return Err(TremoloSpecError::DurationTooShort {
                    event_id: input.event_id.clone(),
                    duration_ticks: input.duration_ticks,
                    unit_ticks,
                });
            }
            if input.duration_ticks % unit_ticks != 0 {
                return Err(TremoloSpecError::DurationNotAligned {
                    event_id: input.event_id.clone(),
                    duration_ticks: input.duration_ticks,
                    unit_ticks,
                });
            }
            let count_u64 = input.duration_ticks / unit_ticks;
            let count =
                u32::try_from(count_u64).map_err(|_| TremoloSpecError::DurationNotAligned {
                    event_id: input.event_id.clone(),
                    duration_ticks: input.duration_ticks,
                    unit_ticks,
                })?;
            let mut strokes = Vec::with_capacity(count as usize);
            let mut cursor = input.start_tick;
            for idx in 0..count {
                let is_secondary = input.kind == TremoloKind::TwoNoteAlternate && (idx % 2 == 1);
                let pitches = if is_secondary {
                    input.secondary_pitches.clone()
                } else {
                    input.primary_pitches.clone()
                };
                strokes.push(TremoloStroke {
                    index: idx,
                    start_tick: cursor,
                    duration_ticks: unit_ticks,
                    pitches,
                    is_secondary,
                    is_unmeasured: false,
                });
                cursor = cursor.saturating_add(unit_ticks);
            }
            Ok(TremoloExpansionResult {
                event_id: input.event_id.clone(),
                kind: input.kind,
                metering: input.metering,
                slash_count: input.slash_count,
                unit_ticks,
                total_duration_ticks: input.duration_ticks,
                stroke_count: count,
                strokes,
                marker: None,
                unmeasured_tag_text: None,
            })
        }
        TremoloMeteringMode::Unmeasured => {
            if input.slash_count.as_u8() < 3 {
                return Err(TremoloSpecError::UnmeasuredSlashTooLow {
                    event_id: input.event_id.clone(),
                    slash_count: input.slash_count.as_u8(),
                });
            }
            let marker = match &input.unmeasured_marker {
                Some(m) => {
                    m.validate()?;
                    m.clone()
                }
                None => {
                    return Err(TremoloSpecError::MissingUnmeasuredMarker(
                        input.event_id.clone(),
                    ));
                }
            };
            let full_units = input.duration_ticks / unit_ticks;
            let remainder = input.duration_ticks % unit_ticks;
            let total_steps = full_units + u64::from(remainder > 0);
            let count =
                u32::try_from(total_steps).map_err(|_| TremoloSpecError::DurationNotAligned {
                    event_id: input.event_id.clone(),
                    duration_ticks: input.duration_ticks,
                    unit_ticks,
                })?;
            let mut strokes = Vec::with_capacity(count as usize);
            let mut cursor = input.start_tick;
            for idx in 0..count {
                let dur = if u64::from(idx) < full_units {
                    unit_ticks
                } else {
                    remainder
                };
                let is_secondary = input.kind == TremoloKind::TwoNoteAlternate && (idx % 2 == 1);
                let pitches = if is_secondary {
                    input.secondary_pitches.clone()
                } else {
                    input.primary_pitches.clone()
                };
                strokes.push(TremoloStroke {
                    index: idx,
                    start_tick: cursor,
                    duration_ticks: dur,
                    pitches,
                    is_secondary,
                    is_unmeasured: true,
                });
                cursor = cursor.saturating_add(dur);
            }
            let unmeasured_tag_text = marker.tag_text();
            Ok(TremoloExpansionResult {
                event_id: input.event_id.clone(),
                kind: input.kind,
                metering: input.metering,
                slash_count: input.slash_count,
                unit_ticks,
                total_duration_ticks: input.duration_ticks,
                stroke_count: count,
                strokes,
                marker: Some(marker),
                unmeasured_tag_text,
            })
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TremoloSpecRegistry {
    entries: BTreeMap<String, TremoloExpansionResult>,
    unmeasured_ids: BTreeSet<String>,
}

impl TremoloSpecRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            unmeasured_ids: BTreeSet::new(),
        }
    }

    pub fn expand_and_register(
        &mut self,
        input: &TremoloEventInput,
        ppq: u32,
    ) -> Result<&TremoloExpansionResult, TremoloSpecError> {
        if self.entries.contains_key(&input.event_id) {
            return Err(TremoloSpecError::DuplicateEventId(input.event_id.clone()));
        }
        let expanded = expand_tremolo_event(input, ppq)?;
        let id = expanded.event_id.clone();
        if expanded.metering == TremoloMeteringMode::Unmeasured {
            self.unmeasured_ids.insert(id.clone());
        }
        self.entries.insert(id.clone(), expanded);
        self.entries
            .get(&id)
            .ok_or(TremoloSpecError::DuplicateEventId(id))
    }

    pub fn get(&self, event_id: &str) -> Option<&TremoloExpansionResult> {
        self.entries.get(event_id)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn unmeasured_event_ids(&self) -> &BTreeSet<String> {
        &self.unmeasured_ids
    }

    pub fn counts_by_slash(&self) -> BTreeMap<u8, usize> {
        let mut counts = BTreeMap::new();
        for entry in self.entries.values() {
            let key = entry.slash_count.as_u8();
            *counts.entry(key).or_insert(0) += 1;
        }
        counts
    }

    pub fn total_stroke_count(&self) -> u64 {
        self.entries
            .values()
            .map(|entry| u64::from(entry.stroke_count))
            .sum()
    }
}

#[cfg(test)]
mod tests;
