use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const BEAT_QUANTUM: f64 = 1_000_000.0;
const MIDI_CC_EXPRESSION: u8 = 11;
const MIN_EPSILON: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DynamicMark {
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
}

impl DynamicMark {
    pub fn all() -> [Self; 8] {
        [
            Self::Ppp,
            Self::Pp,
            Self::P,
            Self::Mp,
            Self::Mf,
            Self::F,
            Self::Ff,
            Self::Fff,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Ppp => "ppp",
            Self::Pp => "pp",
            Self::P => "p",
            Self::Mp => "mp",
            Self::Mf => "mf",
            Self::F => "f",
            Self::Ff => "ff",
            Self::Fff => "fff",
        }
    }

    pub fn level(self) -> u8 {
        match self {
            Self::Ppp => 0,
            Self::Pp => 1,
            Self::P => 2,
            Self::Mp => 3,
            Self::Mf => 4,
            Self::F => 5,
            Self::Ff => 6,
            Self::Fff => 7,
        }
    }

    pub fn base_velocity(self) -> u8 {
        match self {
            Self::Ppp => 16,
            Self::Pp => 33,
            Self::P => 49,
            Self::Mp => 64,
            Self::Mf => 80,
            Self::F => 96,
            Self::Ff => 112,
            Self::Fff => 127,
        }
    }

    pub fn base_cc11(self) -> u8 {
        match self {
            Self::Ppp => 24,
            Self::Pp => 40,
            Self::P => 56,
            Self::Mp => 72,
            Self::Mf => 88,
            Self::F => 104,
            Self::Ff => 116,
            Self::Fff => 127,
        }
    }

    pub fn from_code(code: &str) -> Result<Self, DynamicSpecError> {
        match code.trim().to_ascii_lowercase().as_str() {
            "ppp" => Ok(Self::Ppp),
            "pp" => Ok(Self::Pp),
            "p" => Ok(Self::P),
            "mp" => Ok(Self::Mp),
            "mf" => Ok(Self::Mf),
            "f" => Ok(Self::F),
            "ff" => Ok(Self::Ff),
            "fff" => Ok(Self::Fff),
            _ => Err(DynamicSpecError::UnknownDynamicCode(code.to_string())),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HairpinKind {
    Crescendo,
    Decrescendo,
}

impl HairpinKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Crescendo => "渐强",
            Self::Decrescendo => "渐弱",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlopeCurve {
    Linear,
    EaseIn,
    EaseOut,
    SCurve,
    Exponential,
}

impl SlopeCurve {
    pub fn sample(self, t: f64) -> f64 {
        let clamped = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::Linear => clamped,
            Self::EaseIn => clamped * clamped,
            Self::EaseOut => 1.0 - (1.0 - clamped) * (1.0 - clamped),
            Self::SCurve => clamped * clamped * (3.0 - 2.0 * clamped),
            Self::Exponential => {
                let k = 2.5_f64;
                ((k * clamped).exp() - 1.0) / (k.exp() - 1.0)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HairpinSpec {
    pub id: u32,
    pub kind: HairpinKind,
    pub start_beat: f64,
    pub end_beat: f64,
    pub start_dynamic: DynamicMark,
    pub end_dynamic: DynamicMark,
    pub curve: SlopeCurve,
}

impl HairpinSpec {
    pub fn validate(&self) -> Result<(), DynamicSpecError> {
        if !self.start_beat.is_finite() || !self.end_beat.is_finite() {
            return Err(DynamicSpecError::NonFiniteBeat);
        }
        if self.start_beat < 0.0 || self.end_beat <= self.start_beat {
            return Err(DynamicSpecError::InvalidBeatRange);
        }
        match self.kind {
            HairpinKind::Crescendo => {
                if self.end_dynamic.level() <= self.start_dynamic.level() {
                    return Err(DynamicSpecError::HairpinDirectionMismatch);
                }
            }
            HairpinKind::Decrescendo => {
                if self.end_dynamic.level() >= self.start_dynamic.level() {
                    return Err(DynamicSpecError::HairpinDirectionMismatch);
                }
            }
        }
        Ok(())
    }

    pub fn duration_beats(&self) -> f64 {
        (self.end_beat - self.start_beat).max(0.0)
    }

    pub fn velocity_slope_per_beat(&self) -> Result<f64, DynamicSpecError> {
        self.validate()?;
        let delta = f64::from(self.end_dynamic.base_velocity())
            - f64::from(self.start_dynamic.base_velocity());
        Ok(delta / self.duration_beats())
    }

    pub fn cc11_slope_per_beat(&self) -> Result<f64, DynamicSpecError> {
        self.validate()?;
        let delta =
            f64::from(self.end_dynamic.base_cc11()) - f64::from(self.start_dynamic.base_cc11());
        Ok(delta / self.duration_beats())
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.start_beat < other.end_beat - MIN_EPSILON
            && other.start_beat < self.end_beat - MIN_EPSILON
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VelocityMappingConfig {
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub min_cc11: u8,
    pub max_cc11: u8,
    pub cc11_resolution_steps: u32,
    pub velocity_offset: i16,
    pub cc11_offset: i16,
}

impl Default for VelocityMappingConfig {
    fn default() -> Self {
        Self {
            min_velocity: 1,
            max_velocity: 127,
            min_cc11: 0,
            max_cc11: 127,
            cc11_resolution_steps: 16,
            velocity_offset: 0,
            cc11_offset: 0,
        }
    }
}

impl VelocityMappingConfig {
    pub fn validate(&self) -> Result<(), DynamicSpecError> {
        if self.min_velocity < 1 || self.max_velocity > 127 || self.min_velocity > self.max_velocity
        {
            return Err(DynamicSpecError::InvalidVelocityBounds);
        }
        if self.max_cc11 > 127 || self.min_cc11 > self.max_cc11 {
            return Err(DynamicSpecError::InvalidCc11Bounds);
        }
        if self.cc11_resolution_steps == 0 || self.cc11_resolution_steps > 256 {
            return Err(DynamicSpecError::InvalidResolutionSteps);
        }
        Ok(())
    }

    pub fn map_velocity(&self, raw: f64) -> u8 {
        let base = if raw.is_finite() {
            raw.round() as i32
        } else {
            i32::from(self.min_velocity)
        };
        let shifted = base + i32::from(self.velocity_offset);
        shifted.clamp(i32::from(self.min_velocity), i32::from(self.max_velocity)) as u8
    }

    pub fn map_cc11(&self, raw: f64) -> u8 {
        let base = if raw.is_finite() {
            raw.round() as i32
        } else {
            i32::from(self.min_cc11)
        };
        let shifted = base + i32::from(self.cc11_offset);
        shifted.clamp(i32::from(self.min_cc11), i32::from(self.max_cc11)) as u8
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DynamicPoint {
    pub beat: f64,
    pub velocity: u8,
    pub cc11: u8,
    pub normalized: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cc11AutomationEvent {
    pub beat: f64,
    pub controller: u8,
    pub value: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DynamicSpecError {
    InvalidBeatRange,
    NonFiniteBeat,
    HairpinDirectionMismatch,
    UnknownDynamicCode(String),
    InvalidVelocityBounds,
    InvalidCc11Bounds,
    InvalidResolutionSteps,
    DuplicateHairpinId(u32),
    OverlappingHairpins { first_id: u32, second_id: u32 },
    EmptyTrack,
}

impl fmt::Display for DynamicSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBeatRange => write!(f, "起止拍点范围无效：起始拍点须非负且小于结束拍点"),
            Self::NonFiniteBeat => write!(f, "拍点数值必须为有限实数"),
            Self::HairpinDirectionMismatch => {
                write!(f, "楔形线方向与起止力度记号不匹配")
            }
            Self::UnknownDynamicCode(code) => {
                write!(f, "未知的力度记号代码：{code}")
            }
            Self::InvalidVelocityBounds => {
                write!(f, "力度映射范围无效：须满足 1 <= 最小值 <= 最大值 <= 127")
            }
            Self::InvalidCc11Bounds => {
                write!(
                    f,
                    "CC11 表情映射范围无效：须满足 0 <= 最小值 <= 最大值 <= 127"
                )
            }
            Self::InvalidResolutionSteps => {
                write!(f, "CC11 每拍采样步数无效：须位于 1 到 256 之间")
            }
            Self::DuplicateHairpinId(id) => {
                write!(f, "楔形线编号重复：{id}")
            }
            Self::OverlappingHairpins {
                first_id,
                second_id,
            } => {
                write!(f, "楔形线拍点区间重叠：{first_id} 与 {second_id}")
            }
            Self::EmptyTrack => write!(f, "力度轨为空：缺少可用的力度记号或楔形线"),
        }
    }
}

impl std::error::Error for DynamicSpecError {}

pub struct DynamicTrackSpec {
    marks: BTreeMap<u64, DynamicMark>,
    hairpins: BTreeMap<u32, HairpinSpec>,
    config: VelocityMappingConfig,
}

impl DynamicTrackSpec {
    pub fn new(config: VelocityMappingConfig) -> Result<Self, DynamicSpecError> {
        config.validate()?;
        Ok(Self {
            marks: BTreeMap::new(),
            hairpins: BTreeMap::new(),
            config,
        })
    }

    pub fn config(&self) -> &VelocityMappingConfig {
        &self.config
    }

    pub fn add_mark(&mut self, beat: f64, mark: DynamicMark) -> Result<(), DynamicSpecError> {
        let key = beat_to_key(beat)?;
        self.marks.insert(key, mark);
        Ok(())
    }

    pub fn add_hairpin(&mut self, hairpin: HairpinSpec) -> Result<(), DynamicSpecError> {
        hairpin.validate()?;
        if self.hairpins.contains_key(&hairpin.id) {
            return Err(DynamicSpecError::DuplicateHairpinId(hairpin.id));
        }
        for existing in self.hairpins.values() {
            if existing.overlaps(&hairpin) {
                return Err(DynamicSpecError::OverlappingHairpins {
                    first_id: existing.id,
                    second_id: hairpin.id,
                });
            }
        }
        self.hairpins.insert(hairpin.id, hairpin);
        Ok(())
    }

    pub fn evaluate_at(&self, beat: f64) -> Result<DynamicPoint, DynamicSpecError> {
        if !beat.is_finite() || beat < 0.0 {
            return Err(DynamicSpecError::InvalidBeatRange);
        }
        if self.marks.is_empty() && self.hairpins.is_empty() {
            return Err(DynamicSpecError::EmptyTrack);
        }
        for hairpin in self.hairpins.values() {
            if beat >= hairpin.start_beat - MIN_EPSILON && beat <= hairpin.end_beat + MIN_EPSILON {
                return interpolate_hairpin(hairpin, beat, &self.config);
            }
        }
        let target_key = beat_to_key(beat)?;
        let active_mark = self
            .marks
            .range(..=target_key)
            .next_back()
            .map(|(_, mark)| *mark)
            .or_else(|| self.marks.values().next().copied())
            .or_else(|| self.hairpins.values().next().map(|h| h.start_dynamic))
            .ok_or(DynamicSpecError::EmptyTrack)?;
        let vel = self
            .config
            .map_velocity(f64::from(active_mark.base_velocity()));
        let cc11 = self.config.map_cc11(f64::from(active_mark.base_cc11()));
        Ok(DynamicPoint {
            beat,
            velocity: vel,
            cc11,
            normalized: f64::from(vel) / 127.0,
        })
    }

    pub fn sample_cc11_curve(
        &self,
        start_beat: f64,
        end_beat: f64,
    ) -> Result<Vec<Cc11AutomationEvent>, DynamicSpecError> {
        if !start_beat.is_finite() || !end_beat.is_finite() {
            return Err(DynamicSpecError::NonFiniteBeat);
        }
        if start_beat < 0.0 || end_beat <= start_beat {
            return Err(DynamicSpecError::InvalidBeatRange);
        }
        self.config.validate()?;
        let duration = end_beat - start_beat;
        let total_steps =
            ((duration * f64::from(self.config.cc11_resolution_steps)).ceil() as usize).max(1);
        let mut events = Vec::with_capacity(total_steps + 1);
        for index in 0..=total_steps {
            let ratio = (index as f64) / (total_steps as f64);
            let beat = start_beat + duration * ratio;
            let point = self.evaluate_at(beat)?;
            events.push(Cc11AutomationEvent {
                beat,
                controller: MIDI_CC_EXPRESSION,
                value: point.cc11,
            });
        }
        Ok(events)
    }

    pub fn summarize_dynamic_usage(&self) -> BTreeMap<DynamicMark, usize> {
        let mut counts = BTreeMap::new();
        for mark in self.marks.values() {
            *counts.entry(*mark).or_insert(0) += 1;
        }
        for hairpin in self.hairpins.values() {
            *counts.entry(hairpin.start_dynamic).or_insert(0) += 1;
            *counts.entry(hairpin.end_dynamic).or_insert(0) += 1;
        }
        counts
    }

    pub fn affected_hairpin_ids(&self) -> BTreeSet<u32> {
        self.hairpins.keys().copied().collect()
    }
}

pub fn interpolate_hairpin(
    hairpin: &HairpinSpec,
    beat: f64,
    config: &VelocityMappingConfig,
) -> Result<DynamicPoint, DynamicSpecError> {
    hairpin.validate()?;
    config.validate()?;
    if !beat.is_finite() {
        return Err(DynamicSpecError::NonFiniteBeat);
    }
    let duration = hairpin.duration_beats();
    let raw_t = ((beat - hairpin.start_beat) / duration).clamp(0.0, 1.0);
    let curved = hairpin.curve.sample(raw_t);
    let v_start = f64::from(hairpin.start_dynamic.base_velocity());
    let v_end = f64::from(hairpin.end_dynamic.base_velocity());
    let c_start = f64::from(hairpin.start_dynamic.base_cc11());
    let c_end = f64::from(hairpin.end_dynamic.base_cc11());
    let raw_vel = v_start + (v_end - v_start) * curved;
    let raw_cc11 = c_start + (c_end - c_start) * curved;
    let velocity = config.map_velocity(raw_vel);
    let cc11 = config.map_cc11(raw_cc11);
    Ok(DynamicPoint {
        beat: beat.clamp(hairpin.start_beat, hairpin.end_beat),
        velocity,
        cc11,
        normalized: f64::from(velocity) / 127.0,
    })
}

pub fn build_cc11_events(
    hairpin: &HairpinSpec,
    config: &VelocityMappingConfig,
) -> Result<Vec<Cc11AutomationEvent>, DynamicSpecError> {
    hairpin.validate()?;
    config.validate()?;
    let duration = hairpin.duration_beats();
    let total_steps = ((duration * f64::from(config.cc11_resolution_steps)).ceil() as usize).max(1);
    let mut events = Vec::with_capacity(total_steps + 1);
    for index in 0..=total_steps {
        let ratio = (index as f64) / (total_steps as f64);
        let beat = hairpin.start_beat + duration * ratio;
        let point = interpolate_hairpin(hairpin, beat, config)?;
        events.push(Cc11AutomationEvent {
            beat: point.beat,
            controller: MIDI_CC_EXPRESSION,
            value: point.cc11,
        });
    }
    Ok(events)
}

pub fn default_mark_velocity_table() -> BTreeMap<DynamicMark, u8> {
    let mut table = BTreeMap::new();
    for mark in DynamicMark::all() {
        table.insert(mark, mark.base_velocity());
    }
    table
}

pub fn default_mark_cc11_table() -> BTreeMap<DynamicMark, u8> {
    let mut table = BTreeMap::new();
    for mark in DynamicMark::all() {
        table.insert(mark, mark.base_cc11());
    }
    table
}

fn beat_to_key(beat: f64) -> Result<u64, DynamicSpecError> {
    if !beat.is_finite() {
        return Err(DynamicSpecError::NonFiniteBeat);
    }
    if beat < 0.0 {
        return Err(DynamicSpecError::InvalidBeatRange);
    }
    Ok((beat * BEAT_QUANTUM).round() as u64)
}

#[cfg(test)]
mod tests;
