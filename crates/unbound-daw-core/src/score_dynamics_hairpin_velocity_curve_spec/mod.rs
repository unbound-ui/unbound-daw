use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_MIDI_VALUE: u8 = 1;
const MAX_MIDI_VALUE: u8 = 127;
const MIN_EXPONENTIAL_CURVATURE: f64 = 0.25;
const MAX_EXPONENTIAL_CURVATURE: f64 = 4.0;
const DEFAULT_HAIRPIN_STEP_LEVELS: usize = 2;
const DEFAULT_SFZ_BOOST_VELOCITY: u8 = 26;
const DEFAULT_SFZ_BOOST_CC11: u8 = 22;
const DEFAULT_SFZ_RELEASE_TICKS: u64 = 120;
const DEFAULT_FP_DROP_TICKS: u64 = 96;
const DEFAULT_SAMPLE_MAX_POINTS: usize = 65_536;

pub fn module_spec_key() -> &'static str {
    "score_dynamics_hairpin_velocity_curve_spec_v1"
}

pub fn midi_value_bounds() -> (u8, u8) {
    (MIN_MIDI_VALUE, MAX_MIDI_VALUE)
}

pub fn exponential_curvature_bounds() -> (f64, f64) {
    (MIN_EXPONENTIAL_CURVATURE, MAX_EXPONENTIAL_CURVATURE)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DynamicMarking {
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
    Sfz,
    Fp,
}

impl DynamicMarking {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Ppp => "ppp",
            Self::Pp => "pp",
            Self::P => "p",
            Self::Mp => "mp",
            Self::Mf => "mf",
            Self::F => "f",
            Self::Ff => "ff",
            Self::Fff => "fff",
            Self::Sfz => "sfz",
            Self::Fp => "fp",
        }
    }

    pub fn is_sustained(self) -> bool {
        matches!(
            self,
            Self::Ppp | Self::Pp | Self::P | Self::Mp | Self::Mf | Self::F | Self::Ff | Self::Fff
        )
    }

    pub fn sustained_rank(self) -> Option<usize> {
        match self {
            Self::Ppp => Some(0),
            Self::Pp => Some(1),
            Self::P => Some(2),
            Self::Mp => Some(3),
            Self::Mf => Some(4),
            Self::F => Some(5),
            Self::Ff => Some(6),
            Self::Fff => Some(7),
            Self::Sfz | Self::Fp => None,
        }
    }

    pub fn from_sustained_rank(rank: usize) -> Self {
        match rank {
            0 => Self::Ppp,
            1 => Self::Pp,
            2 => Self::P,
            3 => Self::Mp,
            4 => Self::Mf,
            5 => Self::F,
            6 => Self::Ff,
            _ => Self::Fff,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DynamicLevelTarget {
    pub velocity: u8,
    pub expression_cc11: u8,
}

impl DynamicLevelTarget {
    pub fn new(velocity: u8, expression_cc11: u8) -> Result<Self, DynamicsCurveError> {
        if !(MIN_MIDI_VALUE..=MAX_MIDI_VALUE).contains(&velocity) {
            return Err(DynamicsCurveError::MidiValueOutOfRange {
                field_name: "MIDI力度",
                value: velocity,
            });
        }
        if !(MIN_MIDI_VALUE..=MAX_MIDI_VALUE).contains(&expression_cc11) {
            return Err(DynamicsCurveError::MidiValueOutOfRange {
                field_name: "CC11表达值",
                value: expression_cc11,
            });
        }
        Ok(Self {
            velocity,
            expression_cc11,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicVelocityMappingTable {
    pub sustained_levels: [DynamicLevelTarget; 8],
    pub sfz_velocity_boost: u8,
    pub sfz_cc11_boost: u8,
    pub sfz_release_ticks: u64,
    pub fp_attack_marking: DynamicMarking,
    pub fp_sustain_marking: DynamicMarking,
    pub fp_drop_ticks: u64,
    pub default_baseline_marking: DynamicMarking,
    pub default_hairpin_step_levels: usize,
}

impl Default for DynamicVelocityMappingTable {
    fn default() -> Self {
        Self {
            sustained_levels: [
                DynamicLevelTarget {
                    velocity: 16,
                    expression_cc11: 20,
                },
                DynamicLevelTarget {
                    velocity: 32,
                    expression_cc11: 35,
                },
                DynamicLevelTarget {
                    velocity: 48,
                    expression_cc11: 50,
                },
                DynamicLevelTarget {
                    velocity: 64,
                    expression_cc11: 66,
                },
                DynamicLevelTarget {
                    velocity: 80,
                    expression_cc11: 82,
                },
                DynamicLevelTarget {
                    velocity: 96,
                    expression_cc11: 98,
                },
                DynamicLevelTarget {
                    velocity: 112,
                    expression_cc11: 114,
                },
                DynamicLevelTarget {
                    velocity: 124,
                    expression_cc11: 126,
                },
            ],
            sfz_velocity_boost: DEFAULT_SFZ_BOOST_VELOCITY,
            sfz_cc11_boost: DEFAULT_SFZ_BOOST_CC11,
            sfz_release_ticks: DEFAULT_SFZ_RELEASE_TICKS,
            fp_attack_marking: DynamicMarking::F,
            fp_sustain_marking: DynamicMarking::P,
            fp_drop_ticks: DEFAULT_FP_DROP_TICKS,
            default_baseline_marking: DynamicMarking::Mf,
            default_hairpin_step_levels: DEFAULT_HAIRPIN_STEP_LEVELS,
        }
    }
}

impl DynamicVelocityMappingTable {
    pub fn validate(&self) -> Result<(), DynamicsCurveError> {
        for level in self.sustained_levels {
            let _ = DynamicLevelTarget::new(level.velocity, level.expression_cc11)?;
        }
        for idx in 1..self.sustained_levels.len() {
            let prev = self.sustained_levels[idx - 1];
            let curr = self.sustained_levels[idx];
            if curr.velocity <= prev.velocity || curr.expression_cc11 <= prev.expression_cc11 {
                return Err(DynamicsCurveError::NonMonotonicDynamicTable {
                    lower_marking: DynamicMarking::from_sustained_rank(idx - 1),
                    upper_marking: DynamicMarking::from_sustained_rank(idx),
                });
            }
        }
        if self.sfz_release_ticks == 0 {
            return Err(DynamicsCurveError::InvalidTransientDuration {
                marking: DynamicMarking::Sfz,
                ticks: self.sfz_release_ticks,
            });
        }
        if self.fp_drop_ticks == 0 {
            return Err(DynamicsCurveError::InvalidTransientDuration {
                marking: DynamicMarking::Fp,
                ticks: self.fp_drop_ticks,
            });
        }
        let fp_attack_rank = match self.fp_attack_marking.sustained_rank() {
            Some(rank) => rank,
            None => {
                return Err(DynamicsCurveError::NonSustainedAnchorMarking {
                    marking: self.fp_attack_marking,
                });
            }
        };
        let fp_sustain_rank = match self.fp_sustain_marking.sustained_rank() {
            Some(rank) => rank,
            None => {
                return Err(DynamicsCurveError::NonSustainedAnchorMarking {
                    marking: self.fp_sustain_marking,
                });
            }
        };
        if fp_attack_rank <= fp_sustain_rank {
            return Err(DynamicsCurveError::InvalidFortePianoContrast {
                attack_marking: self.fp_attack_marking,
                sustain_marking: self.fp_sustain_marking,
            });
        }
        if !self.default_baseline_marking.is_sustained() {
            return Err(DynamicsCurveError::NonSustainedAnchorMarking {
                marking: self.default_baseline_marking,
            });
        }
        if self.default_hairpin_step_levels == 0 || self.default_hairpin_step_levels > 7 {
            return Err(DynamicsCurveError::InvalidDefaultHairpinStep {
                step_levels: self.default_hairpin_step_levels,
            });
        }
        Ok(())
    }

    pub fn resolve_sustained_target(
        &self,
        marking: DynamicMarking,
    ) -> Result<DynamicLevelTarget, DynamicsCurveError> {
        match marking.sustained_rank() {
            Some(rank) => Ok(self.sustained_levels[rank]),
            None => Err(DynamicsCurveError::NonSustainedAnchorMarking { marking }),
        }
    }

    pub fn resolve_initial_target(&self, marking: DynamicMarking) -> DynamicLevelTarget {
        match marking {
            DynamicMarking::Sfz => {
                let base = self.resolve_default_baseline();
                DynamicLevelTarget {
                    velocity: clamp_midi_u16(
                        u16::from(base.velocity) + u16::from(self.sfz_velocity_boost),
                    ),
                    expression_cc11: clamp_midi_u16(
                        u16::from(base.expression_cc11) + u16::from(self.sfz_cc11_boost),
                    ),
                }
            }
            DynamicMarking::Fp => match self.fp_attack_marking.sustained_rank() {
                Some(rank) => self.sustained_levels[rank],
                None => self.resolve_default_baseline(),
            },
            other => match other.sustained_rank() {
                Some(rank) => self.sustained_levels[rank],
                None => self.resolve_default_baseline(),
            },
        }
    }

    pub fn resolve_default_baseline(&self) -> DynamicLevelTarget {
        match self.default_baseline_marking.sustained_rank() {
            Some(rank) => self.sustained_levels[rank],
            None => self.sustained_levels[4],
        }
    }

    pub fn infer_hairpin_end_marking(
        &self,
        start_marking: DynamicMarking,
        direction: HairpinDirection,
    ) -> Result<DynamicMarking, DynamicsCurveError> {
        let start_rank = match start_marking.sustained_rank() {
            Some(rank) => rank,
            None => {
                return Err(DynamicsCurveError::NonSustainedAnchorMarking {
                    marking: start_marking,
                });
            }
        };
        let end_rank = match direction {
            HairpinDirection::Crescendo => {
                let stepped = start_rank.saturating_add(self.default_hairpin_step_levels);
                if stepped > 7 { 7 } else { stepped }
            }
            HairpinDirection::Diminuendo => {
                start_rank.saturating_sub(self.default_hairpin_step_levels)
            }
        };
        Ok(DynamicMarking::from_sustained_rank(end_rank))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HairpinDirection {
    Crescendo,
    Diminuendo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HairpinCurveShape {
    Linear,
    Exponential { curvature: f64 },
}

impl HairpinCurveShape {
    pub fn validate(self) -> Result<(), DynamicsCurveError> {
        match self {
            Self::Linear => Ok(()),
            Self::Exponential { curvature } => {
                if !curvature.is_finite()
                    || !(MIN_EXPONENTIAL_CURVATURE..=MAX_EXPONENTIAL_CURVATURE).contains(&curvature)
                {
                    return Err(DynamicsCurveError::InvalidExponentialCurvature { curvature });
                }
                Ok(())
            }
        }
    }

    pub fn weight(self, normalized_progress: f64) -> f64 {
        let clamped = normalized_progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::Exponential { curvature } => clamped.powf(curvature).clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DynamicMarkingEvent {
    pub id: u64,
    pub voice_id: u16,
    pub tick: u64,
    pub marking: DynamicMarking,
    pub priority: u16,
    pub layer_order: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HairpinAnchorSpec {
    pub id: u64,
    pub voice_id: u16,
    pub start_tick: u64,
    pub end_tick: u64,
    pub direction: HairpinDirection,
    pub curve_shape: HairpinCurveShape,
    pub explicit_start_marking: Option<DynamicMarking>,
    pub explicit_end_marking: Option<DynamicMarking>,
    pub priority: u16,
    pub layer_order: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicConflictKind {
    SameTickMarkingOverride,
    OverlappingHairpinOverride,
    MarkingTruncatesHairpin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DynamicConflictResolution {
    pub voice_id: u16,
    pub tick: u64,
    pub kind: DynamicConflictKind,
    pub winner_id: u64,
    pub loser_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicSampleSource {
    DefaultBaseline,
    SustainedMarking {
        event_id: u64,
        marking: DynamicMarking,
    },
    HairpinCurve {
        hairpin_id: u64,
        direction: HairpinDirection,
    },
    SforzandoImpulse {
        event_id: u64,
    },
    FortePianoDrop {
        event_id: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DynamicSamplePoint {
    pub voice_id: u16,
    pub tick: u64,
    pub velocity: u8,
    pub expression_cc11: u8,
    pub active_source: DynamicSampleSource,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DynamicsCurveError {
    MidiValueOutOfRange {
        field_name: &'static str,
        value: u8,
    },
    NonMonotonicDynamicTable {
        lower_marking: DynamicMarking,
        upper_marking: DynamicMarking,
    },
    InvalidTransientDuration {
        marking: DynamicMarking,
        ticks: u64,
    },
    InvalidFortePianoContrast {
        attack_marking: DynamicMarking,
        sustain_marking: DynamicMarking,
    },
    NonSustainedAnchorMarking {
        marking: DynamicMarking,
    },
    InvalidDefaultHairpinStep {
        step_levels: usize,
    },
    InvalidHairpinRange {
        hairpin_id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidExponentialCurvature {
        curvature: f64,
    },
    HairpinDirectionMismatch {
        hairpin_id: u64,
        direction: HairpinDirection,
        start_marking: DynamicMarking,
        end_marking: DynamicMarking,
    },
    DuplicateEventId {
        event_id: u64,
    },
    DuplicateHairpinId {
        hairpin_id: u64,
    },
    InvalidSampleRange {
        start_tick: u64,
        end_tick: u64,
        step_ticks: u64,
    },
    SampleCountExceeded {
        requested_points: usize,
        max_points: usize,
    },
}

impl fmt::Display for DynamicsCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MidiValueOutOfRange { field_name, value } => write!(
                f,
                "{field_name}数值 {value} 超出合法 MIDI 范围（{}..={}）",
                MIN_MIDI_VALUE, MAX_MIDI_VALUE
            ),
            Self::NonMonotonicDynamicTable {
                lower_marking,
                upper_marking,
            } => write!(
                f,
                "力度映射表未保持严格递增：{} 不得高于或等于 {}",
                lower_marking.symbol(),
                upper_marking.symbol()
            ),
            Self::InvalidTransientDuration { marking, ticks } => write!(
                f,
                "瞬态力度记号 {} 的衰减时长 {ticks} tick 无效，必须大于 0",
                marking.symbol()
            ),
            Self::InvalidFortePianoContrast {
                attack_marking,
                sustain_marking,
            } => write!(
                f,
                "fp 力度落差配置无效：起音力度 {} 必须高于持续力度 {}",
                attack_marking.symbol(),
                sustain_marking.symbol()
            ),
            Self::NonSustainedAnchorMarking { marking } => write!(
                f,
                "力度记号 {} 属于瞬态或复合记号，不能直接作为持续基准或渐强渐弱锚点",
                marking.symbol()
            ),
            Self::InvalidDefaultHairpinStep { step_levels } => {
                write!(f, "默认渐强渐弱级差 {step_levels} 超出合法范围（1..=7）")
            }
            Self::InvalidHairpinRange {
                hairpin_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "渐强渐弱锚点 #{hairpin_id} 时间区间无效：起始 {start_tick} 必须小于结束 {end_tick}"
            ),
            Self::InvalidExponentialCurvature { curvature } => write!(
                f,
                "指数曲线曲率 {curvature} 非法，必须为有限实数且位于 {}..={} 之间",
                MIN_EXPONENTIAL_CURVATURE, MAX_EXPONENTIAL_CURVATURE
            ),
            Self::HairpinDirectionMismatch {
                hairpin_id,
                direction,
                start_marking,
                end_marking,
            } => {
                let dir_label = match direction {
                    HairpinDirection::Crescendo => "渐强",
                    HairpinDirection::Diminuendo => "渐弱",
                };
                write!(
                    f,
                    "{dir_label}锚点 #{hairpin_id} 起止力度方向冲突：起始 {} 与终止 {} 不满足方向约束",
                    start_marking.symbol(),
                    end_marking.symbol()
                )
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "存在重复的力度记号事件编号 #{event_id}")
            }
            Self::DuplicateHairpinId { hairpin_id } => {
                write!(f, "存在重复的渐强渐弱锚点编号 #{hairpin_id}")
            }
            Self::InvalidSampleRange {
                start_tick,
                end_tick,
                step_ticks,
            } => write!(
                f,
                "采样区间参数非法：起始 {start_tick}、结束 {end_tick}、步长 {step_ticks}"
            ),
            Self::SampleCountExceeded {
                requested_points,
                max_points,
            } => write!(
                f,
                "单次采样点数 {requested_points} 超过安全上限 {max_points}"
            ),
        }
    }
}

impl Error for DynamicsCurveError {}

#[derive(Debug, Clone)]
struct ResolvedHairpin {
    id: u64,
    start_tick: u64,
    effective_end_tick: u64,
    full_end_tick: u64,
    direction: HairpinDirection,
    curve_shape: HairpinCurveShape,
    start_target: DynamicLevelTarget,
    end_target: DynamicLevelTarget,
    priority: u16,
    layer_order: u32,
}

#[derive(Debug, Clone, Default)]
struct VoiceTimeline {
    sustained_or_fp_events: Vec<DynamicMarkingEvent>,
    sfz_events: Vec<DynamicMarkingEvent>,
    hairpins: Vec<ResolvedHairpin>,
}

#[derive(Debug, Clone)]
pub struct DynamicsCurveTimeline {
    table: DynamicVelocityMappingTable,
    voices: BTreeMap<u16, VoiceTimeline>,
    conflicts: Vec<DynamicConflictResolution>,
}

impl DynamicsCurveTimeline {
    pub fn build(
        table: DynamicVelocityMappingTable,
        markings: Vec<DynamicMarkingEvent>,
        hairpins: Vec<HairpinAnchorSpec>,
    ) -> Result<Self, DynamicsCurveError> {
        table.validate()?;

        let mut seen_event_ids = BTreeSet::new();
        let mut markings_by_voice: BTreeMap<u16, Vec<DynamicMarkingEvent>> = BTreeMap::new();
        for event in markings {
            if !seen_event_ids.insert(event.id) {
                return Err(DynamicsCurveError::DuplicateEventId { event_id: event.id });
            }
            markings_by_voice
                .entry(event.voice_id)
                .or_default()
                .push(event);
        }

        let mut seen_hairpin_ids = BTreeSet::new();
        let mut hairpins_by_voice: BTreeMap<u16, Vec<HairpinAnchorSpec>> = BTreeMap::new();
        for spec in hairpins {
            if !seen_hairpin_ids.insert(spec.id) {
                return Err(DynamicsCurveError::DuplicateHairpinId {
                    hairpin_id: spec.id,
                });
            }
            if spec.end_tick <= spec.start_tick {
                return Err(DynamicsCurveError::InvalidHairpinRange {
                    hairpin_id: spec.id,
                    start_tick: spec.start_tick,
                    end_tick: spec.end_tick,
                });
            }
            spec.curve_shape.validate()?;
            if let Some(m) = spec.explicit_start_marking
                && !m.is_sustained()
            {
                return Err(DynamicsCurveError::NonSustainedAnchorMarking { marking: m });
            }
            if let Some(m) = spec.explicit_end_marking
                && !m.is_sustained()
            {
                return Err(DynamicsCurveError::NonSustainedAnchorMarking { marking: m });
            }
            hairpins_by_voice
                .entry(spec.voice_id)
                .or_default()
                .push(spec);
        }

        let mut all_voice_ids = BTreeSet::new();
        for voice_id in markings_by_voice.keys() {
            all_voice_ids.insert(*voice_id);
        }
        for voice_id in hairpins_by_voice.keys() {
            all_voice_ids.insert(*voice_id);
        }

        let mut voices = BTreeMap::new();
        let mut conflicts = Vec::new();

        for voice_id in all_voice_ids {
            let voice_markings = match markings_by_voice.remove(&voice_id) {
                Some(list) => list,
                None => Vec::new(),
            };
            let voice_hairpins = match hairpins_by_voice.remove(&voice_id) {
                Some(list) => list,
                None => Vec::new(),
            };
            let timeline = build_voice_timeline(
                voice_id,
                &table,
                voice_markings,
                voice_hairpins,
                &mut conflicts,
            )?;
            voices.insert(voice_id, timeline);
        }

        conflicts.sort_by_key(|item| {
            (
                item.voice_id,
                item.tick,
                conflict_kind_order(item.kind),
                item.winner_id,
                item.loser_id,
            )
        });

        Ok(Self {
            table,
            voices,
            conflicts,
        })
    }

    pub fn mapping_table(&self) -> &DynamicVelocityMappingTable {
        &self.table
    }

    pub fn voice_ids(&self) -> Vec<u16> {
        self.voices.keys().copied().collect()
    }

    pub fn conflict_resolutions(&self) -> &[DynamicConflictResolution] {
        &self.conflicts
    }

    pub fn sample_voice_at(
        &self,
        voice_id: u16,
        tick: u64,
    ) -> Result<DynamicSamplePoint, DynamicsCurveError> {
        let voice = match self.voices.get(&voice_id) {
            Some(v) => v,
            None => {
                let base = self.table.resolve_default_baseline();
                return Ok(DynamicSamplePoint {
                    voice_id,
                    tick,
                    velocity: base.velocity,
                    expression_cc11: base.expression_cc11,
                    active_source: DynamicSampleSource::DefaultBaseline,
                });
            }
        };

        let (mut current_target, mut active_source) = self.evaluate_sustained_layer(voice, tick);

        if let Some(hairpin) = select_active_hairpin(&voice.hairpins, tick) {
            let span = hairpin.full_end_tick.saturating_sub(hairpin.start_tick);
            let elapsed = tick.saturating_sub(hairpin.start_tick);
            let progress = if span == 0 {
                1.0
            } else {
                (elapsed as f64) / (span as f64)
            };
            let weight = hairpin.curve_shape.weight(progress);
            current_target = interpolate_target(hairpin.start_target, hairpin.end_target, weight);
            active_source = DynamicSampleSource::HairpinCurve {
                hairpin_id: hairpin.id,
                direction: hairpin.direction,
            };
        }

        if let Some((sfz_event, impulse_ratio)) =
            select_active_sfz(&voice.sfz_events, tick, &self.table)
        {
            let boost_vel =
                ((f64::from(self.table.sfz_velocity_boost)) * impulse_ratio).round() as u16;
            let boost_cc11 =
                ((f64::from(self.table.sfz_cc11_boost)) * impulse_ratio).round() as u16;
            current_target = DynamicLevelTarget {
                velocity: clamp_midi_u16(u16::from(current_target.velocity) + boost_vel),
                expression_cc11: clamp_midi_u16(
                    u16::from(current_target.expression_cc11) + boost_cc11,
                ),
            };
            active_source = DynamicSampleSource::SforzandoImpulse {
                event_id: sfz_event.id,
            };
        }

        Ok(DynamicSamplePoint {
            voice_id,
            tick,
            velocity: current_target.velocity,
            expression_cc11: current_target.expression_cc11,
            active_source,
        })
    }

    pub fn sample_voice_range(
        &self,
        voice_id: u16,
        start_tick: u64,
        end_tick: u64,
        step_ticks: u64,
    ) -> Result<Vec<DynamicSamplePoint>, DynamicsCurveError> {
        if step_ticks == 0 || end_tick < start_tick {
            return Err(DynamicsCurveError::InvalidSampleRange {
                start_tick,
                end_tick,
                step_ticks,
            });
        }
        let span = end_tick - start_tick;
        let steps_u64 = (span / step_ticks).saturating_add(1);
        let requested_points = match usize::try_from(steps_u64) {
            Ok(n) => n,
            Err(_) => {
                return Err(DynamicsCurveError::SampleCountExceeded {
                    requested_points: usize::MAX,
                    max_points: DEFAULT_SAMPLE_MAX_POINTS,
                });
            }
        };
        if requested_points > DEFAULT_SAMPLE_MAX_POINTS {
            return Err(DynamicsCurveError::SampleCountExceeded {
                requested_points,
                max_points: DEFAULT_SAMPLE_MAX_POINTS,
            });
        }

        let mut samples = Vec::with_capacity(requested_points);
        let mut cursor = start_tick;
        for _ in 0..requested_points {
            samples.push(self.sample_voice_at(voice_id, cursor)?);
            cursor = cursor.saturating_add(step_ticks);
        }
        Ok(samples)
    }

    fn evaluate_sustained_layer(
        &self,
        voice: &VoiceTimeline,
        tick: u64,
    ) -> (DynamicLevelTarget, DynamicSampleSource) {
        let mut latest_event: Option<&DynamicMarkingEvent> = None;
        for event in &voice.sustained_or_fp_events {
            if event.tick <= tick {
                latest_event = Some(event);
            } else {
                break;
            }
        }

        match latest_event {
            None => (
                self.table.resolve_default_baseline(),
                DynamicSampleSource::DefaultBaseline,
            ),
            Some(event) => match event.marking {
                DynamicMarking::Fp => {
                    let attack = match self
                        .table
                        .resolve_sustained_target(self.table.fp_attack_marking)
                    {
                        Ok(target) => target,
                        Err(_) => self.table.resolve_default_baseline(),
                    };
                    let sustain = match self
                        .table
                        .resolve_sustained_target(self.table.fp_sustain_marking)
                    {
                        Ok(target) => target,
                        Err(_) => self.table.resolve_default_baseline(),
                    };
                    let elapsed = tick.saturating_sub(event.tick);
                    if elapsed < self.table.fp_drop_ticks {
                        let progress = (elapsed as f64) / (self.table.fp_drop_ticks as f64);
                        let target = interpolate_target(attack, sustain, progress);
                        (
                            target,
                            DynamicSampleSource::FortePianoDrop { event_id: event.id },
                        )
                    } else {
                        (
                            sustain,
                            DynamicSampleSource::SustainedMarking {
                                event_id: event.id,
                                marking: self.table.fp_sustain_marking,
                            },
                        )
                    }
                }
                marking => {
                    let target = match self.table.resolve_sustained_target(marking) {
                        Ok(level) => level,
                        Err(_) => self.table.resolve_default_baseline(),
                    };
                    (
                        target,
                        DynamicSampleSource::SustainedMarking {
                            event_id: event.id,
                            marking,
                        },
                    )
                }
            },
        }
    }
}

fn build_voice_timeline(
    voice_id: u16,
    table: &DynamicVelocityMappingTable,
    markings: Vec<DynamicMarkingEvent>,
    mut hairpins: Vec<HairpinAnchorSpec>,
    conflicts: &mut Vec<DynamicConflictResolution>,
) -> Result<VoiceTimeline, DynamicsCurveError> {
    let mut sustained_by_tick: BTreeMap<u64, Vec<DynamicMarkingEvent>> = BTreeMap::new();
    let mut sfz_by_tick: BTreeMap<u64, Vec<DynamicMarkingEvent>> = BTreeMap::new();

    for event in markings {
        if event.marking == DynamicMarking::Sfz {
            sfz_by_tick.entry(event.tick).or_default().push(event);
        } else {
            sustained_by_tick.entry(event.tick).or_default().push(event);
        }
    }

    let mut sustained_or_fp_events = Vec::new();
    for (tick, mut group) in sustained_by_tick {
        group.sort_by_key(|e| (e.priority, e.layer_order, e.id));
        if let Some(winner) = group.pop() {
            for loser in group {
                conflicts.push(DynamicConflictResolution {
                    voice_id,
                    tick,
                    kind: DynamicConflictKind::SameTickMarkingOverride,
                    winner_id: winner.id,
                    loser_id: loser.id,
                });
            }
            sustained_or_fp_events.push(winner);
        }
    }

    let mut sfz_events = Vec::new();
    for (tick, mut group) in sfz_by_tick {
        group.sort_by_key(|e| (e.priority, e.layer_order, e.id));
        if let Some(winner) = group.pop() {
            for loser in group {
                conflicts.push(DynamicConflictResolution {
                    voice_id,
                    tick,
                    kind: DynamicConflictKind::SameTickMarkingOverride,
                    winner_id: winner.id,
                    loser_id: loser.id,
                });
            }
            sfz_events.push(winner);
        }
    }

    hairpins.sort_by_key(|h| (h.start_tick, h.priority, h.layer_order, h.id));

    let mut resolved_hairpins: Vec<ResolvedHairpin> = Vec::with_capacity(hairpins.len());
    for spec in hairpins {
        let start_marking = match spec.explicit_start_marking {
            Some(m) => m,
            None => infer_baseline_marking_at(&sustained_or_fp_events, spec.start_tick, table),
        };
        let end_marking = match spec.explicit_end_marking {
            Some(m) => m,
            None => table.infer_hairpin_end_marking(start_marking, spec.direction)?,
        };

        let start_rank = match start_marking.sustained_rank() {
            Some(rank) => rank,
            None => {
                return Err(DynamicsCurveError::NonSustainedAnchorMarking {
                    marking: start_marking,
                });
            }
        };
        let end_rank = match end_marking.sustained_rank() {
            Some(rank) => rank,
            None => {
                return Err(DynamicsCurveError::NonSustainedAnchorMarking {
                    marking: end_marking,
                });
            }
        };

        let direction_valid = match spec.direction {
            HairpinDirection::Crescendo => end_rank >= start_rank,
            HairpinDirection::Diminuendo => end_rank <= start_rank,
        };
        if !direction_valid {
            return Err(DynamicsCurveError::HairpinDirectionMismatch {
                hairpin_id: spec.id,
                direction: spec.direction,
                start_marking,
                end_marking,
            });
        }

        let start_target = table.resolve_sustained_target(start_marking)?;
        let end_target = table.resolve_sustained_target(end_marking)?;

        let mut effective_end_tick = spec.end_tick;
        for event in &sustained_or_fp_events {
            if event.tick > spec.start_tick
                && event.tick < effective_end_tick
                && event.priority >= spec.priority
            {
                effective_end_tick = event.tick;
                conflicts.push(DynamicConflictResolution {
                    voice_id,
                    tick: event.tick,
                    kind: DynamicConflictKind::MarkingTruncatesHairpin,
                    winner_id: event.id,
                    loser_id: spec.id,
                });
                break;
            }
        }

        resolved_hairpins.push(ResolvedHairpin {
            id: spec.id,
            start_tick: spec.start_tick,
            effective_end_tick,
            full_end_tick: spec.end_tick,
            direction: spec.direction,
            curve_shape: spec.curve_shape,
            start_target,
            end_target,
            priority: spec.priority,
            layer_order: spec.layer_order,
        });
    }

    for left_idx in 0..resolved_hairpins.len() {
        for right_idx in (left_idx + 1)..resolved_hairpins.len() {
            let left = &resolved_hairpins[left_idx];
            let right = &resolved_hairpins[right_idx];
            let overlap_start = left.start_tick.max(right.start_tick);
            let overlap_end = left.effective_end_tick.min(right.effective_end_tick);
            if overlap_start < overlap_end {
                let left_key = (left.priority, left.start_tick, left.layer_order, left.id);
                let right_key = (
                    right.priority,
                    right.start_tick,
                    right.layer_order,
                    right.id,
                );
                let (winner_id, loser_id) = if right_key > left_key {
                    (right.id, left.id)
                } else {
                    (left.id, right.id)
                };
                conflicts.push(DynamicConflictResolution {
                    voice_id,
                    tick: overlap_start,
                    kind: DynamicConflictKind::OverlappingHairpinOverride,
                    winner_id,
                    loser_id,
                });
            }
        }
    }

    Ok(VoiceTimeline {
        sustained_or_fp_events,
        sfz_events,
        hairpins: resolved_hairpins,
    })
}

fn infer_baseline_marking_at(
    sustained_events: &[DynamicMarkingEvent],
    tick: u64,
    table: &DynamicVelocityMappingTable,
) -> DynamicMarking {
    let mut current = table.default_baseline_marking;
    for event in sustained_events {
        if event.tick <= tick {
            current = match event.marking {
                DynamicMarking::Fp => table.fp_sustain_marking,
                other => other,
            };
        } else {
            break;
        }
    }
    current
}

fn select_active_hairpin(hairpins: &[ResolvedHairpin], tick: u64) -> Option<&ResolvedHairpin> {
    let mut winner: Option<&ResolvedHairpin> = None;
    for candidate in hairpins {
        let in_range = if candidate.effective_end_tick == candidate.full_end_tick {
            tick >= candidate.start_tick && tick <= candidate.effective_end_tick
        } else {
            tick >= candidate.start_tick && tick < candidate.effective_end_tick
        };
        if !in_range {
            continue;
        }
        match winner {
            None => winner = Some(candidate),
            Some(best) => {
                let best_key = (best.priority, best.start_tick, best.layer_order, best.id);
                let cand_key = (
                    candidate.priority,
                    candidate.start_tick,
                    candidate.layer_order,
                    candidate.id,
                );
                if cand_key > best_key {
                    winner = Some(candidate);
                }
            }
        }
    }
    winner
}

fn select_active_sfz<'a>(
    sfz_events: &'a [DynamicMarkingEvent],
    tick: u64,
    table: &DynamicVelocityMappingTable,
) -> Option<(&'a DynamicMarkingEvent, f64)> {
    let mut active: Option<(&DynamicMarkingEvent, f64)> = None;
    for event in sfz_events {
        if event.tick > tick {
            break;
        }
        let elapsed = tick - event.tick;
        if elapsed < table.sfz_release_ticks {
            let ratio = 1.0 - ((elapsed as f64) / (table.sfz_release_ticks as f64));
            active = Some((event, ratio.clamp(0.0, 1.0)));
        }
    }
    active
}

fn interpolate_target(
    start: DynamicLevelTarget,
    end: DynamicLevelTarget,
    weight: f64,
) -> DynamicLevelTarget {
    let w = weight.clamp(0.0, 1.0);
    let vel = f64::from(start.velocity) + (f64::from(end.velocity) - f64::from(start.velocity)) * w;
    let cc11 = f64::from(start.expression_cc11)
        + (f64::from(end.expression_cc11) - f64::from(start.expression_cc11)) * w;
    DynamicLevelTarget {
        velocity: clamp_midi_f64(vel),
        expression_cc11: clamp_midi_f64(cc11),
    }
}

fn clamp_midi_u16(value: u16) -> u8 {
    let clamped = value.clamp(u16::from(MIN_MIDI_VALUE), u16::from(MAX_MIDI_VALUE));
    clamped as u8
}

fn clamp_midi_f64(value: f64) -> u8 {
    let rounded = value.round();
    if rounded <= f64::from(MIN_MIDI_VALUE) {
        MIN_MIDI_VALUE
    } else if rounded >= f64::from(MAX_MIDI_VALUE) {
        MAX_MIDI_VALUE
    } else {
        rounded as u8
    }
}

fn conflict_kind_order(kind: DynamicConflictKind) -> u8 {
    match kind {
        DynamicConflictKind::SameTickMarkingOverride => 0,
        DynamicConflictKind::MarkingTruncatesHairpin => 1,
        DynamicConflictKind::OverlappingHairpinOverride => 2,
    }
}
