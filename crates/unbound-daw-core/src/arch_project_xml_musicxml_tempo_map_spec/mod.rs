use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BeatUnit {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

impl BeatUnit {
    pub fn from_musicxml(unit: &str) -> Result<Self, MusicXmlTempoError> {
        match unit.trim() {
            "whole" => Ok(Self::Whole),
            "half" => Ok(Self::Half),
            "quarter" => Ok(Self::Quarter),
            "eighth" => Ok(Self::Eighth),
            "16th" => Ok(Self::Sixteenth),
            "32nd" => Ok(Self::ThirtySecond),
            "64th" => Ok(Self::SixtyFourth),
            other => Err(MusicXmlTempoError::UnsupportedBeatUnit {
                unit: other.to_string(),
            }),
        }
    }

    pub fn base_quarter_multiplier(&self) -> f64 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::ThirtySecond => 0.125,
            Self::SixtyFourth => 0.0625,
        }
    }

    pub fn dotted_quarter_multiplier(&self, dots: u8) -> Result<f64, MusicXmlTempoError> {
        if dots > 4 {
            return Err(MusicXmlTempoError::InvalidBeatUnitDots { dots });
        }
        let mut factor = 1.0;
        let mut add = 0.5;
        let mut i = 0;
        while i < dots {
            factor += add;
            add *= 0.5;
            i += 1;
        }
        Ok(self.base_quarter_multiplier() * factor)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MetronomeMark {
    pub beat_unit: BeatUnit,
    pub beat_unit_dots: u8,
    pub per_minute: f64,
    pub parentheses: bool,
}

impl MetronomeMark {
    pub fn effective_quarter_bpm(&self) -> Result<f64, MusicXmlTempoError> {
        if !self.per_minute.is_finite() || self.per_minute <= 0.0 {
            return Err(MusicXmlTempoError::InvalidMetronomeTempo {
                value: self.per_minute,
            });
        }
        let mult = self
            .beat_unit
            .dotted_quarter_multiplier(self.beat_unit_dots)?;
        let q_bpm = self.per_minute * mult;
        if !q_bpm.is_finite() || q_bpm <= 0.0 {
            return Err(MusicXmlTempoError::InvalidMetronomeTempo { value: q_bpm });
        }
        Ok(q_bpm)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SoundTempoMark {
    pub tempo_bpm: f64,
    pub offset_divisions: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempoSource {
    Sound,
    Metronome,
    SoundAndMetronome,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoMarkInput {
    pub measure: u32,
    pub divisions: u32,
    pub position_divisions: i64,
    pub sound: Option<SoundTempoMark>,
    pub metronome: Option<MetronomeMark>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoEvent {
    pub measure: u32,
    pub position_divisions: i64,
    pub position_ticks: u64,
    pub quarter_bpm: f64,
    pub source: TempoSource,
    pub raw_sound_bpm: Option<f64>,
    pub raw_metronome_bpm: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoConsistencyPolicy {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub max_deviation_ratio: f64,
    pub prefer_metronome: bool,
    pub reject_on_mismatch: bool,
    pub target_ppq: u32,
}

impl Default for TempoConsistencyPolicy {
    fn default() -> Self {
        Self {
            min_bpm: 10.0,
            max_bpm: 400.0,
            max_deviation_ratio: 0.01,
            prefer_metronome: true,
            reject_on_mismatch: true,
            target_ppq: 960,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeSymbol {
    Normal,
    Common,
    Cut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeSignature {
    pub beats: u16,
    pub beat_type: u16,
    pub symbol: TimeSymbol,
}

impl TimeSignature {
    pub fn four_four() -> Self {
        Self {
            beats: 4,
            beat_type: 4,
            symbol: TimeSymbol::Normal,
        }
    }

    pub fn validate(&self) -> Result<(), MusicXmlTempoError> {
        if self.beats == 0 || self.beats > 64 {
            return Err(MusicXmlTempoError::InvalidTimeSignatureBeats { beats: self.beats });
        }
        let valid_type = matches!(self.beat_type, 1 | 2 | 4 | 8 | 16 | 32 | 64);
        if !valid_type {
            return Err(MusicXmlTempoError::InvalidTimeSignatureBeatType {
                beat_type: self.beat_type,
            });
        }
        match self.symbol {
            TimeSymbol::Common => {
                if self.beats != 4 || self.beat_type != 4 {
                    return Err(MusicXmlTempoError::TimeSymbolMismatch {
                        symbol: "common",
                        beats: self.beats,
                        beat_type: self.beat_type,
                    });
                }
            }
            TimeSymbol::Cut => {
                if self.beats != 2 || self.beat_type != 2 {
                    return Err(MusicXmlTempoError::TimeSymbolMismatch {
                        symbol: "cut",
                        beats: self.beats,
                        beat_type: self.beat_type,
                    });
                }
            }
            TimeSymbol::Normal => {}
        }
        Ok(())
    }

    pub fn expected_divisions(&self, divisions: u32) -> Result<u64, MusicXmlTempoError> {
        self.validate()?;
        if divisions == 0 {
            return Err(MusicXmlTempoError::ZeroDivisions);
        }
        let numerator = u128::from(self.beats)
            .checked_mul(4u128)
            .and_then(|v| v.checked_mul(u128::from(divisions)))
            .ok_or(MusicXmlTempoError::ArithmeticOverflow {
                context: "计算小节期望时值分度",
            })?;
        let denom = u128::from(self.beat_type);
        if numerator % denom != 0 {
            return Err(MusicXmlTempoError::NonIntegerMeasureDivisions {
                beats: self.beats,
                beat_type: self.beat_type,
                divisions,
            });
        }
        let value = numerator / denom;
        u64::try_from(value).map_err(|_| MusicXmlTempoError::ArithmeticOverflow {
            context: "小节期望时值分度超出范围",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeSignatureChange {
    pub measure: u32,
    pub offset_divisions: i64,
    pub signature: TimeSignature,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartMeasureInput {
    pub part_id: String,
    pub measure: u32,
    pub divisions: u32,
    pub implicit: bool,
    pub forward_divisions: u64,
    pub note_divisions: u64,
    pub backup_divisions: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MusicXmlScoreSpec {
    pub total_measures: u32,
    pub part_ids: BTreeSet<String>,
    pub time_signatures: Vec<TimeSignatureChange>,
    pub part_measures: Vec<PartMeasureInput>,
    pub tempo_inputs: Vec<TempoMarkInput>,
    pub policy: TempoConsistencyPolicy,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoMapValidationReport {
    pub tempo_events: Vec<TempoEvent>,
    pub resolved_time_signatures: BTreeMap<u32, TimeSignature>,
    pub measure_start_ticks: BTreeMap<u32, u64>,
    pub measure_duration_ticks: BTreeMap<u32, u64>,
    pub total_ticks: u64,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MusicXmlTempoError {
    UnsupportedBeatUnit {
        unit: String,
    },
    InvalidBeatUnitDots {
        dots: u8,
    },
    InvalidMetronomeTempo {
        value: f64,
    },
    InvalidSoundTempo {
        value: f64,
    },
    EmptyTempoMark {
        measure: u32,
    },
    TempoOutOfRange {
        measure: u32,
        bpm: f64,
        min_bpm: f64,
        max_bpm: f64,
    },
    TempoMismatch {
        measure: u32,
        sound_bpm: f64,
        metronome_quarter_bpm: f64,
        deviation_ratio: f64,
        max_ratio: f64,
    },
    InvalidTimeSignatureBeats {
        beats: u16,
    },
    InvalidTimeSignatureBeatType {
        beat_type: u16,
    },
    TimeSymbolMismatch {
        symbol: &'static str,
        beats: u16,
        beat_type: u16,
    },
    NonIntegerMeasureDivisions {
        beats: u16,
        beat_type: u16,
        divisions: u32,
    },
    ZeroDivisions,
    ZeroTargetPpq,
    InvalidMeasureIndex {
        measure: u32,
        total_measures: u32,
    },
    InvalidMeasureCount,
    MissingInitialTimeSignature,
    OutOfOrderTimeSignature {
        previous_measure: u32,
        measure: u32,
    },
    DuplicateTimeSignature {
        measure: u32,
    },
    MidMeasureTimeSignatureChange {
        measure: u32,
        offset_divisions: i64,
    },
    UnknownPartId {
        part_id: String,
    },
    DuplicatePartMeasure {
        part_id: String,
        measure: u32,
    },
    NegativeCursor {
        part_id: String,
        measure: u32,
        cursor: i128,
    },
    MeasureDurationMismatch {
        part_id: String,
        measure: u32,
        actual_divisions: u64,
        expected_divisions: u64,
    },
    CrossPartDurationMismatch {
        measure: u32,
        part_id: String,
        part_ticks: u64,
        reference_ticks: u64,
    },
    InvalidTempoPosition {
        measure: u32,
        position_divisions: i64,
    },
    InvalidPolicyRange {
        reason: &'static str,
    },
    MissingPartMeasure {
        part_id: String,
        measure: u32,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    EmptyTempoMap,
}

impl fmt::Display for MusicXmlTempoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedBeatUnit { unit } => {
                write!(f, "不支持的节拍单位：{unit}")
            }
            Self::InvalidBeatUnitDots { dots } => {
                write!(f, "附点数量非法：{dots}，最多支持 4 个附点")
            }
            Self::InvalidMetronomeTempo { value } => {
                write!(f, "节拍器拍速数值非法：{value}")
            }
            Self::InvalidSoundTempo { value } => {
                write!(f, "音符速度标记数值非法：{value}")
            }
            Self::EmptyTempoMark { measure } => {
                write!(f, "第 {measure} 小节的速度标记同时缺少 sound 与 metronome")
            }
            Self::TempoOutOfRange {
                measure,
                bpm,
                min_bpm,
                max_bpm,
            } => {
                write!(
                    f,
                    "第 {measure} 小节拍速 {bpm:.3} 超出允许范围 [{min_bpm:.1}, {max_bpm:.1}]"
                )
            }
            Self::TempoMismatch {
                measure,
                sound_bpm,
                metronome_quarter_bpm,
                deviation_ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "第 {measure} 小节 sound 拍速 {sound_bpm:.3} 与 metronome 折算四分音符拍速 {metronome_quarter_bpm:.3} 偏差比例 {deviation_ratio:.4} 超过阈值 {max_ratio:.4}"
                )
            }
            Self::InvalidTimeSignatureBeats { beats } => {
                write!(f, "拍号分子非法：{beats}，必须在 1 到 64 之间")
            }
            Self::InvalidTimeSignatureBeatType { beat_type } => {
                write!(f, "拍号分母非法：{beat_type}，必须为 1 至 64 的 2 的幂次")
            }
            Self::TimeSymbolMismatch {
                symbol,
                beats,
                beat_type,
            } => {
                write!(f, "拍号记号 {symbol} 与拍号 {beats}/{beat_type} 不一致")
            }
            Self::NonIntegerMeasureDivisions {
                beats,
                beat_type,
                divisions,
            } => {
                write!(
                    f,
                    "拍号 {beats}/{beat_type} 在分度 {divisions} 下无法整除得到整数小节时值"
                )
            }
            Self::ZeroDivisions => write!(f, "MusicXML 分度 divisions 不能为 0"),
            Self::ZeroTargetPpq => write!(f, "目标 tick 分辨率 PPQ 不能为 0"),
            Self::InvalidMeasureIndex {
                measure,
                total_measures,
            } => {
                write!(f, "小节序号 {measure} 超出有效范围 [1, {total_measures}]")
            }
            Self::InvalidMeasureCount => write!(f, "乐谱总小节数必须大于 0"),
            Self::MissingInitialTimeSignature => write!(f, "第 1 小节缺少初始拍号定义"),
            Self::OutOfOrderTimeSignature {
                previous_measure,
                measure,
            } => {
                write!(
                    f,
                    "拍号变更小节未按升序排列：{previous_measure} 后出现 {measure}"
                )
            }
            Self::DuplicateTimeSignature { measure } => {
                write!(f, "第 {measure} 小节存在重复的拍号变更")
            }
            Self::MidMeasureTimeSignatureChange {
                measure,
                offset_divisions,
            } => {
                write!(
                    f,
                    "第 {measure} 小节存在小节内拍号变更偏移 {offset_divisions}，仅允许在小节起始处变更"
                )
            }
            Self::UnknownPartId { part_id } => {
                write!(f, "遇到未声明的分部标识：{part_id}")
            }
            Self::DuplicatePartMeasure { part_id, measure } => {
                write!(f, "分部 {part_id} 第 {measure} 小节存在重复记录")
            }
            Self::NegativeCursor {
                part_id,
                measure,
                cursor,
            } => {
                write!(
                    f,
                    "分部 {part_id} 第 {measure} 小节回退过多导致游标为负：{cursor}"
                )
            }
            Self::MeasureDurationMismatch {
                part_id,
                measure,
                actual_divisions,
                expected_divisions,
            } => {
                write!(
                    f,
                    "分部 {part_id} 第 {measure} 小节净时值 {actual_divisions} 与拍号期望值 {expected_divisions} 不一致"
                )
            }
            Self::CrossPartDurationMismatch {
                measure,
                part_id,
                part_ticks,
                reference_ticks,
            } => {
                write!(
                    f,
                    "第 {measure} 小节分部 {part_id} 时值 {part_ticks} ticks 与基准分部 {reference_ticks} ticks 未对齐"
                )
            }
            Self::InvalidTempoPosition {
                measure,
                position_divisions,
            } => {
                write!(
                    f,
                    "第 {measure} 小节速度标记偏移位置非法：{position_divisions}"
                )
            }
            Self::InvalidPolicyRange { reason } => {
                write!(f, "速度校验策略参数非法：{reason}")
            }
            Self::MissingPartMeasure { part_id, measure } => {
                write!(f, "分部 {part_id} 缺少第 {measure} 小节的时值数据")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
            Self::EmptyTempoMap => write!(f, "拍速映射表为空，无法执行时间换算"),
        }
    }
}

impl std::error::Error for MusicXmlTempoError {}

pub fn convert_divisions_to_ticks(
    divisions_offset: u64,
    src_divisions: u32,
    target_ppq: u32,
) -> Result<u64, MusicXmlTempoError> {
    if src_divisions == 0 {
        return Err(MusicXmlTempoError::ZeroDivisions);
    }
    if target_ppq == 0 {
        return Err(MusicXmlTempoError::ZeroTargetPpq);
    }
    let src = u128::from(src_divisions);
    let numerator = u128::from(divisions_offset)
        .checked_mul(u128::from(target_ppq))
        .ok_or(MusicXmlTempoError::ArithmeticOverflow {
            context: "分度换算 tick 乘法",
        })?;
    let rounded = numerator
        .checked_add(src / 2)
        .ok_or(MusicXmlTempoError::ArithmeticOverflow {
            context: "分度换算 tick 四舍五入",
        })?;
    let ticks = rounded / src;
    u64::try_from(ticks).map_err(|_| MusicXmlTempoError::ArithmeticOverflow {
        context: "换算后 tick 超出范围",
    })
}

pub fn validate_policy(policy: &TempoConsistencyPolicy) -> Result<(), MusicXmlTempoError> {
    if policy.target_ppq == 0 {
        return Err(MusicXmlTempoError::ZeroTargetPpq);
    }
    if !policy.min_bpm.is_finite() || !policy.max_bpm.is_finite() || policy.min_bpm <= 0.0 {
        return Err(MusicXmlTempoError::InvalidPolicyRange {
            reason: "拍速上下限必须为有限正数",
        });
    }
    if policy.min_bpm > policy.max_bpm {
        return Err(MusicXmlTempoError::InvalidPolicyRange {
            reason: "最小拍速不能大于最大拍速",
        });
    }
    if !policy.max_deviation_ratio.is_finite() || policy.max_deviation_ratio < 0.0 {
        return Err(MusicXmlTempoError::InvalidPolicyRange {
            reason: "最大偏差比例必须为非负有限值",
        });
    }
    Ok(())
}

pub fn reconcile_tempo_mark(
    input: &TempoMarkInput,
    policy: &TempoConsistencyPolicy,
    absolute_tick: u64,
    warnings: &mut Vec<String>,
) -> Result<TempoEvent, MusicXmlTempoError> {
    validate_policy(policy)?;
    if input.divisions == 0 {
        return Err(MusicXmlTempoError::ZeroDivisions);
    }
    if input.position_divisions < 0 {
        return Err(MusicXmlTempoError::InvalidTempoPosition {
            measure: input.measure,
            position_divisions: input.position_divisions,
        });
    }

    let sound_bpm = match &input.sound {
        Some(sound) => {
            if !sound.tempo_bpm.is_finite() || sound.tempo_bpm <= 0.0 {
                return Err(MusicXmlTempoError::InvalidSoundTempo {
                    value: sound.tempo_bpm,
                });
            }
            Some(sound.tempo_bpm)
        }
        None => None,
    };

    let metronome_bpm = match &input.metronome {
        Some(mark) => Some(mark.effective_quarter_bpm()?),
        None => None,
    };

    let (quarter_bpm, source) = match (sound_bpm, metronome_bpm) {
        (Some(s), Some(m)) => {
            let base = s.max(m);
            let deviation_ratio = (s - m).abs() / base;
            if deviation_ratio > policy.max_deviation_ratio {
                if policy.reject_on_mismatch {
                    return Err(MusicXmlTempoError::TempoMismatch {
                        measure: input.measure,
                        sound_bpm: s,
                        metronome_quarter_bpm: m,
                        deviation_ratio,
                        max_ratio: policy.max_deviation_ratio,
                    });
                }
                warnings.push(format!(
                    "第 {} 小节 sound 拍速 {:.3} 与 metronome 折算拍速 {:.3} 存在偏差 {:.4}",
                    input.measure, s, m, deviation_ratio
                ));
            }
            let chosen = if policy.prefer_metronome { m } else { s };
            (chosen, TempoSource::SoundAndMetronome)
        }
        (Some(s), None) => (s, TempoSource::Sound),
        (None, Some(m)) => (m, TempoSource::Metronome),
        (None, None) => {
            return Err(MusicXmlTempoError::EmptyTempoMark {
                measure: input.measure,
            });
        }
    };

    if quarter_bpm < policy.min_bpm || quarter_bpm > policy.max_bpm {
        return Err(MusicXmlTempoError::TempoOutOfRange {
            measure: input.measure,
            bpm: quarter_bpm,
            min_bpm: policy.min_bpm,
            max_bpm: policy.max_bpm,
        });
    }

    Ok(TempoEvent {
        measure: input.measure,
        position_divisions: input.position_divisions,
        position_ticks: absolute_tick,
        quarter_bpm,
        source,
        raw_sound_bpm: sound_bpm,
        raw_metronome_bpm: metronome_bpm,
    })
}

pub fn validate_time_signature_changes(
    changes: &[TimeSignatureChange],
    total_measures: u32,
) -> Result<BTreeMap<u32, TimeSignature>, MusicXmlTempoError> {
    if total_measures == 0 {
        return Err(MusicXmlTempoError::InvalidMeasureCount);
    }
    let mut map = BTreeMap::new();
    let mut prev_measure = 0u32;
    for change in changes {
        if change.measure == 0 || change.measure > total_measures {
            return Err(MusicXmlTempoError::InvalidMeasureIndex {
                measure: change.measure,
                total_measures,
            });
        }
        if change.offset_divisions != 0 {
            return Err(MusicXmlTempoError::MidMeasureTimeSignatureChange {
                measure: change.measure,
                offset_divisions: change.offset_divisions,
            });
        }
        change.signature.validate()?;
        if change.measure < prev_measure {
            return Err(MusicXmlTempoError::OutOfOrderTimeSignature {
                previous_measure: prev_measure,
                measure: change.measure,
            });
        }
        if map.contains_key(&change.measure) {
            return Err(MusicXmlTempoError::DuplicateTimeSignature {
                measure: change.measure,
            });
        }
        prev_measure = change.measure;
        map.insert(change.measure, change.signature.clone());
    }
    if !map.contains_key(&1) {
        return Err(MusicXmlTempoError::MissingInitialTimeSignature);
    }
    let mut resolved = BTreeMap::new();
    let mut current = match map.get(&1) {
        Some(sig) => sig.clone(),
        None => return Err(MusicXmlTempoError::MissingInitialTimeSignature),
    };
    let mut m = 1u32;
    while m <= total_measures {
        if let Some(next_sig) = map.get(&m) {
            current = next_sig.clone();
        }
        resolved.insert(m, current.clone());
        m += 1;
    }
    Ok(resolved)
}

pub fn align_part_measures(
    spec: &MusicXmlScoreSpec,
    resolved_time_signatures: &BTreeMap<u32, TimeSignature>,
) -> Result<(BTreeMap<u32, u64>, BTreeMap<u32, u64>, u64), MusicXmlTempoError> {
    let mut per_measure_parts: BTreeMap<u32, BTreeMap<String, u64>> = BTreeMap::new();
    for entry in &spec.part_measures {
        if !spec.part_ids.contains(&entry.part_id) {
            return Err(MusicXmlTempoError::UnknownPartId {
                part_id: entry.part_id.clone(),
            });
        }
        if entry.measure == 0 || entry.measure > spec.total_measures {
            return Err(MusicXmlTempoError::InvalidMeasureIndex {
                measure: entry.measure,
                total_measures: spec.total_measures,
            });
        }
        if entry.divisions == 0 {
            return Err(MusicXmlTempoError::ZeroDivisions);
        }
        let cursor = i128::from(entry.note_divisions)
            .checked_add(i128::from(entry.forward_divisions))
            .and_then(|v| v.checked_sub(i128::from(entry.backup_divisions)))
            .ok_or(MusicXmlTempoError::ArithmeticOverflow {
                context: "计算分部小节净游标",
            })?;
        if cursor < 0 {
            return Err(MusicXmlTempoError::NegativeCursor {
                part_id: entry.part_id.clone(),
                measure: entry.measure,
                cursor,
            });
        }
        let net_divisions =
            u64::try_from(cursor).map_err(|_| MusicXmlTempoError::ArithmeticOverflow {
                context: "分部小节净游标超出范围",
            })?;
        let sig = resolved_time_signatures
            .get(&entry.measure)
            .ok_or(MusicXmlTempoError::MissingInitialTimeSignature)?;
        let expected_divisions = sig.expected_divisions(entry.divisions)?;
        if !entry.implicit && net_divisions != expected_divisions {
            return Err(MusicXmlTempoError::MeasureDurationMismatch {
                part_id: entry.part_id.clone(),
                measure: entry.measure,
                actual_divisions: net_divisions,
                expected_divisions,
            });
        }
        let part_ticks =
            convert_divisions_to_ticks(net_divisions, entry.divisions, spec.policy.target_ppq)?;
        let measure_bucket = per_measure_parts.entry(entry.measure).or_default();
        if measure_bucket.contains_key(&entry.part_id) {
            return Err(MusicXmlTempoError::DuplicatePartMeasure {
                part_id: entry.part_id.clone(),
                measure: entry.measure,
            });
        }
        measure_bucket.insert(entry.part_id.clone(), part_ticks);
    }

    let mut measure_start_ticks = BTreeMap::new();
    let mut measure_duration_ticks = BTreeMap::new();
    let mut running_ticks = 0u64;
    let mut m = 1u32;
    while m <= spec.total_measures {
        let bucket = match per_measure_parts.get(&m) {
            Some(b) => b,
            None => {
                if let Some(first_part) = spec.part_ids.iter().next() {
                    return Err(MusicXmlTempoError::MissingPartMeasure {
                        part_id: first_part.clone(),
                        measure: m,
                    });
                }
                return Err(MusicXmlTempoError::InvalidMeasureCount);
            }
        };
        let mut ref_ticks: Option<u64> = None;
        for part_id in &spec.part_ids {
            let part_ticks = match bucket.get(part_id) {
                Some(t) => *t,
                None => {
                    return Err(MusicXmlTempoError::MissingPartMeasure {
                        part_id: part_id.clone(),
                        measure: m,
                    });
                }
            };
            match ref_ticks {
                None => ref_ticks = Some(part_ticks),
                Some(expected) => {
                    if part_ticks != expected {
                        return Err(MusicXmlTempoError::CrossPartDurationMismatch {
                            measure: m,
                            part_id: part_id.clone(),
                            part_ticks,
                            reference_ticks: expected,
                        });
                    }
                }
            }
        }
        let dur_ticks = ref_ticks.unwrap_or(0);
        measure_start_ticks.insert(m, running_ticks);
        measure_duration_ticks.insert(m, dur_ticks);
        running_ticks =
            running_ticks
                .checked_add(dur_ticks)
                .ok_or(MusicXmlTempoError::ArithmeticOverflow {
                    context: "累加全谱总 tick",
                })?;
        m += 1;
    }

    Ok((measure_start_ticks, measure_duration_ticks, running_ticks))
}

pub fn validate_and_build_tempo_map(
    spec: &MusicXmlScoreSpec,
) -> Result<TempoMapValidationReport, MusicXmlTempoError> {
    validate_policy(&spec.policy)?;
    let resolved_time_signatures =
        validate_time_signature_changes(&spec.time_signatures, spec.total_measures)?;
    let (measure_start_ticks, measure_duration_ticks, total_ticks) =
        align_part_measures(spec, &resolved_time_signatures)?;

    let mut warnings = Vec::new();
    let mut tempo_events = Vec::with_capacity(spec.tempo_inputs.len());
    for input in &spec.tempo_inputs {
        if input.measure == 0 || input.measure > spec.total_measures {
            return Err(MusicXmlTempoError::InvalidMeasureIndex {
                measure: input.measure,
                total_measures: spec.total_measures,
            });
        }
        if input.position_divisions < 0 {
            return Err(MusicXmlTempoError::InvalidTempoPosition {
                measure: input.measure,
                position_divisions: input.position_divisions,
            });
        }
        let start_tick = measure_start_ticks.get(&input.measure).copied().ok_or(
            MusicXmlTempoError::InvalidMeasureIndex {
                measure: input.measure,
                total_measures: spec.total_measures,
            },
        )?;
        let sound_offset = input
            .sound
            .as_ref()
            .map(|s| s.offset_divisions)
            .unwrap_or(0);
        let combined_offset = input.position_divisions.checked_add(sound_offset).ok_or(
            MusicXmlTempoError::ArithmeticOverflow {
                context: "合成速度标记小节内偏移",
            },
        )?;
        if combined_offset < 0 {
            return Err(MusicXmlTempoError::InvalidTempoPosition {
                measure: input.measure,
                position_divisions: combined_offset,
            });
        }
        let offset_u64 =
            u64::try_from(combined_offset).map_err(|_| MusicXmlTempoError::ArithmeticOverflow {
                context: "速度标记偏移超出范围",
            })?;
        let offset_ticks =
            convert_divisions_to_ticks(offset_u64, input.divisions, spec.policy.target_ppq)?;
        let abs_tick =
            start_tick
                .checked_add(offset_ticks)
                .ok_or(MusicXmlTempoError::ArithmeticOverflow {
                    context: "计算速度事件绝对 tick",
                })?;
        let event = reconcile_tempo_mark(input, &spec.policy, abs_tick, &mut warnings)?;
        tempo_events.push(event);
    }

    tempo_events.sort_by(|a, b| {
        a.position_ticks
            .cmp(&b.position_ticks)
            .then_with(|| a.measure.cmp(&b.measure))
    });

    Ok(TempoMapValidationReport {
        tempo_events,
        resolved_time_signatures,
        measure_start_ticks,
        measure_duration_ticks,
        total_ticks,
        warnings,
    })
}

pub fn tick_to_seconds(
    target_tick: u64,
    ppq: u32,
    events: &[TempoEvent],
) -> Result<f64, MusicXmlTempoError> {
    if ppq == 0 {
        return Err(MusicXmlTempoError::ZeroTargetPpq);
    }
    if events.is_empty() {
        return Err(MusicXmlTempoError::EmptyTempoMap);
    }
    let mut seconds = 0.0f64;
    let mut last_tick = 0u64;
    let mut current_bpm = events[0].quarter_bpm;
    for event in events {
        if event.position_ticks >= target_tick {
            break;
        }
        if event.position_ticks > last_tick {
            let delta = event.position_ticks - last_tick;
            seconds += (delta as f64 / ppq as f64) * (60.0 / current_bpm);
            last_tick = event.position_ticks;
        }
        current_bpm = event.quarter_bpm;
    }
    if target_tick > last_tick {
        let delta = target_tick - last_tick;
        seconds += (delta as f64 / ppq as f64) * (60.0 / current_bpm);
    }
    Ok(seconds)
}

#[cfg(test)]
mod tests;
