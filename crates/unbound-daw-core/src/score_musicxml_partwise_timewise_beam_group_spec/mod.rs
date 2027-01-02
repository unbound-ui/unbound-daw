use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicXmlTransposeError {
    EmptyScore,
    EmptyMeasures,
    DuplicatePartId(String),
    DuplicateMeasureNumber(String),
    PartListMismatch {
        expected: usize,
        actual: usize,
    },
    PartMeasureMismatch {
        part_id: String,
        expected: usize,
        actual: usize,
    },
    MeasureNumberMismatch {
        part_id: String,
        measure_index: usize,
        expected: String,
        actual: String,
    },
    UnknownPartRef(String),
    InvalidDivisions {
        part_id: String,
        measure_number: String,
        divisions: i64,
    },
    InvalidDuration {
        part_id: String,
        measure_number: String,
        event_id: u64,
        duration: i64,
    },
    InvalidBackupOffset {
        part_id: String,
        measure_number: String,
        cursor: i64,
        backup: i64,
    },
    InvalidBeamLevel {
        level: u8,
    },
    UnclosedBeam {
        part_id: String,
        measure_number: String,
        voice: u32,
        staff: u8,
        level: u8,
    },
    UnstartedBeam {
        part_id: String,
        measure_number: String,
        voice: u32,
        staff: u8,
        level: u8,
    },
    InvalidBeamTransition {
        part_id: String,
        measure_number: String,
        voice: u32,
        staff: u8,
        level: u8,
        detail: String,
    },
    InvalidTimeSignature {
        beats: u32,
        beat_type: u32,
    },
    MeasureDurationOverflow {
        part_id: String,
        measure_number: String,
    },
    MissingDivisions {
        part_id: String,
        measure_number: String,
    },
}

impl fmt::Display for MusicXmlTransposeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyScore => write!(f, "乐谱不包含任何声部，无法执行转置或校验"),
            Self::EmptyMeasures => write!(f, "乐谱不包含任何小节，无法执行转置或校验"),
            Self::DuplicatePartId(id) => write!(f, "检测到重复的声部标识: {}", id),
            Self::DuplicateMeasureNumber(num) => write!(f, "检测到重复的小节编号: {}", num),
            Self::PartListMismatch { expected, actual } => {
                write!(
                    f,
                    "声部定义数量({})与声部数据数量({})不一致",
                    expected, actual
                )
            }
            Self::PartMeasureMismatch {
                part_id,
                expected,
                actual,
            } => write!(
                f,
                "声部 {} 的小节数量({})与基准数量({})不一致",
                part_id, actual, expected
            ),
            Self::MeasureNumberMismatch {
                part_id,
                measure_index,
                expected,
                actual,
            } => write!(
                f,
                "声部 {} 第 {} 小节编号({})与基准编号({})不一致",
                part_id, measure_index, actual, expected
            ),
            Self::UnknownPartRef(id) => write!(f, "引用了未定义的声部标识: {}", id),
            Self::InvalidDivisions {
                part_id,
                measure_number,
                divisions,
            } => write!(
                f,
                "声部 {} 小节 {} 的分拍精度无效: {}，必须大于零",
                part_id, measure_number, divisions
            ),
            Self::InvalidDuration {
                part_id,
                measure_number,
                event_id,
                duration,
            } => write!(
                f,
                "声部 {} 小节 {} 事件 {} 的时值无效: {}",
                part_id, measure_number, event_id, duration
            ),
            Self::InvalidBackupOffset {
                part_id,
                measure_number,
                cursor,
                backup,
            } => write!(
                f,
                "声部 {} 小节 {} 回退时值({})超过当前游标({})",
                part_id, measure_number, backup, cursor
            ),
            Self::InvalidBeamLevel { level } => {
                write!(f, "符尾层级无效: {}，合法范围为 1 至 8", level)
            }
            Self::UnclosedBeam {
                part_id,
                measure_number,
                voice,
                staff,
                level,
            } => write!(
                f,
                "声部 {} 小节 {} 声道 {} 谱表 {} 层级 {} 存在未闭合的符尾",
                part_id, measure_number, voice, staff, level
            ),
            Self::UnstartedBeam {
                part_id,
                measure_number,
                voice,
                staff,
                level,
            } => write!(
                f,
                "声部 {} 小节 {} 声道 {} 谱表 {} 层级 {} 出现未开始的符尾",
                part_id, measure_number, voice, staff, level
            ),
            Self::InvalidBeamTransition {
                part_id,
                measure_number,
                voice,
                staff,
                level,
                detail,
            } => write!(
                f,
                "声部 {} 小节 {} 声道 {} 谱表 {} 层级 {} 符尾状态转移非法: {}",
                part_id, measure_number, voice, staff, level, detail
            ),
            Self::InvalidTimeSignature { beats, beat_type } => {
                write!(
                    f,
                    "拍号无效: {}/{}，分子需大于零且分母需为 2 的幂(1 至 64)",
                    beats, beat_type
                )
            }
            Self::MeasureDurationOverflow {
                part_id,
                measure_number,
            } => write!(
                f,
                "声部 {} 小节 {} 时值计算发生整数溢出",
                part_id, measure_number
            ),
            Self::MissingDivisions {
                part_id,
                measure_number,
            } => write!(
                f,
                "声部 {} 小节 {} 缺少有效的分拍精度定义",
                part_id, measure_number
            ),
        }
    }
}

impl Error for MusicXmlTransposeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeamKind {
    Begin,
    Continue,
    End,
    ForwardHook,
    BackwardHook,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BeamTag {
    pub level: u8,
    pub kind: BeamKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceEventKind {
    Note { pitch_midi: u8, is_chord: bool },
    Rest,
    Backup,
    Forward,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreEvent {
    pub id: u64,
    pub kind: VoiceEventKind,
    pub duration: i64,
    pub voice: u32,
    pub staff: u8,
    pub beams: Vec<BeamTag>,
    pub is_grace: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub beats: u32,
    pub beat_type: u32,
}

impl TimeSignature {
    pub fn validate(&self) -> Result<(), MusicXmlTransposeError> {
        let valid_type =
            self.beat_type >= 1 && self.beat_type <= 64 && self.beat_type.is_power_of_two();
        if self.beats == 0 || !valid_type {
            return Err(MusicXmlTransposeError::InvalidTimeSignature {
                beats: self.beats,
                beat_type: self.beat_type,
            });
        }
        Ok(())
    }

    pub fn measure_duration_ticks(&self, divisions: i64) -> Result<i64, MusicXmlTransposeError> {
        self.validate()?;
        if divisions <= 0 {
            return Err(MusicXmlTransposeError::InvalidDivisions {
                part_id: String::from(""),
                measure_number: String::from(""),
                divisions,
            });
        }
        let whole_ticks = divisions.checked_mul(4).ok_or_else(|| {
            MusicXmlTransposeError::MeasureDurationOverflow {
                part_id: String::from(""),
                measure_number: String::from(""),
            }
        })?;
        let unit_ticks = whole_ticks / i64::from(self.beat_type);
        unit_ticks
            .checked_mul(i64::from(self.beats))
            .ok_or_else(|| MusicXmlTransposeError::MeasureDurationOverflow {
                part_id: String::from(""),
                measure_number: String::from(""),
            })
    }

    pub fn beam_group_ticks(&self, divisions: i64) -> Result<i64, MusicXmlTransposeError> {
        self.validate()?;
        if divisions <= 0 {
            return Err(MusicXmlTransposeError::InvalidDivisions {
                part_id: String::from(""),
                measure_number: String::from(""),
                divisions,
            });
        }
        let whole_ticks = divisions.checked_mul(4).ok_or_else(|| {
            MusicXmlTransposeError::MeasureDurationOverflow {
                part_id: String::from(""),
                measure_number: String::from(""),
            }
        })?;
        let beat_unit_ticks = whole_ticks / i64::from(self.beat_type);
        let is_compound = self.beats >= 6 && self.beats % 3 == 0 && self.beat_type == 8;
        if is_compound {
            beat_unit_ticks.checked_mul(3).ok_or_else(|| {
                MusicXmlTransposeError::MeasureDurationOverflow {
                    part_id: String::from(""),
                    measure_number: String::from(""),
                }
            })
        } else {
            Ok(beat_unit_ticks)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeasureAttributes {
    pub divisions: i64,
    pub time_signature: TimeSignature,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartwiseMeasure {
    pub number: String,
    pub attributes: Option<MeasureAttributes>,
    pub events: Vec<ScoreEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartwisePart {
    pub id: String,
    pub measures: Vec<PartwiseMeasure>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScorePartwise {
    pub title: String,
    pub parts: Vec<PartInfo>,
    pub part_data: Vec<PartwisePart>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimewisePartCell {
    pub part_id: String,
    pub attributes: Option<MeasureAttributes>,
    pub events: Vec<ScoreEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimewiseMeasure {
    pub number: String,
    pub parts: Vec<TimewisePartCell>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreTimewise {
    pub title: String,
    pub parts: Vec<PartInfo>,
    pub measures: Vec<TimewiseMeasure>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlignedEvent {
    pub id: u64,
    pub kind: VoiceEventKind,
    pub start_tick: i64,
    pub duration: i64,
    pub voice: u32,
    pub staff: u8,
    pub beams: Vec<BeamTag>,
    pub is_grace: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceAlignmentReport {
    pub voice: u32,
    pub max_end_tick: i64,
    pub event_count: usize,
    pub note_count: usize,
    pub rest_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureAlignment {
    pub part_id: String,
    pub measure_number: String,
    pub divisions: i64,
    pub expected_measure_ticks: Option<i64>,
    pub events: Vec<AlignedEvent>,
    pub voice_reports: BTreeMap<u32, VoiceAlignmentReport>,
    pub total_ticks: i64,
    pub final_cursor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamGroup {
    pub voice: u32,
    pub staff: u8,
    pub level: u8,
    pub event_ids: Vec<u64>,
    pub start_tick: i64,
    pub end_tick: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamValidationSummary {
    pub groups: Vec<BeamGroup>,
    pub hook_count: usize,
    pub max_level_used: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreConsistencyReport {
    pub part_count: usize,
    pub measure_count: usize,
    pub total_events: usize,
    pub total_beam_groups: usize,
    pub total_hooks: usize,
    pub total_backups: usize,
    pub total_forwards: usize,
}

fn validate_part_infos(parts: &[PartInfo]) -> Result<BTreeSet<String>, MusicXmlTransposeError> {
    if parts.is_empty() {
        return Err(MusicXmlTransposeError::EmptyScore);
    }
    let mut seen = BTreeSet::new();
    for info in parts {
        if !seen.insert(info.id.clone()) {
            return Err(MusicXmlTransposeError::DuplicatePartId(info.id.clone()));
        }
    }
    Ok(seen)
}

pub fn partwise_to_timewise(
    score: &ScorePartwise,
) -> Result<ScoreTimewise, MusicXmlTransposeError> {
    let defined_parts = validate_part_infos(&score.parts)?;
    if score.part_data.len() != score.parts.len() {
        return Err(MusicXmlTransposeError::PartListMismatch {
            expected: score.parts.len(),
            actual: score.part_data.len(),
        });
    }

    let mut data_by_part: BTreeMap<&str, &PartwisePart> = BTreeMap::new();
    for part in &score.part_data {
        if !defined_parts.contains(&part.id) {
            return Err(MusicXmlTransposeError::UnknownPartRef(part.id.clone()));
        }
        if data_by_part.insert(part.id.as_str(), part).is_some() {
            return Err(MusicXmlTransposeError::DuplicatePartId(part.id.clone()));
        }
    }

    let first_part = data_by_part
        .get(score.parts[0].id.as_str())
        .ok_or_else(|| MusicXmlTransposeError::UnknownPartRef(score.parts[0].id.clone()))?;
    if first_part.measures.is_empty() {
        return Err(MusicXmlTransposeError::EmptyMeasures);
    }

    let measure_count = first_part.measures.len();
    let mut measure_numbers = Vec::with_capacity(measure_count);
    let mut seen_numbers = BTreeSet::new();
    for measure in &first_part.measures {
        if !seen_numbers.insert(measure.number.clone()) {
            return Err(MusicXmlTransposeError::DuplicateMeasureNumber(
                measure.number.clone(),
            ));
        }
        measure_numbers.push(measure.number.clone());
    }

    for info in &score.parts {
        let part = data_by_part
            .get(info.id.as_str())
            .ok_or_else(|| MusicXmlTransposeError::UnknownPartRef(info.id.clone()))?;
        if part.measures.len() != measure_count {
            return Err(MusicXmlTransposeError::PartMeasureMismatch {
                part_id: info.id.clone(),
                expected: measure_count,
                actual: part.measures.len(),
            });
        }
        for (idx, expected_num) in measure_numbers.iter().enumerate() {
            let actual_num = &part.measures[idx].number;
            if actual_num != expected_num {
                return Err(MusicXmlTransposeError::MeasureNumberMismatch {
                    part_id: info.id.clone(),
                    measure_index: idx,
                    expected: expected_num.clone(),
                    actual: actual_num.clone(),
                });
            }
        }
    }

    let mut measures = Vec::with_capacity(measure_count);
    for (idx, number) in measure_numbers.into_iter().enumerate() {
        let mut cells = Vec::with_capacity(score.parts.len());
        for info in &score.parts {
            let part = data_by_part
                .get(info.id.as_str())
                .ok_or_else(|| MusicXmlTransposeError::UnknownPartRef(info.id.clone()))?;
            let src_measure = &part.measures[idx];
            cells.push(TimewisePartCell {
                part_id: info.id.clone(),
                attributes: src_measure.attributes,
                events: src_measure.events.clone(),
            });
        }
        measures.push(TimewiseMeasure {
            number,
            parts: cells,
        });
    }

    Ok(ScoreTimewise {
        title: score.title.clone(),
        parts: score.parts.clone(),
        measures,
    })
}

pub fn timewise_to_partwise(
    score: &ScoreTimewise,
) -> Result<ScorePartwise, MusicXmlTransposeError> {
    let defined_parts = validate_part_infos(&score.parts)?;
    if score.measures.is_empty() {
        return Err(MusicXmlTransposeError::EmptyMeasures);
    }

    let mut seen_numbers = BTreeSet::new();
    let mut part_buffers: BTreeMap<&str, Vec<PartwiseMeasure>> = BTreeMap::new();
    for info in &score.parts {
        part_buffers.insert(info.id.as_str(), Vec::with_capacity(score.measures.len()));
    }

    for measure in &score.measures {
        if !seen_numbers.insert(measure.number.clone()) {
            return Err(MusicXmlTransposeError::DuplicateMeasureNumber(
                measure.number.clone(),
            ));
        }
        if measure.parts.len() != score.parts.len() {
            return Err(MusicXmlTransposeError::PartListMismatch {
                expected: score.parts.len(),
                actual: measure.parts.len(),
            });
        }
        let mut seen_in_measure = BTreeSet::new();
        for cell in &measure.parts {
            if !defined_parts.contains(&cell.part_id) {
                return Err(MusicXmlTransposeError::UnknownPartRef(cell.part_id.clone()));
            }
            if !seen_in_measure.insert(cell.part_id.as_str()) {
                return Err(MusicXmlTransposeError::DuplicatePartId(
                    cell.part_id.clone(),
                ));
            }
            let buf = part_buffers
                .get_mut(cell.part_id.as_str())
                .ok_or_else(|| MusicXmlTransposeError::UnknownPartRef(cell.part_id.clone()))?;
            buf.push(PartwiseMeasure {
                number: measure.number.clone(),
                attributes: cell.attributes,
                events: cell.events.clone(),
            });
        }
    }

    let mut part_data = Vec::with_capacity(score.parts.len());
    for info in &score.parts {
        let measures = part_buffers
            .remove(info.id.as_str())
            .ok_or_else(|| MusicXmlTransposeError::UnknownPartRef(info.id.clone()))?;
        part_data.push(PartwisePart {
            id: info.id.clone(),
            measures,
        });
    }

    Ok(ScorePartwise {
        title: score.title.clone(),
        parts: score.parts.clone(),
        part_data,
    })
}

pub fn align_measure_events(
    part_id: &str,
    measure_number: &str,
    divisions: i64,
    time_signature: Option<TimeSignature>,
    events: &[ScoreEvent],
) -> Result<MeasureAlignment, MusicXmlTransposeError> {
    if divisions <= 0 {
        return Err(MusicXmlTransposeError::InvalidDivisions {
            part_id: part_id.to_string(),
            measure_number: measure_number.to_string(),
            divisions,
        });
    }

    let expected_measure_ticks = match time_signature {
        Some(ts) => {
            ts.validate()?;
            Some(ts.measure_duration_ticks(divisions).map_err(|_| {
                MusicXmlTransposeError::MeasureDurationOverflow {
                    part_id: part_id.to_string(),
                    measure_number: measure_number.to_string(),
                }
            })?)
        }
        None => None,
    };

    let mut cursor: i64 = 0;
    let mut last_non_chord_start: i64 = 0;
    let mut total_ticks: i64 = 0;
    let mut aligned = Vec::with_capacity(events.len());
    let mut voice_reports: BTreeMap<u32, VoiceAlignmentReport> = BTreeMap::new();

    for ev in events {
        match ev.kind {
            VoiceEventKind::Backup => {
                if ev.duration < 0 {
                    return Err(MusicXmlTransposeError::InvalidDuration {
                        part_id: part_id.to_string(),
                        measure_number: measure_number.to_string(),
                        event_id: ev.id,
                        duration: ev.duration,
                    });
                }
                let next_cursor = cursor.checked_sub(ev.duration).ok_or_else(|| {
                    MusicXmlTransposeError::InvalidBackupOffset {
                        part_id: part_id.to_string(),
                        measure_number: measure_number.to_string(),
                        cursor,
                        backup: ev.duration,
                    }
                })?;
                if next_cursor < 0 {
                    return Err(MusicXmlTransposeError::InvalidBackupOffset {
                        part_id: part_id.to_string(),
                        measure_number: measure_number.to_string(),
                        cursor,
                        backup: ev.duration,
                    });
                }
                aligned.push(AlignedEvent {
                    id: ev.id,
                    kind: ev.kind,
                    start_tick: cursor,
                    duration: ev.duration,
                    voice: ev.voice,
                    staff: ev.staff,
                    beams: ev.beams.clone(),
                    is_grace: ev.is_grace,
                });
                cursor = next_cursor;
                last_non_chord_start = cursor;
            }
            VoiceEventKind::Forward => {
                if ev.duration < 0 {
                    return Err(MusicXmlTransposeError::InvalidDuration {
                        part_id: part_id.to_string(),
                        measure_number: measure_number.to_string(),
                        event_id: ev.id,
                        duration: ev.duration,
                    });
                }
                let next_cursor = cursor.checked_add(ev.duration).ok_or_else(|| {
                    MusicXmlTransposeError::MeasureDurationOverflow {
                        part_id: part_id.to_string(),
                        measure_number: measure_number.to_string(),
                    }
                })?;
                aligned.push(AlignedEvent {
                    id: ev.id,
                    kind: ev.kind,
                    start_tick: cursor,
                    duration: ev.duration,
                    voice: ev.voice,
                    staff: ev.staff,
                    beams: ev.beams.clone(),
                    is_grace: ev.is_grace,
                });
                let report =
                    voice_reports
                        .entry(ev.voice)
                        .or_insert_with(|| VoiceAlignmentReport {
                            voice: ev.voice,
                            max_end_tick: 0,
                            event_count: 0,
                            note_count: 0,
                            rest_count: 0,
                        });
                report.event_count += 1;
                if next_cursor > report.max_end_tick {
                    report.max_end_tick = next_cursor;
                }
                if next_cursor > total_ticks {
                    total_ticks = next_cursor;
                }
                cursor = next_cursor;
                last_non_chord_start = cursor;
            }
            VoiceEventKind::Note { is_chord, .. } => {
                if ev.duration < 0 || (!ev.is_grace && !is_chord && ev.duration == 0) {
                    return Err(MusicXmlTransposeError::InvalidDuration {
                        part_id: part_id.to_string(),
                        measure_number: measure_number.to_string(),
                        event_id: ev.id,
                        duration: ev.duration,
                    });
                }
                let start_tick = if is_chord {
                    last_non_chord_start
                } else {
                    cursor
                };
                let advance = if is_chord || ev.is_grace {
                    0
                } else {
                    ev.duration
                };
                let end_tick = start_tick.checked_add(advance).ok_or_else(|| {
                    MusicXmlTransposeError::MeasureDurationOverflow {
                        part_id: part_id.to_string(),
                        measure_number: measure_number.to_string(),
                    }
                })?;
                aligned.push(AlignedEvent {
                    id: ev.id,
                    kind: ev.kind,
                    start_tick,
                    duration: ev.duration,
                    voice: ev.voice,
                    staff: ev.staff,
                    beams: ev.beams.clone(),
                    is_grace: ev.is_grace,
                });
                let report =
                    voice_reports
                        .entry(ev.voice)
                        .or_insert_with(|| VoiceAlignmentReport {
                            voice: ev.voice,
                            max_end_tick: 0,
                            event_count: 0,
                            note_count: 0,
                            rest_count: 0,
                        });
                report.event_count += 1;
                report.note_count += 1;
                if end_tick > report.max_end_tick {
                    report.max_end_tick = end_tick;
                }
                if end_tick > total_ticks {
                    total_ticks = end_tick;
                }
                if !is_chord {
                    last_non_chord_start = cursor;
                    cursor = end_tick;
                }
            }
            VoiceEventKind::Rest => {
                if ev.duration <= 0 {
                    return Err(MusicXmlTransposeError::InvalidDuration {
                        part_id: part_id.to_string(),
                        measure_number: measure_number.to_string(),
                        event_id: ev.id,
                        duration: ev.duration,
                    });
                }
                let end_tick = cursor.checked_add(ev.duration).ok_or_else(|| {
                    MusicXmlTransposeError::MeasureDurationOverflow {
                        part_id: part_id.to_string(),
                        measure_number: measure_number.to_string(),
                    }
                })?;
                aligned.push(AlignedEvent {
                    id: ev.id,
                    kind: ev.kind,
                    start_tick: cursor,
                    duration: ev.duration,
                    voice: ev.voice,
                    staff: ev.staff,
                    beams: ev.beams.clone(),
                    is_grace: ev.is_grace,
                });
                let report =
                    voice_reports
                        .entry(ev.voice)
                        .or_insert_with(|| VoiceAlignmentReport {
                            voice: ev.voice,
                            max_end_tick: 0,
                            event_count: 0,
                            note_count: 0,
                            rest_count: 0,
                        });
                report.event_count += 1;
                report.rest_count += 1;
                if end_tick > report.max_end_tick {
                    report.max_end_tick = end_tick;
                }
                if end_tick > total_ticks {
                    total_ticks = end_tick;
                }
                last_non_chord_start = cursor;
                cursor = end_tick;
            }
        }
    }

    Ok(MeasureAlignment {
        part_id: part_id.to_string(),
        measure_number: measure_number.to_string(),
        divisions,
        expected_measure_ticks,
        events: aligned,
        voice_reports,
        total_ticks,
        final_cursor: cursor,
    })
}

pub fn canonicalize_backup_sequence(
    part_id: &str,
    measure_number: &str,
    divisions: i64,
    events: &[ScoreEvent],
) -> Result<Vec<ScoreEvent>, MusicXmlTransposeError> {
    let aligned = align_measure_events(part_id, measure_number, divisions, None, events)?;
    let mut by_voice: BTreeMap<u32, Vec<&AlignedEvent>> = BTreeMap::new();
    for ev in &aligned.events {
        if matches!(ev.kind, VoiceEventKind::Backup | VoiceEventKind::Forward) {
            continue;
        }
        by_voice.entry(ev.voice).or_default().push(ev);
    }

    let mut out = Vec::new();
    let mut cursor: i64 = 0;
    let mut synthetic_id: u64 = 1_000_000;

    for (voice, mut items) in by_voice {
        items.sort_by_key(|ev| {
            let chord_rank = match ev.kind {
                VoiceEventKind::Note { is_chord: true, .. } => 1u8,
                _ => 0u8,
            };
            (ev.start_tick, chord_rank, ev.id)
        });

        for item in items {
            let is_chord = matches!(item.kind, VoiceEventKind::Note { is_chord: true, .. });
            if !is_chord {
                if item.start_tick < cursor {
                    let delta = cursor - item.start_tick;
                    out.push(ScoreEvent {
                        id: synthetic_id,
                        kind: VoiceEventKind::Backup,
                        duration: delta,
                        voice,
                        staff: item.staff,
                        beams: Vec::new(),
                        is_grace: false,
                    });
                    synthetic_id += 1;
                    cursor = item.start_tick;
                } else if item.start_tick > cursor {
                    let delta = item.start_tick - cursor;
                    out.push(ScoreEvent {
                        id: synthetic_id,
                        kind: VoiceEventKind::Forward,
                        duration: delta,
                        voice,
                        staff: item.staff,
                        beams: Vec::new(),
                        is_grace: false,
                    });
                    synthetic_id += 1;
                    cursor = item.start_tick;
                }
            }
            out.push(ScoreEvent {
                id: item.id,
                kind: item.kind,
                duration: item.duration,
                voice: item.voice,
                staff: item.staff,
                beams: item.beams.clone(),
                is_grace: item.is_grace,
            });
            if !is_chord && !item.is_grace {
                cursor = cursor.checked_add(item.duration).ok_or_else(|| {
                    MusicXmlTransposeError::MeasureDurationOverflow {
                        part_id: part_id.to_string(),
                        measure_number: measure_number.to_string(),
                    }
                })?;
            }
        }
    }

    Ok(out)
}

pub fn validate_measure_beams(
    aligned: &MeasureAlignment,
) -> Result<BeamValidationSummary, MusicXmlTransposeError> {
    let mut open_beams: BTreeMap<(u32, u8, u8), BeamGroup> = BTreeMap::new();
    let mut finished_groups = Vec::new();
    let mut hook_count: usize = 0;
    let mut max_level_used: u8 = 0;

    for ev in &aligned.events {
        if ev.beams.is_empty() {
            continue;
        }
        let mut sorted_beams = ev.beams.clone();
        sorted_beams.sort_by_key(|tag| tag.level);
        for tag in sorted_beams {
            if tag.level == 0 || tag.level > 8 {
                return Err(MusicXmlTransposeError::InvalidBeamLevel { level: tag.level });
            }
            if tag.level > max_level_used {
                max_level_used = tag.level;
            }
            let key = (ev.voice, ev.staff, tag.level);
            let ev_end = ev.start_tick.saturating_add(ev.duration);
            match tag.kind {
                BeamKind::Begin => {
                    if open_beams.contains_key(&key) {
                        return Err(MusicXmlTransposeError::InvalidBeamTransition {
                            part_id: aligned.part_id.clone(),
                            measure_number: aligned.measure_number.clone(),
                            voice: ev.voice,
                            staff: ev.staff,
                            level: tag.level,
                            detail: String::from("当前层级符尾尚未闭合，无法再次开始"),
                        });
                    }
                    open_beams.insert(
                        key,
                        BeamGroup {
                            voice: ev.voice,
                            staff: ev.staff,
                            level: tag.level,
                            event_ids: vec![ev.id],
                            start_tick: ev.start_tick,
                            end_tick: ev_end,
                        },
                    );
                }
                BeamKind::Continue => {
                    let group = open_beams.get_mut(&key).ok_or_else(|| {
                        MusicXmlTransposeError::UnstartedBeam {
                            part_id: aligned.part_id.clone(),
                            measure_number: aligned.measure_number.clone(),
                            voice: ev.voice,
                            staff: ev.staff,
                            level: tag.level,
                        }
                    })?;
                    group.event_ids.push(ev.id);
                    if ev_end > group.end_tick {
                        group.end_tick = ev_end;
                    }
                }
                BeamKind::End => {
                    let mut group = open_beams.remove(&key).ok_or_else(|| {
                        MusicXmlTransposeError::UnstartedBeam {
                            part_id: aligned.part_id.clone(),
                            measure_number: aligned.measure_number.clone(),
                            voice: ev.voice,
                            staff: ev.staff,
                            level: tag.level,
                        }
                    })?;
                    group.event_ids.push(ev.id);
                    if ev_end > group.end_tick {
                        group.end_tick = ev_end;
                    }
                    finished_groups.push(group);
                }
                BeamKind::ForwardHook | BeamKind::BackwardHook => {
                    if tag.level == 1 {
                        return Err(MusicXmlTransposeError::InvalidBeamTransition {
                            part_id: aligned.part_id.clone(),
                            measure_number: aligned.measure_number.clone(),
                            voice: ev.voice,
                            staff: ev.staff,
                            level: tag.level,
                            detail: String::from("一级符尾不允许使用短钩"),
                        });
                    }
                    hook_count += 1;
                }
            }
        }
    }

    if let Some(((voice, staff, level), _)) = open_beams.into_iter().next() {
        return Err(MusicXmlTransposeError::UnclosedBeam {
            part_id: aligned.part_id.clone(),
            measure_number: aligned.measure_number.clone(),
            voice,
            staff,
            level,
        });
    }

    finished_groups.sort_by_key(|g| (g.voice, g.staff, g.level, g.start_tick));

    Ok(BeamValidationSummary {
        groups: finished_groups,
        hook_count,
        max_level_used,
    })
}

pub fn compute_auto_beam_groups(
    aligned: &MeasureAlignment,
    time_signature: TimeSignature,
) -> Result<Vec<BeamGroup>, MusicXmlTransposeError> {
    let group_ticks = time_signature.beam_group_ticks(aligned.divisions)?;
    let beamable_limit = aligned.divisions;

    let mut buckets: BTreeMap<(u32, u8), Vec<&AlignedEvent>> = BTreeMap::new();
    for ev in &aligned.events {
        if ev.is_grace {
            continue;
        }
        match ev.kind {
            VoiceEventKind::Note {
                is_chord: false, ..
            }
            | VoiceEventKind::Rest => {
                buckets.entry((ev.voice, ev.staff)).or_default().push(ev);
            }
            _ => {}
        }
    }

    let mut result = Vec::new();
    for ((voice, staff), mut items) in buckets {
        items.sort_by_key(|ev| (ev.start_tick, ev.id));
        let mut current_ids = Vec::new();
        let mut current_start: i64 = 0;
        let mut current_end: i64 = 0;
        let mut current_beat: i64 = -1;

        for ev in items {
            let is_beamable_note = matches!(
                ev.kind,
                VoiceEventKind::Note {
                    is_chord: false,
                    ..
                }
            ) && ev.duration > 0
                && ev.duration.saturating_mul(2) <= beamable_limit;

            if !is_beamable_note {
                if current_ids.len() >= 2 {
                    result.push(BeamGroup {
                        voice,
                        staff,
                        level: 1,
                        event_ids: current_ids.clone(),
                        start_tick: current_start,
                        end_tick: current_end,
                    });
                }
                current_ids.clear();
                current_beat = -1;
                continue;
            }

            let beat_index = ev.start_tick / group_ticks;
            let ev_end = ev.start_tick.saturating_add(ev.duration);
            let contiguous = !current_ids.is_empty()
                && beat_index == current_beat
                && ev.start_tick == current_end;

            if contiguous {
                current_ids.push(ev.id);
                current_end = ev_end;
            } else {
                if current_ids.len() >= 2 {
                    result.push(BeamGroup {
                        voice,
                        staff,
                        level: 1,
                        event_ids: current_ids.clone(),
                        start_tick: current_start,
                        end_tick: current_end,
                    });
                }
                current_ids.clear();
                current_ids.push(ev.id);
                current_start = ev.start_tick;
                current_end = ev_end;
                current_beat = beat_index;
            }
        }

        if current_ids.len() >= 2 {
            result.push(BeamGroup {
                voice,
                staff,
                level: 1,
                event_ids: current_ids,
                start_tick: current_start,
                end_tick: current_end,
            });
        }
    }

    Ok(result)
}

pub fn apply_beam_groups(
    events: &mut [ScoreEvent],
    groups: &[BeamGroup],
) -> Result<(), MusicXmlTransposeError> {
    let mut index_by_id: BTreeMap<u64, usize> = BTreeMap::new();
    for (idx, ev) in events.iter().enumerate() {
        index_by_id.insert(ev.id, idx);
    }

    for group in groups {
        if group.level == 0 || group.level > 8 {
            return Err(MusicXmlTransposeError::InvalidBeamLevel { level: group.level });
        }
        if group.event_ids.len() < 2 {
            continue;
        }
        let last_idx = group.event_ids.len() - 1;
        for (pos, event_id) in group.event_ids.iter().enumerate() {
            let kind = if pos == 0 {
                BeamKind::Begin
            } else if pos == last_idx {
                BeamKind::End
            } else {
                BeamKind::Continue
            };
            if let Some(&idx) = index_by_id.get(event_id) {
                events[idx].beams.retain(|tag| tag.level != group.level);
                events[idx].beams.push(BeamTag {
                    level: group.level,
                    kind,
                });
                events[idx].beams.sort_by_key(|tag| tag.level);
            }
        }
    }

    Ok(())
}

pub fn validate_partwise_score(
    score: &ScorePartwise,
) -> Result<ScoreConsistencyReport, MusicXmlTransposeError> {
    let timewise = partwise_to_timewise(score)?;
    let part_count = score.parts.len();
    let measure_count = timewise.measures.len();
    let mut total_events: usize = 0;
    let mut total_beam_groups: usize = 0;
    let mut total_hooks: usize = 0;
    let mut total_backups: usize = 0;
    let mut total_forwards: usize = 0;

    for part in &score.part_data {
        let mut active_attributes: Option<MeasureAttributes> = None;
        for measure in &part.measures {
            if let Some(attrs) = measure.attributes {
                attrs.time_signature.validate()?;
                active_attributes = Some(attrs);
            }
            let attrs =
                active_attributes.ok_or_else(|| MusicXmlTransposeError::MissingDivisions {
                    part_id: part.id.clone(),
                    measure_number: measure.number.clone(),
                })?;
            total_events += measure.events.len();
            for ev in &measure.events {
                match ev.kind {
                    VoiceEventKind::Backup => total_backups += 1,
                    VoiceEventKind::Forward => total_forwards += 1,
                    _ => {}
                }
            }
            let aligned = align_measure_events(
                &part.id,
                &measure.number,
                attrs.divisions,
                Some(attrs.time_signature),
                &measure.events,
            )?;
            let beam_summary = validate_measure_beams(&aligned)?;
            total_beam_groups += beam_summary.groups.len();
            total_hooks += beam_summary.hook_count;
        }
    }

    Ok(ScoreConsistencyReport {
        part_count,
        measure_count,
        total_events,
        total_beam_groups,
        total_hooks,
        total_backups,
        total_forwards,
    })
}

pub fn validate_timewise_score(
    score: &ScoreTimewise,
) -> Result<ScoreConsistencyReport, MusicXmlTransposeError> {
    let partwise = timewise_to_partwise(score)?;
    validate_partwise_score(&partwise)
}
