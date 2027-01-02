use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArticulationMark {
    Staccato,
    Tenuto,
    Accent,
    Marcato,
}

impl ArticulationMark {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Staccato => "断奏",
            Self::Tenuto => "保持音",
            Self::Accent => "重音",
            Self::Marcato => "强音",
        }
    }

    pub fn priority(self) -> u8 {
        match self {
            Self::Marcato => 4,
            Self::Accent => 3,
            Self::Staccato => 2,
            Self::Tenuto => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArticulationGateProfile {
    pub gate_ratio: f64,
    pub velocity_gain: f64,
    pub velocity_offset: i16,
    pub min_gate_ticks: u64,
    pub release_gap_ticks: u64,
}

impl ArticulationGateProfile {
    pub fn neutral() -> Self {
        Self {
            gate_ratio: 1.0,
            velocity_gain: 1.0,
            velocity_offset: 0,
            min_gate_ticks: 1,
            release_gap_ticks: 0,
        }
    }

    pub fn staccato_default() -> Self {
        Self {
            gate_ratio: 0.50,
            velocity_gain: 1.00,
            velocity_offset: 0,
            min_gate_ticks: 60,
            release_gap_ticks: 30,
        }
    }

    pub fn tenuto_default() -> Self {
        Self {
            gate_ratio: 0.98,
            velocity_gain: 1.04,
            velocity_offset: 4,
            min_gate_ticks: 120,
            release_gap_ticks: 0,
        }
    }

    pub fn accent_default() -> Self {
        Self {
            gate_ratio: 0.88,
            velocity_gain: 1.15,
            velocity_offset: 12,
            min_gate_ticks: 90,
            release_gap_ticks: 15,
        }
    }

    pub fn marcato_default() -> Self {
        Self {
            gate_ratio: 0.72,
            velocity_gain: 1.25,
            velocity_offset: 20,
            min_gate_ticks: 80,
            release_gap_ticks: 24,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArticulationCombinationPolicy {
    PortatoBlend,
    ShortestGateWins,
    LongestGateWins,
    RejectStaccatoTenutoConflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteArticulationInput {
    pub note_id: u64,
    pub start_tick: u64,
    pub nominal_duration_ticks: u64,
    pub base_velocity: u8,
    pub marks: BTreeSet<ArticulationMark>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedNoteGate {
    pub note_id: u64,
    pub start_tick: u64,
    pub nominal_duration_ticks: u64,
    pub gated_duration_ticks: u64,
    pub shortened_ticks: u64,
    pub applied_gate_ratio: f64,
    pub base_velocity: u8,
    pub resolved_velocity: u8,
    pub velocity_delta: i16,
    pub effective_marks: BTreeSet<ArticulationMark>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticulationGateSummary {
    pub note_count: usize,
    pub total_nominal_ticks: u64,
    pub total_gated_ticks: u64,
    pub total_shortened_ticks: u64,
    pub average_gate_ratio: f64,
    pub min_resolved_velocity: u8,
    pub max_resolved_velocity: u8,
    pub mark_counts: BTreeMap<ArticulationMark, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArticulationGateError {
    InvalidPpq(u32),
    InvalidGateRatio {
        mark: &'static str,
        ratio: f64,
    },
    InvalidVelocityGain {
        mark: &'static str,
        gain: f64,
    },
    InvalidVelocityBounds {
        min_velocity: u8,
        max_velocity: u8,
    },
    ZeroNominalDuration {
        note_id: u64,
    },
    InvalidBaseVelocity {
        note_id: u64,
        velocity: u8,
    },
    MissingProfile {
        mark: &'static str,
    },
    ConflictingMarks {
        note_id: u64,
        first: &'static str,
        second: &'static str,
    },
}

impl fmt::Display for ArticulationGateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => write!(f, "无效的每四分音符刻度数：{ppq}"),
            Self::InvalidGateRatio { mark, ratio } => {
                write!(f, "演奏法记号“{mark}”的门控比例超出合法范围：{ratio}")
            }
            Self::InvalidVelocityGain { mark, gain } => {
                write!(f, "演奏法记号“{mark}”的力度增益超出合法范围：{gain}")
            }
            Self::InvalidVelocityBounds {
                min_velocity,
                max_velocity,
            } => write!(
                f,
                "力度上下界配置无效：最小值 {min_velocity}，最大值 {max_velocity}"
            ),
            Self::ZeroNominalDuration { note_id } => {
                write!(f, "音符 {note_id} 的标称时值必须大于零")
            }
            Self::InvalidBaseVelocity { note_id, velocity } => {
                write!(f, "音符 {note_id} 的基础力度超出合法范围：{velocity}")
            }
            Self::MissingProfile { mark } => {
                write!(f, "缺少演奏法记号“{mark}”的门控配置")
            }
            Self::ConflictingMarks {
                note_id,
                first,
                second,
            } => write!(
                f,
                "音符 {note_id} 存在互斥演奏法记号：“{first}”与“{second}”"
            ),
        }
    }
}

impl core::error::Error for ArticulationGateError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticulationGateSpec {
    ppq: u32,
    min_velocity: u8,
    max_velocity: u8,
    min_gate_ratio: f64,
    max_gate_ratio: f64,
    profiles: BTreeMap<ArticulationMark, ArticulationGateProfile>,
}

impl ArticulationGateSpec {
    pub fn standard_960() -> Self {
        let mut profiles = BTreeMap::new();
        profiles.insert(
            ArticulationMark::Staccato,
            ArticulationGateProfile::staccato_default(),
        );
        profiles.insert(
            ArticulationMark::Tenuto,
            ArticulationGateProfile::tenuto_default(),
        );
        profiles.insert(
            ArticulationMark::Accent,
            ArticulationGateProfile::accent_default(),
        );
        profiles.insert(
            ArticulationMark::Marcato,
            ArticulationGateProfile::marcato_default(),
        );
        Self {
            ppq: 960,
            min_velocity: 1,
            max_velocity: 127,
            min_gate_ratio: 0.15,
            max_gate_ratio: 1.0,
            profiles,
        }
    }

    pub fn new(
        ppq: u32,
        profiles: BTreeMap<ArticulationMark, ArticulationGateProfile>,
    ) -> Result<Self, ArticulationGateError> {
        let spec = Self {
            ppq,
            min_velocity: 1,
            max_velocity: 127,
            min_gate_ratio: 0.15,
            max_gate_ratio: 1.0,
            profiles,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn min_velocity(&self) -> u8 {
        self.min_velocity
    }

    pub fn max_velocity(&self) -> u8 {
        self.max_velocity
    }

    pub fn profile(&self, mark: ArticulationMark) -> Option<&ArticulationGateProfile> {
        self.profiles.get(&mark)
    }

    pub fn set_velocity_bounds(
        &mut self,
        min_velocity: u8,
        max_velocity: u8,
    ) -> Result<(), ArticulationGateError> {
        if min_velocity == 0 || max_velocity > 127 || min_velocity > max_velocity {
            return Err(ArticulationGateError::InvalidVelocityBounds {
                min_velocity,
                max_velocity,
            });
        }
        self.min_velocity = min_velocity;
        self.max_velocity = max_velocity;
        Ok(())
    }

    pub fn set_profile(
        &mut self,
        mark: ArticulationMark,
        profile: ArticulationGateProfile,
    ) -> Result<(), ArticulationGateError> {
        self.validate_profile(mark, &profile)?;
        self.profiles.insert(mark, profile);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), ArticulationGateError> {
        if self.ppq == 0 {
            return Err(ArticulationGateError::InvalidPpq(self.ppq));
        }
        if self.min_velocity == 0
            || self.max_velocity > 127
            || self.min_velocity > self.max_velocity
        {
            return Err(ArticulationGateError::InvalidVelocityBounds {
                min_velocity: self.min_velocity,
                max_velocity: self.max_velocity,
            });
        }
        for mark in [
            ArticulationMark::Staccato,
            ArticulationMark::Tenuto,
            ArticulationMark::Accent,
            ArticulationMark::Marcato,
        ] {
            let Some(profile) = self.profiles.get(&mark) else {
                return Err(ArticulationGateError::MissingProfile {
                    mark: mark.label_zh(),
                });
            };
            self.validate_profile(mark, profile)?;
        }
        Ok(())
    }

    fn validate_profile(
        &self,
        mark: ArticulationMark,
        profile: &ArticulationGateProfile,
    ) -> Result<(), ArticulationGateError> {
        if !profile.gate_ratio.is_finite()
            || profile.gate_ratio < self.min_gate_ratio
            || profile.gate_ratio > self.max_gate_ratio
        {
            return Err(ArticulationGateError::InvalidGateRatio {
                mark: mark.label_zh(),
                ratio: profile.gate_ratio,
            });
        }
        if !profile.velocity_gain.is_finite()
            || profile.velocity_gain < 0.25
            || profile.velocity_gain > 2.50
        {
            return Err(ArticulationGateError::InvalidVelocityGain {
                mark: mark.label_zh(),
                gain: profile.velocity_gain,
            });
        }
        Ok(())
    }

    pub fn resolve_note(
        &self,
        input: &NoteArticulationInput,
        policy: ArticulationCombinationPolicy,
    ) -> Result<ResolvedNoteGate, ArticulationGateError> {
        self.validate()?;
        if input.nominal_duration_ticks == 0 {
            return Err(ArticulationGateError::ZeroNominalDuration {
                note_id: input.note_id,
            });
        }
        if input.base_velocity > 127 {
            return Err(ArticulationGateError::InvalidBaseVelocity {
                note_id: input.note_id,
                velocity: input.base_velocity,
            });
        }
        if input.marks.is_empty() {
            let neutral = ArticulationGateProfile::neutral();
            return Ok(ResolvedNoteGate {
                note_id: input.note_id,
                start_tick: input.start_tick,
                nominal_duration_ticks: input.nominal_duration_ticks,
                gated_duration_ticks: input.nominal_duration_ticks,
                shortened_ticks: 0,
                applied_gate_ratio: neutral.gate_ratio,
                base_velocity: input.base_velocity,
                resolved_velocity: input.base_velocity,
                velocity_delta: 0,
                effective_marks: BTreeSet::new(),
            });
        }

        let has_staccato = input.marks.contains(&ArticulationMark::Staccato);
        let has_tenuto = input.marks.contains(&ArticulationMark::Tenuto);
        if has_staccato
            && has_tenuto
            && policy == ArticulationCombinationPolicy::RejectStaccatoTenutoConflict
        {
            return Err(ArticulationGateError::ConflictingMarks {
                note_id: input.note_id,
                first: ArticulationMark::Staccato.label_zh(),
                second: ArticulationMark::Tenuto.label_zh(),
            });
        }

        let mut ratios: Vec<f64> = Vec::with_capacity(input.marks.len());
        let mut combined_gain = 1.0_f64;
        let mut max_offset = 0_i16;
        let mut max_min_gate_ticks = 1_u64;
        let mut max_release_gap_ticks = 0_u64;
        let mut min_release_gap_ticks = u64::MAX;

        for mark in &input.marks {
            let Some(profile) = self.profiles.get(mark) else {
                return Err(ArticulationGateError::MissingProfile {
                    mark: mark.label_zh(),
                });
            };
            ratios.push(profile.gate_ratio);
            if profile.velocity_gain > combined_gain {
                combined_gain = profile.velocity_gain;
            }
            if profile.velocity_offset > max_offset {
                max_offset = profile.velocity_offset;
            }
            if profile.min_gate_ticks > max_min_gate_ticks {
                max_min_gate_ticks = profile.min_gate_ticks;
            }
            if profile.release_gap_ticks > max_release_gap_ticks {
                max_release_gap_ticks = profile.release_gap_ticks;
            }
            if profile.release_gap_ticks < min_release_gap_ticks {
                min_release_gap_ticks = profile.release_gap_ticks;
            }
        }

        let is_pair = has_staccato && has_tenuto;
        let applied_gate_ratio = self.combine_gate_ratios(&ratios, is_pair, policy);
        let applied_release_gap_ticks = match policy {
            ArticulationCombinationPolicy::LongestGateWins => min_release_gap_ticks,
            ArticulationCombinationPolicy::PortatoBlend if is_pair => {
                (min_release_gap_ticks + max_release_gap_ticks) / 2
            }
            ArticulationCombinationPolicy::ShortestGateWins
            | ArticulationCombinationPolicy::PortatoBlend
            | ArticulationCombinationPolicy::RejectStaccatoTenutoConflict => max_release_gap_ticks,
        };
        let raw_gated = ((input.nominal_duration_ticks as f64) * applied_gate_ratio).round() as u64;
        let gap_limited = input
            .nominal_duration_ticks
            .saturating_sub(applied_release_gap_ticks)
            .max(1);
        let scaled_min_gate = ((max_min_gate_ticks as u128) * (self.ppq as u128) / 960_u128) as u64;
        let floored = raw_gated
            .max(scaled_min_gate.min(input.nominal_duration_ticks))
            .max(1);
        let gated_duration_ticks = if applied_release_gap_ticks > 0 {
            floored.min(gap_limited).min(input.nominal_duration_ticks)
        } else {
            floored.min(input.nominal_duration_ticks)
        };
        let shortened_ticks = input
            .nominal_duration_ticks
            .saturating_sub(gated_duration_ticks);

        let gained_velocity = ((input.base_velocity as f64) * combined_gain).round() as i32;
        let with_offset = gained_velocity + (max_offset as i32);
        let resolved_velocity = if input.base_velocity == 0 {
            0
        } else {
            with_offset.clamp(self.min_velocity as i32, self.max_velocity as i32) as u8
        };
        let velocity_delta = (resolved_velocity as i16) - (input.base_velocity as i16);

        Ok(ResolvedNoteGate {
            note_id: input.note_id,
            start_tick: input.start_tick,
            nominal_duration_ticks: input.nominal_duration_ticks,
            gated_duration_ticks,
            shortened_ticks,
            applied_gate_ratio,
            base_velocity: input.base_velocity,
            resolved_velocity,
            velocity_delta,
            effective_marks: input.marks.clone(),
        })
    }

    fn combine_gate_ratios(
        &self,
        ratios: &[f64],
        is_staccato_tenuto_pair: bool,
        policy: ArticulationCombinationPolicy,
    ) -> f64 {
        let mut min_ratio = self.max_gate_ratio;
        let mut max_ratio = self.min_gate_ratio;
        for &r in ratios {
            if r < min_ratio {
                min_ratio = r;
            }
            if r > max_ratio {
                max_ratio = r;
            }
        }
        let chosen = match policy {
            ArticulationCombinationPolicy::ShortestGateWins => min_ratio,
            ArticulationCombinationPolicy::LongestGateWins => max_ratio,
            ArticulationCombinationPolicy::RejectStaccatoTenutoConflict => min_ratio,
            ArticulationCombinationPolicy::PortatoBlend => {
                if is_staccato_tenuto_pair {
                    let staccato_ratio = self
                        .profiles
                        .get(&ArticulationMark::Staccato)
                        .map_or(min_ratio, |p| p.gate_ratio);
                    let tenuto_ratio = self
                        .profiles
                        .get(&ArticulationMark::Tenuto)
                        .map_or(max_ratio, |p| p.gate_ratio);
                    ((staccato_ratio + tenuto_ratio) * 0.5).min(min_ratio.max(0.74))
                } else {
                    min_ratio
                }
            }
        };
        chosen.clamp(self.min_gate_ratio, self.max_gate_ratio)
    }

    pub fn resolve_sequence(
        &self,
        notes: &[NoteArticulationInput],
        policy: ArticulationCombinationPolicy,
    ) -> Result<Vec<ResolvedNoteGate>, ArticulationGateError> {
        let mut output = Vec::with_capacity(notes.len());
        for note in notes {
            output.push(self.resolve_note(note, policy)?);
        }
        Ok(output)
    }

    pub fn summarize(resolved: &[ResolvedNoteGate]) -> ArticulationGateSummary {
        let mut total_nominal_ticks = 0_u64;
        let mut total_gated_ticks = 0_u64;
        let mut total_shortened_ticks = 0_u64;
        let mut ratio_sum = 0.0_f64;
        let mut min_resolved_velocity = u8::MAX;
        let mut max_resolved_velocity = 0_u8;
        let mut mark_counts: BTreeMap<ArticulationMark, usize> = BTreeMap::new();

        for item in resolved {
            total_nominal_ticks = total_nominal_ticks.saturating_add(item.nominal_duration_ticks);
            total_gated_ticks = total_gated_ticks.saturating_add(item.gated_duration_ticks);
            total_shortened_ticks = total_shortened_ticks.saturating_add(item.shortened_ticks);
            ratio_sum += item.applied_gate_ratio;
            if item.resolved_velocity < min_resolved_velocity {
                min_resolved_velocity = item.resolved_velocity;
            }
            if item.resolved_velocity > max_resolved_velocity {
                max_resolved_velocity = item.resolved_velocity;
            }
            for mark in &item.effective_marks {
                let entry = mark_counts.entry(*mark).or_insert(0);
                *entry += 1;
            }
        }

        let note_count = resolved.len();
        let average_gate_ratio = if note_count == 0 {
            0.0
        } else {
            ratio_sum / (note_count as f64)
        };
        if note_count == 0 {
            min_resolved_velocity = 0;
        }

        ArticulationGateSummary {
            note_count,
            total_nominal_ticks,
            total_gated_ticks,
            total_shortened_ticks,
            average_gate_ratio,
            min_resolved_velocity,
            max_resolved_velocity,
            mark_counts,
        }
    }
}

#[cfg(test)]
mod tests;
