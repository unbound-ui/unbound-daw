use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_GAIN_DB: f64 = -60.0;
const MAX_GAIN_DB: f64 = 12.0;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 320.0;
const MIN_SAMPLE_RATE_HZ: u32 = 44100;
const MAX_SAMPLE_RATE_HZ: u32 = 192000;

#[derive(Debug, Clone, PartialEq)]
pub enum ClickSpecError {
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    GroupingSumMismatch {
        expected: u8,
        actual: u8,
    },
    EmptyGrouping,
    ZeroGroupingUnit,
    InvalidGainDb {
        label: String,
        gain_db: f64,
    },
    InvalidCountInBars {
        bars: u8,
    },
    InvalidTempoBpm {
        bpm: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidPan {
        pan: f64,
    },
    InvalidBusId {
        bus_id: String,
    },
    MissingBus {
        bus_id: String,
    },
    SelfRouting {
        bus_id: String,
    },
    RoutingCycle {
        bus_id: String,
    },
    FohLeakageDetected {
        source_bus: String,
        foh_bus: String,
        path: Vec<String>,
    },
    MissingFohBus,
    MissingIemGroup {
        group_id: String,
    },
    EmptyCuePrompt,
    DuplicateCueTriggerFrame {
        frame: u64,
    },
    GainExceedsSafetyCeiling {
        label: String,
        gain_db: f64,
        ceiling_db: f64,
    },
}

impl fmt::Display for ClickSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "非法拍号：{numerator}/{denominator}"),
            Self::GroupingSumMismatch { expected, actual } => {
                write!(f, "复合拍分组之和不匹配：期望 {expected}，实际 {actual}")
            }
            Self::EmptyGrouping => write!(f, "复合拍分组不能为空"),
            Self::ZeroGroupingUnit => write!(f, "复合拍分组单元不能为 0"),
            Self::InvalidGainDb { label, gain_db } => {
                write!(
                    f,
                    "增益值超出允许范围：{label} = {gain_db:.2} dB（允许范围 -60.0 至 12.0 dB）"
                )
            }
            Self::InvalidCountInBars { bars } => {
                write!(f, "预备拍小节数非法：{bars}（仅允许 1、2 或 4 小节）")
            }
            Self::InvalidTempoBpm { bpm } => {
                write!(
                    f,
                    "速度超出允许范围：{bpm:.2} BPM（允许范围 20.0 至 320.0 BPM）"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围：{sample_rate_hz} Hz（允许范围 44100 至 192000 Hz）"
                )
            }
            Self::InvalidPan { pan } => {
                write!(f, "声像值超出允许范围：{pan:.2}（允许范围 -1.0 至 1.0）")
            }
            Self::InvalidBusId { bus_id } => write!(f, "总线标识非法：'{bus_id}'"),
            Self::MissingBus { bus_id } => write!(f, "未找到总线：'{bus_id}'"),
            Self::SelfRouting { bus_id } => write!(f, "禁止总线自环路由：'{bus_id}'"),
            Self::RoutingCycle { bus_id } => write!(f, "检测到总线路由环路：'{bus_id}'"),
            Self::FohLeakageDetected {
                source_bus,
                foh_bus,
                path,
            } => write!(
                f,
                "检测到点击轨或语音提示泄露至主扩总线：源 '{source_bus}' -> FOH '{foh_bus}'，路径：{}",
                path.join(" -> ")
            ),
            Self::MissingFohBus => write!(f, "路由拓扑缺少 FOH 主输出总线"),
            Self::MissingIemGroup { group_id } => write!(f, "未找到耳返分组：'{group_id}'"),
            Self::EmptyCuePrompt => write!(f, "语音提示文本不能为空"),
            Self::DuplicateCueTriggerFrame { frame } => {
                write!(f, "检测到重复的语音提示触发采样点：{frame}")
            }
            Self::GainExceedsSafetyCeiling {
                label,
                gain_db,
                ceiling_db,
            } => write!(
                f,
                "耳返增益超出安全上限：{label} = {gain_db:.2} dB（上限 {ceiling_db:.2} dB）"
            ),
        }
    }
}

impl std::error::Error for ClickSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeatAccent {
    Downbeat,
    SecondaryAccent,
    RegularBeat,
    Subdivision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClickTimbre {
    Woodblock,
    Cowbell,
    ElectronicSine,
    Sidestick,
    Rimshot,
    VoiceSyllable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatLayerConfig {
    pub timbre: ClickTimbre,
    pub gain_db: f64,
    pub enabled: bool,
}

impl BeatLayerConfig {
    pub fn validate(&self, label: &str) -> Result<(), ClickSpecError> {
        validate_gain_db(label, self.gain_db)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClickSoundPalette {
    pub downbeat: BeatLayerConfig,
    pub secondary_accent: BeatLayerConfig,
    pub regular_beat: BeatLayerConfig,
    pub subdivision: BeatLayerConfig,
}

impl ClickSoundPalette {
    pub fn live_default() -> Self {
        Self {
            downbeat: BeatLayerConfig {
                timbre: ClickTimbre::Cowbell,
                gain_db: 0.0,
                enabled: true,
            },
            secondary_accent: BeatLayerConfig {
                timbre: ClickTimbre::Woodblock,
                gain_db: -3.0,
                enabled: true,
            },
            regular_beat: BeatLayerConfig {
                timbre: ClickTimbre::Sidestick,
                gain_db: -6.0,
                enabled: true,
            },
            subdivision: BeatLayerConfig {
                timbre: ClickTimbre::ElectronicSine,
                gain_db: -12.0,
                enabled: false,
            },
        }
    }

    pub fn layer_for(&self, accent: BeatAccent) -> &BeatLayerConfig {
        match accent {
            BeatAccent::Downbeat => &self.downbeat,
            BeatAccent::SecondaryAccent => &self.secondary_accent,
            BeatAccent::RegularBeat => &self.regular_beat,
            BeatAccent::Subdivision => &self.subdivision,
        }
    }

    pub fn validate(&self) -> Result<(), ClickSpecError> {
        self.downbeat.validate("强拍点击")?;
        self.secondary_accent.validate("次强拍点击")?;
        self.regular_beat.validate("常规拍点击")?;
        self.subdivision.validate("细分拍点击")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterPreset {
    FourFour,
    ThreeFour,
    SixEight,
    FiveEightTwoThree,
    FiveEightThreeTwo,
    SevenEightTwoTwoThree,
    SevenEightTwoThreeTwo,
    SevenEightThreeTwoTwo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompoundTimeSignature {
    pub numerator: u8,
    pub denominator: u8,
    pub grouping: Vec<u8>,
    pub subdivision_per_unit: u8,
}

impl CompoundTimeSignature {
    pub fn from_preset(preset: MeterPreset) -> Self {
        match preset {
            MeterPreset::FourFour => Self {
                numerator: 4,
                denominator: 4,
                grouping: vec![2, 2],
                subdivision_per_unit: 1,
            },
            MeterPreset::ThreeFour => Self {
                numerator: 3,
                denominator: 4,
                grouping: vec![3],
                subdivision_per_unit: 1,
            },
            MeterPreset::SixEight => Self {
                numerator: 6,
                denominator: 8,
                grouping: vec![3, 3],
                subdivision_per_unit: 1,
            },
            MeterPreset::FiveEightTwoThree => Self {
                numerator: 5,
                denominator: 8,
                grouping: vec![2, 3],
                subdivision_per_unit: 1,
            },
            MeterPreset::FiveEightThreeTwo => Self {
                numerator: 5,
                denominator: 8,
                grouping: vec![3, 2],
                subdivision_per_unit: 1,
            },
            MeterPreset::SevenEightTwoTwoThree => Self {
                numerator: 7,
                denominator: 8,
                grouping: vec![2, 2, 3],
                subdivision_per_unit: 1,
            },
            MeterPreset::SevenEightTwoThreeTwo => Self {
                numerator: 7,
                denominator: 8,
                grouping: vec![2, 3, 2],
                subdivision_per_unit: 1,
            },
            MeterPreset::SevenEightThreeTwoTwo => Self {
                numerator: 7,
                denominator: 8,
                grouping: vec![3, 2, 2],
                subdivision_per_unit: 1,
            },
        }
    }

    pub fn validate(&self) -> Result<(), ClickSpecError> {
        let valid_denom = matches!(self.denominator, 2 | 4 | 8 | 16);
        if self.numerator == 0 || !valid_denom || self.subdivision_per_unit == 0 {
            return Err(ClickSpecError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        if self.grouping.is_empty() {
            return Err(ClickSpecError::EmptyGrouping);
        }
        let mut sum: u16 = 0;
        for &unit in &self.grouping {
            if unit == 0 {
                return Err(ClickSpecError::ZeroGroupingUnit);
            }
            sum = sum.saturating_add(u16::from(unit));
        }
        if sum != u16::from(self.numerator) {
            return Err(ClickSpecError::GroupingSumMismatch {
                expected: self.numerator,
                actual: sum.min(u16::from(u8::MAX)) as u8,
            });
        }
        Ok(())
    }

    pub fn bar_step_accents(&self) -> Result<Vec<BeatAccent>, ClickSpecError> {
        self.validate()?;
        let mut steps = Vec::new();
        let mut is_first_group = true;
        for &group_size in &self.grouping {
            for unit_idx in 0..group_size {
                let accent = if is_first_group && unit_idx == 0 {
                    BeatAccent::Downbeat
                } else if unit_idx == 0 {
                    BeatAccent::SecondaryAccent
                } else {
                    BeatAccent::RegularBeat
                };
                steps.push(accent);
                for _ in 1..self.subdivision_per_unit {
                    steps.push(BeatAccent::Subdivision);
                }
            }
            is_first_group = false;
        }
        Ok(steps)
    }

    pub fn steps_per_bar(&self) -> Result<usize, ClickSpecError> {
        self.validate()?;
        Ok(usize::from(self.numerator) * usize::from(self.subdivision_per_unit))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CountInBars {
    One,
    Two,
    Four,
}

impl CountInBars {
    pub fn from_u8(bars: u8) -> Result<Self, ClickSpecError> {
        match bars {
            1 => Ok(Self::One),
            2 => Ok(Self::Two),
            4 => Ok(Self::Four),
            other => Err(ClickSpecError::InvalidCountInBars { bars: other }),
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Four => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CueVoiceKind {
    CountNumber,
    SectionAlert,
    DownbeatLock,
    StartSignal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTrigger {
    pub bar_index: u8,
    pub beat_index: u8,
    pub accent: BeatAccent,
    pub kind: CueVoiceKind,
    pub prompt: String,
    pub frame_offset: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountInSpec {
    pub bars: CountInBars,
    pub tempo_bpm: f64,
    pub sample_rate_hz: u32,
    pub meter: CompoundTimeSignature,
    pub pre_roll_frames: u64,
    pub voice_gain_db: f64,
}

impl CountInSpec {
    pub fn validate(&self) -> Result<(), ClickSpecError> {
        if !self.tempo_bpm.is_finite()
            || self.tempo_bpm < MIN_TEMPO_BPM
            || self.tempo_bpm > MAX_TEMPO_BPM
        {
            return Err(ClickSpecError::InvalidTempoBpm {
                bpm: self.tempo_bpm,
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ClickSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        self.meter.validate()?;
        validate_gain_db("语音提示", self.voice_gain_db)?;
        Ok(())
    }

    pub fn frames_per_step(&self) -> Result<f64, ClickSpecError> {
        self.validate()?;
        let seconds_per_quarter = 60.0 / self.tempo_bpm;
        let beat_scale = 4.0 / f64::from(self.meter.denominator);
        let seconds_per_unit = seconds_per_quarter * beat_scale;
        let seconds_per_step = seconds_per_unit / f64::from(self.meter.subdivision_per_unit);
        Ok(seconds_per_step * f64::from(self.sample_rate_hz))
    }

    pub fn total_count_in_frames(&self) -> Result<u64, ClickSpecError> {
        let step_frames = self.frames_per_step()?;
        let steps_per_bar = self.meter.steps_per_bar()? as f64;
        let total = step_frames * steps_per_bar * f64::from(self.bars.as_u8());
        Ok(total.round() as u64)
    }

    pub fn song_start_frame(&self) -> Result<u64, ClickSpecError> {
        Ok(self
            .pre_roll_frames
            .saturating_add(self.total_count_in_frames()?))
    }

    pub fn build_trigger_schedule(
        &self,
        section_label: &str,
    ) -> Result<Vec<CueTrigger>, ClickSpecError> {
        let trimmed = section_label.trim();
        if trimmed.is_empty() {
            return Err(ClickSpecError::EmptyCuePrompt);
        }
        self.validate()?;
        let accents = self.meter.bar_step_accents()?;
        let step_frames = self.frames_per_step()?;
        let bar_count = self.bars.as_u8();
        let steps_per_bar = accents.len();
        let mut triggers = Vec::new();
        let mut seen_frames = BTreeSet::new();

        for bar_idx in 0..bar_count {
            let mut beat_counter: u8 = 0;
            for (step_idx, &accent) in accents.iter().enumerate() {
                if accent == BeatAccent::Subdivision {
                    continue;
                }
                beat_counter = beat_counter.saturating_add(1);
                let global_step = usize::from(bar_idx) * steps_per_bar + step_idx;
                let frame_offset = self
                    .pre_roll_frames
                    .saturating_add((step_frames * global_step as f64).round() as u64);
                if !seen_frames.insert(frame_offset) {
                    return Err(ClickSpecError::DuplicateCueTriggerFrame {
                        frame: frame_offset,
                    });
                }

                let is_first_bar = bar_idx == 0;
                let is_last_bar = bar_idx + 1 == bar_count;
                let (kind, prompt) = if is_first_bar && beat_counter == 1 {
                    (CueVoiceKind::SectionAlert, format!("{trimmed} 预备"))
                } else if is_last_bar && beat_counter == self.meter.numerator {
                    (CueVoiceKind::StartSignal, format!("{beat_counter} 进"))
                } else if accent == BeatAccent::Downbeat {
                    (
                        CueVoiceKind::DownbeatLock,
                        format!("第{}小节 强拍", bar_idx + 1),
                    )
                } else {
                    (CueVoiceKind::CountNumber, format!("{beat_counter}"))
                };

                triggers.push(CueTrigger {
                    bar_index: bar_idx + 1,
                    beat_index: beat_counter,
                    accent,
                    kind,
                    prompt,
                    frame_offset,
                });
            }
        }
        Ok(triggers)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusRole {
    ClickTrack,
    VoiceCue,
    IemSubgroup,
    UtilityAux,
    FohMain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingBus {
    pub id: String,
    pub role: BusRole,
    pub sends: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RoutingTopology {
    pub buses: BTreeMap<String, RoutingBus>,
}

impl RoutingTopology {
    pub fn new() -> Self {
        Self {
            buses: BTreeMap::new(),
        }
    }

    pub fn register_bus(&mut self, id: &str, role: BusRole) -> Result<(), ClickSpecError> {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return Err(ClickSpecError::InvalidBusId {
                bus_id: id.to_string(),
            });
        }
        self.buses.insert(
            trimmed.to_string(),
            RoutingBus {
                id: trimmed.to_string(),
                role,
                sends: BTreeSet::new(),
            },
        );
        Ok(())
    }

    pub fn connect_send(&mut self, from_bus: &str, to_bus: &str) -> Result<(), ClickSpecError> {
        if !self.buses.contains_key(from_bus) {
            return Err(ClickSpecError::MissingBus {
                bus_id: from_bus.to_string(),
            });
        }
        if !self.buses.contains_key(to_bus) {
            return Err(ClickSpecError::MissingBus {
                bus_id: to_bus.to_string(),
            });
        }
        if from_bus == to_bus {
            return Err(ClickSpecError::SelfRouting {
                bus_id: from_bus.to_string(),
            });
        }
        if let Some(bus) = self.buses.get_mut(from_bus) {
            bus.sends.insert(to_bus.to_string());
        }
        Ok(())
    }

    pub fn reachable_from(&self, source_bus: &str) -> Result<BTreeSet<String>, ClickSpecError> {
        if !self.buses.contains_key(source_bus) {
            return Err(ClickSpecError::MissingBus {
                bus_id: source_bus.to_string(),
            });
        }
        let mut visited = BTreeSet::new();
        let mut stack = vec![source_bus.to_string()];
        while let Some(current) = stack.pop() {
            if let Some(bus) = self.buses.get(&current) {
                for next in &bus.sends {
                    if visited.insert(next.clone()) {
                        stack.push(next.clone());
                    }
                }
            }
        }
        Ok(visited)
    }

    pub fn validate_hard_isolation(&self) -> Result<(), ClickSpecError> {
        let has_foh = self.buses.values().any(|b| b.role == BusRole::FohMain);
        if !has_foh {
            return Err(ClickSpecError::MissingFohBus);
        }

        for bus in self.buses.values() {
            for target in &bus.sends {
                if !self.buses.contains_key(target) {
                    return Err(ClickSpecError::MissingBus {
                        bus_id: target.clone(),
                    });
                }
                if target == &bus.id {
                    return Err(ClickSpecError::SelfRouting {
                        bus_id: bus.id.clone(),
                    });
                }
            }
        }

        let mut visit_state: BTreeMap<String, u8> = BTreeMap::new();
        let bus_ids: Vec<String> = self.buses.keys().cloned().collect();
        for id in &bus_ids {
            if visit_state.get(id).copied().unwrap_or(0) == 0 {
                self.dfs_cycle_check(id, &mut visit_state)?;
            }
        }

        for bus in self.buses.values() {
            if bus.role == BusRole::ClickTrack || bus.role == BusRole::VoiceCue {
                let mut path = vec![bus.id.clone()];
                let mut visited = BTreeSet::new();
                visited.insert(bus.id.clone());
                self.dfs_foh_leak(&bus.id, &bus.id, &mut path, &mut visited)?;
            }
        }

        Ok(())
    }

    fn dfs_cycle_check(
        &self,
        node: &str,
        state: &mut BTreeMap<String, u8>,
    ) -> Result<(), ClickSpecError> {
        state.insert(node.to_string(), 1);
        if let Some(bus) = self.buses.get(node) {
            for next in &bus.sends {
                let next_state = state.get(next).copied().unwrap_or(0);
                if next_state == 1 {
                    return Err(ClickSpecError::RoutingCycle {
                        bus_id: next.clone(),
                    });
                }
                if next_state == 0 {
                    self.dfs_cycle_check(next, state)?;
                }
            }
        }
        state.insert(node.to_string(), 2);
        Ok(())
    }

    fn dfs_foh_leak(
        &self,
        source_bus: &str,
        current: &str,
        path: &mut Vec<String>,
        visited: &mut BTreeSet<String>,
    ) -> Result<(), ClickSpecError> {
        if let Some(bus) = self.buses.get(current) {
            for next in &bus.sends {
                if let Some(target_bus) = self.buses.get(next) {
                    if target_bus.role == BusRole::FohMain {
                        let mut leak_path = path.clone();
                        leak_path.push(next.clone());
                        return Err(ClickSpecError::FohLeakageDetected {
                            source_bus: source_bus.to_string(),
                            foh_bus: next.clone(),
                            path: leak_path,
                        });
                    }
                    if visited.insert(next.clone()) {
                        path.push(next.clone());
                        self.dfs_foh_leak(source_bus, next, path, visited)?;
                        path.pop();
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemGroupMix {
    pub group_id: String,
    pub click_gain_db: f64,
    pub cue_gain_db: f64,
    pub pan: f64,
    pub muted: bool,
    pub solo: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemGainMatrix {
    pub safety_ceiling_db: f64,
    pub groups: BTreeMap<String, IemGroupMix>,
}

impl IemGainMatrix {
    pub fn new(safety_ceiling_db: f64) -> Result<Self, ClickSpecError> {
        validate_gain_db("耳返安全上限", safety_ceiling_db)?;
        Ok(Self {
            safety_ceiling_db,
            groups: BTreeMap::new(),
        })
    }

    pub fn set_group(&mut self, mix: IemGroupMix) -> Result<(), ClickSpecError> {
        self.validate_group(&mix)?;
        self.groups.insert(mix.group_id.clone(), mix);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), ClickSpecError> {
        validate_gain_db("耳返安全上限", self.safety_ceiling_db)?;
        for mix in self.groups.values() {
            self.validate_group(mix)?;
        }
        Ok(())
    }

    fn validate_group(&self, mix: &IemGroupMix) -> Result<(), ClickSpecError> {
        if mix.group_id.trim().is_empty() {
            return Err(ClickSpecError::InvalidBusId {
                bus_id: mix.group_id.clone(),
            });
        }
        validate_gain_db(&format!("{}:click", mix.group_id), mix.click_gain_db)?;
        validate_gain_db(&format!("{}:cue", mix.group_id), mix.cue_gain_db)?;
        if mix.click_gain_db > self.safety_ceiling_db {
            return Err(ClickSpecError::GainExceedsSafetyCeiling {
                label: format!("{}:click", mix.group_id),
                gain_db: mix.click_gain_db,
                ceiling_db: self.safety_ceiling_db,
            });
        }
        if mix.cue_gain_db > self.safety_ceiling_db {
            return Err(ClickSpecError::GainExceedsSafetyCeiling {
                label: format!("{}:cue", mix.group_id),
                gain_db: mix.cue_gain_db,
                ceiling_db: self.safety_ceiling_db,
            });
        }
        if !mix.pan.is_finite() || mix.pan < -1.0 || mix.pan > 1.0 {
            return Err(ClickSpecError::InvalidPan { pan: mix.pan });
        }
        Ok(())
    }

    pub fn active_group_ids(&self) -> BTreeSet<String> {
        let any_solo = self.groups.values().any(|g| g.solo && !g.muted);
        let mut active = BTreeSet::new();
        for (id, mix) in &self.groups {
            if mix.muted {
                continue;
            }
            if any_solo && !mix.solo {
                continue;
            }
            active.insert(id.clone());
        }
        active
    }

    pub fn effective_click_linear(&self, group_id: &str) -> Result<f64, ClickSpecError> {
        let mix = self
            .groups
            .get(group_id)
            .ok_or_else(|| ClickSpecError::MissingIemGroup {
                group_id: group_id.to_string(),
            })?;
        if !self.active_group_ids().contains(group_id) {
            return Ok(0.0);
        }
        Ok(db_to_linear(mix.click_gain_db))
    }

    pub fn effective_cue_linear(&self, group_id: &str) -> Result<f64, ClickSpecError> {
        let mix = self
            .groups
            .get(group_id)
            .ok_or_else(|| ClickSpecError::MissingIemGroup {
                group_id: group_id.to_string(),
            })?;
        if !self.active_group_ids().contains(group_id) {
            return Ok(0.0);
        }
        Ok(db_to_linear(mix.cue_gain_db))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClickTrackSpec {
    pub palette: ClickSoundPalette,
    pub count_in: CountInSpec,
    pub routing: RoutingTopology,
    pub iem_matrix: IemGainMatrix,
}

impl ClickTrackSpec {
    pub fn validate_all(&self) -> Result<(), ClickSpecError> {
        self.palette.validate()?;
        self.count_in.validate()?;
        self.routing.validate_hard_isolation()?;
        self.iem_matrix.validate()?;
        Ok(())
    }
}

pub fn db_to_linear(gain_db: f64) -> f64 {
    10.0_f64.powf(gain_db / 20.0)
}

fn validate_gain_db(label: &str, gain_db: f64) -> Result<(), ClickSpecError> {
    if !gain_db.is_finite() || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
        return Err(ClickSpecError::InvalidGainDb {
            label: label.to_string(),
            gain_db,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
