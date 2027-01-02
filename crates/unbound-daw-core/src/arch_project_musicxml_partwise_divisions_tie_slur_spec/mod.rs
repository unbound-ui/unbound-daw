use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicXmlImportError {
    EmptyPartList,
    InvalidTargetPpq {
        ppq: u32,
    },
    MissingDivisions {
        part_id: String,
        measure: u32,
    },
    InvalidDivisions {
        part_id: String,
        measure: u32,
        divisions: i64,
    },
    InvalidDuration {
        part_id: String,
        measure: u32,
        duration: i64,
    },
    InvalidTimeModification {
        actual_notes: u32,
        normal_notes: u32,
    },
    NegativeCursor {
        part_id: String,
        measure: u32,
    },
    Overflow {
        context: &'static str,
    },
    UnmatchedTieStop {
        part_id: String,
        pitch_key: String,
        voice: u32,
        measure: u32,
    },
    UnclosedTieStart {
        part_id: String,
        pitch_key: String,
        voice: u32,
        measure: u32,
    },
    DuplicateTieStart {
        part_id: String,
        pitch_key: String,
        voice: u32,
        measure: u32,
    },
    UnmatchedSlurStop {
        part_id: String,
        number: u16,
        voice: u32,
        measure: u32,
    },
    UnclosedSlurStart {
        part_id: String,
        number: u16,
        voice: u32,
        measure: u32,
    },
    DuplicateSlurStart {
        part_id: String,
        number: u16,
        voice: u32,
        measure: u32,
    },
    CrossStaffVoiceDisallowed {
        part_id: String,
        voice: u32,
        from_staff: u16,
        to_staff: u16,
        measure: u32,
    },
    DuplicatePartId {
        part_id: String,
    },
}

impl fmt::Display for MusicXmlImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPartList => write!(f, "声部列表为空，无法执行导入"),
            Self::InvalidTargetPpq { ppq } => {
                write!(f, "目标每四分音符刻度数无效：{ppq}")
            }
            Self::MissingDivisions { part_id, measure } => {
                write!(f, "声部 {part_id} 第 {measure} 小节缺少 divisions 时值基准")
            }
            Self::InvalidDivisions {
                part_id,
                measure,
                divisions,
            } => {
                write!(
                    f,
                    "声部 {part_id} 第 {measure} 小节 divisions 非法：{divisions}"
                )
            }
            Self::InvalidDuration {
                part_id,
                measure,
                duration,
            } => {
                write!(
                    f,
                    "声部 {part_id} 第 {measure} 小节 duration 为负值：{duration}"
                )
            }
            Self::InvalidTimeModification {
                actual_notes,
                normal_notes,
            } => {
                write!(
                    f,
                    "连音比例参数无效：actual_notes={actual_notes}，normal_notes={normal_notes}"
                )
            }
            Self::NegativeCursor { part_id, measure } => {
                write!(
                    f,
                    "声部 {part_id} 第 {measure} 小节 backup 回退导致时间游标为负"
                )
            }
            Self::Overflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
            Self::UnmatchedTieStop {
                part_id,
                pitch_key,
                voice,
                measure,
            } => {
                write!(
                    f,
                    "声部 {part_id} 声道 {voice} 第 {measure} 小节音高 {pitch_key} 存在未配对的延音线结束标记"
                )
            }
            Self::UnclosedTieStart {
                part_id,
                pitch_key,
                voice,
                measure,
            } => {
                write!(
                    f,
                    "声部 {part_id} 声道 {voice} 第 {measure} 小节音高 {pitch_key} 存在未闭合的延音线起始标记"
                )
            }
            Self::DuplicateTieStart {
                part_id,
                pitch_key,
                voice,
                measure,
            } => {
                write!(
                    f,
                    "声部 {part_id} 声道 {voice} 第 {measure} 小节音高 {pitch_key} 存在重复的延音线起始标记"
                )
            }
            Self::UnmatchedSlurStop {
                part_id,
                number,
                voice,
                measure,
            } => {
                write!(
                    f,
                    "声部 {part_id} 声道 {voice} 第 {measure} 小节编号 {number} 存在未配对的圆滑线结束标记"
                )
            }
            Self::UnclosedSlurStart {
                part_id,
                number,
                voice,
                measure,
            } => {
                write!(
                    f,
                    "声部 {part_id} 声道 {voice} 第 {measure} 小节编号 {number} 存在未闭合的圆滑线起始标记"
                )
            }
            Self::DuplicateSlurStart {
                part_id,
                number,
                voice,
                measure,
            } => {
                write!(
                    f,
                    "声部 {part_id} 声道 {voice} 第 {measure} 小节编号 {number} 存在重复的圆滑线起始标记"
                )
            }
            Self::CrossStaffVoiceDisallowed {
                part_id,
                voice,
                from_staff,
                to_staff,
                measure,
            } => {
                write!(
                    f,
                    "声部 {part_id} 声道 {voice} 第 {measure} 小节不允许从谱表 {from_staff} 交叉至谱表 {to_staff}"
                )
            }
            Self::DuplicatePartId { part_id } => {
                write!(f, "存在重复的声部标识：{part_id}")
            }
        }
    }
}

impl std::error::Error for MusicXmlImportError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BeatFraction {
    numerator: i128,
    denominator: i128,
}

impl BeatFraction {
    pub fn zero() -> Self {
        Self {
            numerator: 0,
            denominator: 1,
        }
    }

    pub fn new(numerator: i128, denominator: i128) -> Result<Self, MusicXmlImportError> {
        if denominator == 0 {
            return Err(MusicXmlImportError::Overflow {
                context: "分数分母不能为零",
            });
        }
        if numerator == 0 {
            return Ok(Self::zero());
        }
        let (num, den) = if denominator < 0 {
            let n = numerator
                .checked_neg()
                .ok_or(MusicXmlImportError::Overflow {
                    context: "分数分子取负溢出",
                })?;
            let d = denominator
                .checked_neg()
                .ok_or(MusicXmlImportError::Overflow {
                    context: "分数分母取负溢出",
                })?;
            (n, d)
        } else {
            (numerator, denominator)
        };
        let divisor = gcd_u128(num.unsigned_abs(), den.unsigned_abs());
        let divisor_i = i128::try_from(divisor).map_err(|_| MusicXmlImportError::Overflow {
            context: "最大公约数超出范围",
        })?;
        Ok(Self {
            numerator: num / divisor_i,
            denominator: den / divisor_i,
        })
    }

    pub fn numerator(&self) -> i128 {
        self.numerator
    }

    pub fn denominator(&self) -> i128 {
        self.denominator
    }

    pub fn from_divisions(duration: i64, divisions: i64) -> Result<Self, MusicXmlImportError> {
        if divisions <= 0 {
            return Err(MusicXmlImportError::InvalidDivisions {
                part_id: String::new(),
                measure: 0,
                divisions,
            });
        }
        Self::new(i128::from(duration), i128::from(divisions))
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, MusicXmlImportError> {
        let g = gcd_u128(
            self.denominator.unsigned_abs(),
            rhs.denominator.unsigned_abs(),
        );
        let g_i = i128::try_from(g).map_err(|_| MusicXmlImportError::Overflow {
            context: "分数相加公约数溢出",
        })?;
        let left_scale = rhs.denominator / g_i;
        let right_scale = self.denominator / g_i;
        let num_a =
            self.numerator
                .checked_mul(left_scale)
                .ok_or(MusicXmlImportError::Overflow {
                    context: "分数相加左项乘法溢出",
                })?;
        let num_b =
            rhs.numerator
                .checked_mul(right_scale)
                .ok_or(MusicXmlImportError::Overflow {
                    context: "分数相加右项乘法溢出",
                })?;
        let sum = num_a
            .checked_add(num_b)
            .ok_or(MusicXmlImportError::Overflow {
                context: "分数相加分子溢出",
            })?;
        let den =
            self.denominator
                .checked_mul(left_scale)
                .ok_or(MusicXmlImportError::Overflow {
                    context: "分数相加分母溢出",
                })?;
        Self::new(sum, den)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, MusicXmlImportError> {
        let neg_num = rhs
            .numerator
            .checked_neg()
            .ok_or(MusicXmlImportError::Overflow {
                context: "分数相减取负溢出",
            })?;
        let neg_rhs = Self {
            numerator: neg_num,
            denominator: rhs.denominator,
        };
        self.checked_add(neg_rhs)
    }

    pub fn is_negative(self) -> bool {
        self.numerator < 0
    }

    pub fn apply_time_modification(
        self,
        modifier: TimeModification,
    ) -> Result<Self, MusicXmlImportError> {
        if modifier.actual_notes == 0 || modifier.normal_notes == 0 {
            return Err(MusicXmlImportError::InvalidTimeModification {
                actual_notes: modifier.actual_notes,
                normal_notes: modifier.normal_notes,
            });
        }
        let num = self
            .numerator
            .checked_mul(i128::from(modifier.normal_notes))
            .ok_or(MusicXmlImportError::Overflow {
                context: "连音比例分子乘法溢出",
            })?;
        let den = self
            .denominator
            .checked_mul(i128::from(modifier.actual_notes))
            .ok_or(MusicXmlImportError::Overflow {
                context: "连音比例分母乘法溢出",
            })?;
        Self::new(num, den)
    }

    pub fn to_ticks_rounded(self, ppq: u32) -> Result<(u64, i64), MusicXmlImportError> {
        if ppq == 0 {
            return Err(MusicXmlImportError::InvalidTargetPpq { ppq });
        }
        if self.numerator < 0 {
            return Err(MusicXmlImportError::Overflow {
                context: "负时值无法转换为非负刻度",
            });
        }
        let scaled =
            self.numerator
                .checked_mul(i128::from(ppq))
                .ok_or(MusicXmlImportError::Overflow {
                    context: "刻度换算分子溢出",
                })?;
        let q = scaled / self.denominator;
        let r = scaled % self.denominator;
        let double_r = r.checked_mul(2).ok_or(MusicXmlImportError::Overflow {
            context: "刻度四舍五入余数溢出",
        })?;
        let rounded = if double_r >= self.denominator {
            q.checked_add(1).ok_or(MusicXmlImportError::Overflow {
                context: "刻度四舍五入进位溢出",
            })?
        } else {
            q
        };
        let ticks = u64::try_from(rounded).map_err(|_| MusicXmlImportError::Overflow {
            context: "刻度结果超出 u64 范围",
        })?;
        let error_num = rounded
            .checked_mul(self.denominator)
            .and_then(|v| v.checked_sub(scaled))
            .ok_or(MusicXmlImportError::Overflow {
                context: "量化误差计算溢出",
            })?;
        let error_sign = if error_num > 0 {
            1
        } else if error_num < 0 {
            -1
        } else {
            0
        };
        let error_unit = if error_num == 0 {
            0
        } else {
            let abs_scaled = error_num.unsigned_abs().checked_mul(1000).ok_or(
                MusicXmlImportError::Overflow {
                    context: "误差千分位计算溢出",
                },
            )?;
            let den_u = self.denominator.unsigned_abs();
            let milli = abs_scaled / den_u;
            let milli_i = i64::try_from(milli).map_err(|_| MusicXmlImportError::Overflow {
                context: "误差千分位超出 i64 范围",
            })?;
            error_sign * milli_i
        };
        Ok((ticks, error_unit))
    }

    pub fn as_f64(self) -> f64 {
        (self.numerator as f64) / (self.denominator as f64)
    }
}

pub fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn lcm_u128(a: u128, b: u128) -> Result<u128, MusicXmlImportError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = gcd_u128(a, b);
    (a / g).checked_mul(b).ok_or(MusicXmlImportError::Overflow {
        context: "divisions 最小公倍数溢出",
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PitchClass {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl PitchClass {
    pub fn semitone_offset(self) -> i32 {
        match self {
            Self::C => 0,
            Self::D => 2,
            Self::E => 4,
            Self::F => 5,
            Self::G => 7,
            Self::A => 9,
            Self::B => 11,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::A => "A",
            Self::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pitch {
    pub step: PitchClass,
    pub alter: i8,
    pub octave: i8,
}

impl Pitch {
    pub fn midi_note(self) -> Option<u8> {
        let value =
            (i32::from(self.octave) + 1) * 12 + self.step.semitone_offset() + i32::from(self.alter);
        if (0..=127).contains(&value) {
            u8::try_from(value).ok()
        } else {
            None
        }
    }

    pub fn canonical_key(self) -> String {
        format!("{}:{}:{}", self.step.label(), self.alter, self.octave)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TieType {
    Start,
    Stop,
    Continue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlurType {
    Start,
    Stop,
    Continue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SlurMark {
    pub slur_type: SlurType,
    pub number: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeModification {
    pub actual_notes: u32,
    pub normal_notes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteEventKind {
    Note {
        pitch: Pitch,
        ties: Vec<TieType>,
        slurs: Vec<SlurMark>,
        chord: bool,
        grace: bool,
        staff: u16,
    },
    Rest,
    Backup,
    Forward,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawMeasureItem {
    pub measure: u32,
    pub voice: u32,
    pub duration_divisions: i64,
    pub time_modification: Option<TimeModification>,
    pub kind: NoteEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureBlock {
    pub number: u32,
    pub divisions: Option<i64>,
    pub items: Vec<RawMeasureItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartScore {
    pub part_id: String,
    pub measures: Vec<MeasureBlock>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportPolicy {
    pub target_ppq: u32,
    pub strict_ties: bool,
    pub strict_slurs: bool,
    pub allow_cross_staff_voice: bool,
    pub allow_cross_part_tie: bool,
    pub apply_time_modification_to_duration: bool,
    pub max_divisions: i64,
}

impl Default for ImportPolicy {
    fn default() -> Self {
        Self {
            target_ppq: 960,
            strict_ties: true,
            strict_slurs: true,
            allow_cross_staff_voice: true,
            allow_cross_part_tie: false,
            apply_time_modification_to_duration: false,
            max_divisions: 1_000_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedNote {
    pub note_id: u64,
    pub part_id: String,
    pub voice: u32,
    pub staff: u16,
    pub pitch: Pitch,
    pub midi_note: Option<u8>,
    pub start_beat: BeatFraction,
    pub end_beat: BeatFraction,
    pub start_tick: u64,
    pub end_tick: u64,
    pub merged_tie_count: u32,
    pub origin_measure: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedSlur {
    pub part_id: String,
    pub voice: u32,
    pub number: u16,
    pub start_note_id: u64,
    pub end_note_id: u64,
    pub start_measure: u32,
    pub end_measure: u32,
    pub cross_staff: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceCrossingEvent {
    pub part_id: String,
    pub measure: u32,
    pub voice: u32,
    pub from_staff: u16,
    pub to_staff: u16,
    pub beat: BeatFraction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartImportSummary {
    pub part_id: String,
    pub note_count: usize,
    pub merged_tie_count: usize,
    pub slur_count: usize,
    pub crossing_count: usize,
    pub max_abs_milli_tick_error: i64,
    pub effective_lcm_divisions: u128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreImportResult {
    pub notes: Vec<ImportedNote>,
    pub slurs: Vec<PairedSlur>,
    pub voice_crossings: Vec<VoiceCrossingEvent>,
    pub summaries: BTreeMap<String, PartImportSummary>,
    pub global_lcm_divisions: u128,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
struct ActiveTie {
    note_index: usize,
    origin_measure: u32,
}

#[derive(Debug, Clone)]
struct ActiveSlur {
    note_id: u64,
    staff: u16,
    start_measure: u32,
}

pub fn import_partwise_score(
    parts: &[PartScore],
    policy: &ImportPolicy,
) -> Result<ScoreImportResult, MusicXmlImportError> {
    if parts.is_empty() {
        return Err(MusicXmlImportError::EmptyPartList);
    }
    if policy.target_ppq == 0 {
        return Err(MusicXmlImportError::InvalidTargetPpq {
            ppq: policy.target_ppq,
        });
    }

    let mut seen_parts = BTreeSet::new();
    let mut notes: Vec<ImportedNote> = Vec::new();
    let mut slurs: Vec<PairedSlur> = Vec::new();
    let mut voice_crossings: Vec<VoiceCrossingEvent> = Vec::new();
    let mut summaries: BTreeMap<String, PartImportSummary> = BTreeMap::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut next_note_id: u64 = 1;
    let mut global_lcm: u128 = 1;

    let mut shared_ties: BTreeMap<(String, u32, String), ActiveTie> = BTreeMap::new();

    for part in parts {
        if !seen_parts.insert(part.part_id.clone()) {
            return Err(MusicXmlImportError::DuplicatePartId {
                part_id: part.part_id.clone(),
            });
        }

        let mut current_divisions: Option<i64> = None;
        let mut part_lcm: u128 = 1;
        let mut measure_offset = BeatFraction::zero();
        let mut local_ties: BTreeMap<(String, u32, String), ActiveTie> = BTreeMap::new();
        let mut active_slurs: BTreeMap<(u32, u16), ActiveSlur> = BTreeMap::new();
        let mut last_staff_by_voice: BTreeMap<u32, u16> = BTreeMap::new();
        let mut part_note_count: usize = 0;
        let mut part_merged_tie_count: usize = 0;
        let mut part_slur_count: usize = 0;
        let mut part_crossing_count: usize = 0;
        let mut part_max_err: i64 = 0;

        for measure in &part.measures {
            if let Some(div) = measure.divisions {
                if div <= 0 || div > policy.max_divisions {
                    return Err(MusicXmlImportError::InvalidDivisions {
                        part_id: part.part_id.clone(),
                        measure: measure.number,
                        divisions: div,
                    });
                }
                current_divisions = Some(div);
                let div_u = u128::try_from(div).map_err(|_| MusicXmlImportError::Overflow {
                    context: "divisions 转换溢出",
                })?;
                part_lcm = lcm_u128(part_lcm, div_u)?;
                global_lcm = lcm_u128(global_lcm, div_u)?;
            }

            let divisions =
                current_divisions.ok_or_else(|| MusicXmlImportError::MissingDivisions {
                    part_id: part.part_id.clone(),
                    measure: measure.number,
                })?;

            let mut cursor = BeatFraction::zero();
            let mut max_cursor = BeatFraction::zero();
            let mut last_non_chord_start = BeatFraction::zero();

            for item in &measure.items {
                if item.duration_divisions < 0 {
                    return Err(MusicXmlImportError::InvalidDuration {
                        part_id: part.part_id.clone(),
                        measure: measure.number,
                        duration: item.duration_divisions,
                    });
                }

                let mut item_dur =
                    BeatFraction::from_divisions(item.duration_divisions, divisions)?;
                if policy.apply_time_modification_to_duration
                    && let Some(modifier) = item.time_modification
                {
                    item_dur = item_dur.apply_time_modification(modifier)?;
                } else if let Some(modifier) = item.time_modification
                    && (modifier.actual_notes == 0 || modifier.normal_notes == 0)
                {
                    return Err(MusicXmlImportError::InvalidTimeModification {
                        actual_notes: modifier.actual_notes,
                        normal_notes: modifier.normal_notes,
                    });
                }

                match &item.kind {
                    NoteEventKind::Backup => {
                        cursor = cursor.checked_sub(item_dur)?;
                        if cursor.is_negative() {
                            return Err(MusicXmlImportError::NegativeCursor {
                                part_id: part.part_id.clone(),
                                measure: measure.number,
                            });
                        }
                    }
                    NoteEventKind::Forward | NoteEventKind::Rest => {
                        cursor = cursor.checked_add(item_dur)?;
                        if cursor > max_cursor {
                            max_cursor = cursor;
                        }
                    }
                    NoteEventKind::Note {
                        pitch,
                        ties,
                        slurs: slur_marks,
                        chord,
                        grace,
                        staff,
                    } => {
                        let start_rel = if *chord { last_non_chord_start } else { cursor };
                        let effective_dur = if *grace {
                            BeatFraction::zero()
                        } else {
                            item_dur
                        };
                        let start_abs = measure_offset.checked_add(start_rel)?;
                        let end_abs = start_abs.checked_add(effective_dur)?;

                        if let Some(prev_staff) = last_staff_by_voice.insert(item.voice, *staff)
                            && prev_staff != *staff
                        {
                            if !policy.allow_cross_staff_voice {
                                return Err(MusicXmlImportError::CrossStaffVoiceDisallowed {
                                    part_id: part.part_id.clone(),
                                    voice: item.voice,
                                    from_staff: prev_staff,
                                    to_staff: *staff,
                                    measure: measure.number,
                                });
                            }
                            voice_crossings.push(VoiceCrossingEvent {
                                part_id: part.part_id.clone(),
                                measure: measure.number,
                                voice: item.voice,
                                from_staff: prev_staff,
                                to_staff: *staff,
                                beat: start_abs,
                            });
                            part_crossing_count += 1;
                        }

                        let (start_tick, start_err) =
                            start_abs.to_ticks_rounded(policy.target_ppq)?;
                        let (end_tick, end_err) = end_abs.to_ticks_rounded(policy.target_ppq)?;
                        part_max_err = part_max_err.max(start_err.abs()).max(end_err.abs());

                        let tie_scope = if policy.allow_cross_part_tie {
                            String::new()
                        } else {
                            part.part_id.clone()
                        };
                        let tie_key = (tie_scope, item.voice, pitch.canonical_key());
                        let tie_map = if policy.allow_cross_part_tie {
                            &mut shared_ties
                        } else {
                            &mut local_ties
                        };

                        let has_stop = ties.iter().any(|t| *t == TieType::Stop);
                        let has_continue = ties.iter().any(|t| *t == TieType::Continue);
                        let has_start = ties.iter().any(|t| *t == TieType::Start);

                        let mut target_note_id: Option<u64> = None;

                        if has_stop || has_continue {
                            if let Some(active) = tie_map.remove(&tie_key) {
                                let note_ref = &mut notes[active.note_index];
                                note_ref.end_beat = end_abs;
                                note_ref.end_tick = end_tick;
                                note_ref.merged_tie_count += 1;
                                part_merged_tie_count += 1;
                                target_note_id = Some(note_ref.note_id);
                                if has_continue || has_start {
                                    tie_map.insert(tie_key.clone(), active);
                                }
                            } else if policy.strict_ties {
                                return Err(MusicXmlImportError::UnmatchedTieStop {
                                    part_id: part.part_id.clone(),
                                    pitch_key: pitch.canonical_key(),
                                    voice: item.voice,
                                    measure: measure.number,
                                });
                            } else {
                                warnings.push(format!(
                                    "声部 {} 声道 {} 第 {} 小节音高 {} 延音线结束未配对，已按独立音符导入",
                                    part.part_id,
                                    item.voice,
                                    measure.number,
                                    pitch.canonical_key()
                                ));
                            }
                        }

                        let note_id = if let Some(existing_id) = target_note_id {
                            existing_id
                        } else {
                            let id = next_note_id;
                            next_note_id += 1;
                            let idx = notes.len();
                            notes.push(ImportedNote {
                                note_id: id,
                                part_id: part.part_id.clone(),
                                voice: item.voice,
                                staff: *staff,
                                pitch: *pitch,
                                midi_note: pitch.midi_note(),
                                start_beat: start_abs,
                                end_beat: end_abs,
                                start_tick,
                                end_tick,
                                merged_tie_count: 0,
                                origin_measure: measure.number,
                            });
                            part_note_count += 1;

                            if has_start {
                                if tie_map.contains_key(&tie_key) {
                                    if policy.strict_ties {
                                        return Err(MusicXmlImportError::DuplicateTieStart {
                                            part_id: part.part_id.clone(),
                                            pitch_key: pitch.canonical_key(),
                                            voice: item.voice,
                                            measure: measure.number,
                                        });
                                    }
                                    warnings.push(format!(
                                        "声部 {} 声道 {} 第 {} 小节音高 {} 延音线起始重复，已覆盖前序记录",
                                        part.part_id,
                                        item.voice,
                                        measure.number,
                                        pitch.canonical_key()
                                    ));
                                }
                                tie_map.insert(
                                    tie_key,
                                    ActiveTie {
                                        note_index: idx,
                                        origin_measure: measure.number,
                                    },
                                );
                            }
                            id
                        };

                        for mark in slur_marks {
                            if mark.slur_type == SlurType::Stop {
                                if let Some(started) =
                                    active_slurs.remove(&(item.voice, mark.number))
                                {
                                    slurs.push(PairedSlur {
                                        part_id: part.part_id.clone(),
                                        voice: item.voice,
                                        number: mark.number,
                                        start_note_id: started.note_id,
                                        end_note_id: note_id,
                                        start_measure: started.start_measure,
                                        end_measure: measure.number,
                                        cross_staff: started.staff != *staff,
                                    });
                                    part_slur_count += 1;
                                } else if policy.strict_slurs {
                                    return Err(MusicXmlImportError::UnmatchedSlurStop {
                                        part_id: part.part_id.clone(),
                                        number: mark.number,
                                        voice: item.voice,
                                        measure: measure.number,
                                    });
                                } else {
                                    warnings.push(format!(
                                        "声部 {} 声道 {} 第 {} 小节圆滑线编号 {} 结束未配对",
                                        part.part_id, item.voice, measure.number, mark.number
                                    ));
                                }
                            }
                        }

                        for mark in slur_marks {
                            if mark.slur_type == SlurType::Start {
                                if active_slurs.contains_key(&(item.voice, mark.number)) {
                                    if policy.strict_slurs {
                                        return Err(MusicXmlImportError::DuplicateSlurStart {
                                            part_id: part.part_id.clone(),
                                            number: mark.number,
                                            voice: item.voice,
                                            measure: measure.number,
                                        });
                                    }
                                    warnings.push(format!(
                                        "声部 {} 声道 {} 第 {} 小节圆滑线编号 {} 起始重复，已覆盖前序记录",
                                        part.part_id, item.voice, measure.number, mark.number
                                    ));
                                }
                                active_slurs.insert(
                                    (item.voice, mark.number),
                                    ActiveSlur {
                                        note_id,
                                        staff: *staff,
                                        start_measure: measure.number,
                                    },
                                );
                            }
                        }

                        if !*chord && !*grace {
                            last_non_chord_start = cursor;
                            cursor = cursor.checked_add(item_dur)?;
                            if cursor > max_cursor {
                                max_cursor = cursor;
                            }
                        }
                    }
                }
            }

            measure_offset = measure_offset.checked_add(max_cursor)?;
        }

        if !policy.allow_cross_part_tie
            && let Some(((_, voice, pitch_key), active)) = local_ties.iter().next()
        {
            if policy.strict_ties {
                return Err(MusicXmlImportError::UnclosedTieStart {
                    part_id: part.part_id.clone(),
                    pitch_key: pitch_key.clone(),
                    voice: *voice,
                    measure: active.origin_measure,
                });
            }
            warnings.push(format!(
                "声部 {} 声道 {} 第 {} 小节音高 {} 延音线未闭合",
                part.part_id, voice, active.origin_measure, pitch_key
            ));
        }

        if let Some(((voice, number), started)) = active_slurs.iter().next() {
            if policy.strict_slurs {
                return Err(MusicXmlImportError::UnclosedSlurStart {
                    part_id: part.part_id.clone(),
                    number: *number,
                    voice: *voice,
                    measure: started.start_measure,
                });
            }
            warnings.push(format!(
                "声部 {} 声道 {} 第 {} 小节圆滑线编号 {} 未闭合",
                part.part_id, voice, started.start_measure, number
            ));
        }

        summaries.insert(
            part.part_id.clone(),
            PartImportSummary {
                part_id: part.part_id.clone(),
                note_count: part_note_count,
                merged_tie_count: part_merged_tie_count,
                slur_count: part_slur_count,
                crossing_count: part_crossing_count,
                max_abs_milli_tick_error: part_max_err,
                effective_lcm_divisions: part_lcm,
            },
        );
    }

    if policy.allow_cross_part_tie
        && let Some(((_, voice, pitch_key), active)) = shared_ties.iter().next()
    {
        if policy.strict_ties {
            return Err(MusicXmlImportError::UnclosedTieStart {
                part_id: String::from("*"),
                pitch_key: pitch_key.clone(),
                voice: *voice,
                measure: active.origin_measure,
            });
        }
        warnings.push(format!(
            "跨声部声道 {} 第 {} 小节音高 {} 延音线未闭合",
            voice, active.origin_measure, pitch_key
        ));
    }

    Ok(ScoreImportResult {
        notes,
        slurs,
        voice_crossings,
        summaries,
        global_lcm_divisions: global_lcm,
        warnings,
    })
}

#[cfg(test)]
mod tests;
