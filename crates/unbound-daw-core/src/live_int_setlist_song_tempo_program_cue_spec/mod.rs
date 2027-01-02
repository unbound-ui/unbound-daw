use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 320.0;
const MAX_SONGS_PER_SETLIST: usize = 128;
const MAX_CUE_POINTS_PER_SONG: usize = 64;
const MAX_TRANSITION_MS: u32 = 30_000;
const MAX_TRANSITION_BEATS: u16 = 64;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA_BYTE: u8 = 127;
const DEFAULT_BPM_TOLERANCE: f64 = 0.01;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetlistCueSpecError {
    InvalidSongId(String),
    DuplicateSongId(String),
    InvalidSongTitle(String),
    SetlistCapacityExceeded {
        current: usize,
        max: usize,
    },
    SongNotFound(String),
    InvalidTempoBpm(String),
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidTransitionDurationMs {
        value: u32,
        max: u32,
    },
    InvalidTransitionBeats {
        beats: u16,
        max: u16,
    },
    InvalidMidiChannel(u8),
    InvalidMidiDataByte {
        field: String,
        value: u8,
    },
    DuplicateProgramBinding {
        channel: u8,
        bank_msb: u8,
        bank_lsb: u8,
        program: u8,
    },
    CuePointCapacityExceeded {
        song_id: String,
        max: usize,
    },
    InvalidCuePointId(String),
    DuplicateCuePointId {
        song_id: String,
        cue_id: String,
    },
    InvalidCuePosition {
        bar: u32,
        beat: u8,
        numerator: u8,
    },
    InvalidProgress(String),
    EmptySetlist,
    NoActiveSong,
}

impl fmt::Display for SetlistCueSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSongId(id) => write!(f, "曲目编号无效：{id}"),
            Self::DuplicateSongId(id) => write!(f, "曲目编号重复：{id}"),
            Self::InvalidSongTitle(id) => write!(f, "曲目标题不能为空：{id}"),
            Self::SetlistCapacityExceeded { current, max } => {
                write!(f, "曲目单已达上限：当前 {current}，最大 {max}")
            }
            Self::SongNotFound(id) => write!(f, "未找到曲目：{id}"),
            Self::InvalidTempoBpm(detail) => write!(f, "速度 BPM 无效：{detail}"),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号无效：{numerator}/{denominator}"),
            Self::InvalidTransitionDurationMs { value, max } => {
                write!(f, "过渡时长毫秒数超出范围：{value}，最大 {max}")
            }
            Self::InvalidTransitionBeats { beats, max } => {
                write!(f, "过渡拍数超出范围：{beats}，最大 {max}")
            }
            Self::InvalidMidiChannel(ch) => write!(f, "MIDI 通道超出范围（0..=15）：{ch}"),
            Self::InvalidMidiDataByte { field, value } => {
                write!(f, "MIDI 数据字节 {field} 超出范围（0..=127）：{value}")
            }
            Self::DuplicateProgramBinding {
                channel,
                bank_msb,
                bank_lsb,
                program,
            } => write!(
                f,
                "外部 Program Change 地址重复绑定：通道 {channel}，Bank {bank_msb}/{bank_lsb}，音色号 {program}"
            ),
            Self::CuePointCapacityExceeded { song_id, max } => {
                write!(f, "曲目 {song_id} 的标记点已达上限：{max}")
            }
            Self::InvalidCuePointId(id) => write!(f, "标记点编号无效：{id}"),
            Self::DuplicateCuePointId { song_id, cue_id } => {
                write!(f, "曲目 {song_id} 存在重复标记点：{cue_id}")
            }
            Self::InvalidCuePosition {
                bar,
                beat,
                numerator,
            } => write!(
                f,
                "标记点位置无效：第 {bar} 小节第 {beat} 拍（每小节 {numerator} 拍）"
            ),
            Self::InvalidProgress(detail) => write!(f, "过渡进度值无效：{detail}"),
            Self::EmptySetlist => write!(f, "曲目单为空，无法执行切换"),
            Self::NoActiveSong => write!(f, "当前没有激活的曲目"),
        }
    }
}

impl std::error::Error for SetlistCueSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TempoRampCurve {
    Linear,
    EaseIn,
    EaseOut,
    SmoothStep,
    Instant,
}

impl TempoRampCurve {
    pub fn apply(self, raw_progress: f64) -> f64 {
        let t = raw_progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseIn => t * t,
            Self::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            Self::SmoothStep => t * t * (3.0 - 2.0 * t),
            Self::Instant => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::EaseIn => "缓入",
            Self::EaseOut => "缓出",
            Self::SmoothStep => "平滑阶跃",
            Self::Instant => "瞬时切换",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionUnit {
    Milliseconds(u32),
    Beats(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionTriggerMode {
    Immediate,
    QuantizedBar,
    EndOfSection,
    ManualArmOnly,
}

impl TransitionTriggerMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即触发",
            Self::QuantizedBar => "小节量化",
            Self::EndOfSection => "段落结束",
            Self::ManualArmOnly => "仅手动预置",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoTransitionSpec {
    pub curve: TempoRampCurve,
    pub duration: TransitionUnit,
    pub trigger: TransitionTriggerMode,
}

impl TempoTransitionSpec {
    pub fn instant() -> Self {
        Self {
            curve: TempoRampCurve::Instant,
            duration: TransitionUnit::Milliseconds(0),
            trigger: TransitionTriggerMode::Immediate,
        }
    }

    pub fn smooth_ms(
        duration_ms: u32,
        curve: TempoRampCurve,
        trigger: TransitionTriggerMode,
    ) -> Self {
        Self {
            curve,
            duration: TransitionUnit::Milliseconds(duration_ms),
            trigger,
        }
    }

    pub fn smooth_beats(beats: u16, curve: TempoRampCurve, trigger: TransitionTriggerMode) -> Self {
        Self {
            curve,
            duration: TransitionUnit::Beats(beats),
            trigger,
        }
    }

    pub fn validate(&self) -> Result<(), SetlistCueSpecError> {
        match self.duration {
            TransitionUnit::Milliseconds(ms) => {
                if ms > MAX_TRANSITION_MS {
                    return Err(SetlistCueSpecError::InvalidTransitionDurationMs {
                        value: ms,
                        max: MAX_TRANSITION_MS,
                    });
                }
            }
            TransitionUnit::Beats(beats) => {
                if beats == 0 || beats > MAX_TRANSITION_BEATS {
                    return Err(SetlistCueSpecError::InvalidTransitionBeats {
                        beats,
                        max: MAX_TRANSITION_BEATS,
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn validate(&self) -> Result<(), SetlistCueSpecError> {
        let valid_denominator = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > 32 || !valid_denominator {
            return Err(SetlistCueSpecError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiProgramAddress {
    pub channel: u8,
    pub bank_msb: u8,
    pub bank_lsb: u8,
    pub program: u8,
}

impl MidiProgramAddress {
    pub fn new(
        channel: u8,
        bank_msb: u8,
        bank_lsb: u8,
        program: u8,
    ) -> Result<Self, SetlistCueSpecError> {
        let address = Self {
            channel,
            bank_msb,
            bank_lsb,
            program,
        };
        address.validate()?;
        Ok(address)
    }

    pub fn validate(&self) -> Result<(), SetlistCueSpecError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(SetlistCueSpecError::InvalidMidiChannel(self.channel));
        }
        if self.bank_msb > MAX_MIDI_DATA_BYTE {
            return Err(SetlistCueSpecError::InvalidMidiDataByte {
                field: "bank_msb".to_string(),
                value: self.bank_msb,
            });
        }
        if self.bank_lsb > MAX_MIDI_DATA_BYTE {
            return Err(SetlistCueSpecError::InvalidMidiDataByte {
                field: "bank_lsb".to_string(),
                value: self.bank_lsb,
            });
        }
        if self.program > MAX_MIDI_DATA_BYTE {
            return Err(SetlistCueSpecError::InvalidMidiDataByte {
                field: "program".to_string(),
                value: self.program,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CuePointKind {
    Intro,
    Verse,
    Chorus,
    Bridge,
    Solo,
    Outro,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongCuePoint {
    pub cue_id: String,
    pub bar: u32,
    pub beat: u8,
    pub kind: CuePointKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetlistSongSpec {
    pub song_id: String,
    pub title: String,
    pub base_bpm: f64,
    pub time_signature: TimeSignature,
    pub default_transition: TempoTransitionSpec,
    pub incoming_program: Option<MidiProgramAddress>,
    pub outgoing_programs: Vec<MidiProgramAddress>,
    pub cue_points: BTreeMap<String, SongCuePoint>,
}

impl SetlistSongSpec {
    pub fn validate(&self) -> Result<(), SetlistCueSpecError> {
        validate_identifier(&self.song_id)
            .map_err(|_| SetlistCueSpecError::InvalidSongId(self.song_id.clone()))?;
        if self.title.trim().is_empty() {
            return Err(SetlistCueSpecError::InvalidSongTitle(self.song_id.clone()));
        }
        validate_bpm(self.base_bpm)?;
        self.time_signature.validate()?;
        self.default_transition.validate()?;
        if let Some(incoming) = self.incoming_program {
            incoming.validate()?;
        }
        for outgoing in &self.outgoing_programs {
            outgoing.validate()?;
        }
        if self.cue_points.len() > MAX_CUE_POINTS_PER_SONG {
            return Err(SetlistCueSpecError::CuePointCapacityExceeded {
                song_id: self.song_id.clone(),
                max: MAX_CUE_POINTS_PER_SONG,
            });
        }
        for (key, cue) in &self.cue_points {
            validate_identifier(key)
                .map_err(|_| SetlistCueSpecError::InvalidCuePointId(key.clone()))?;
            if key != &cue.cue_id {
                return Err(SetlistCueSpecError::InvalidCuePointId(cue.cue_id.clone()));
            }
            validate_cue_position(cue, self.time_signature)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoTransitionPlan {
    pub from_song_id: String,
    pub to_song_id: String,
    pub start_bpm: f64,
    pub target_bpm: f64,
    pub duration_ms: u32,
    pub curve: TempoRampCurve,
    pub trigger: TransitionTriggerMode,
}

impl TempoTransitionPlan {
    pub fn sample_bpm_at_ms(&self, elapsed_ms: u32) -> f64 {
        if self.duration_ms == 0 || matches!(self.curve, TempoRampCurve::Instant) {
            return self.target_bpm;
        }
        if elapsed_ms >= self.duration_ms {
            return self.target_bpm;
        }
        let ratio = (elapsed_ms as f64) / (self.duration_ms as f64);
        let shaped = self.curve.apply(ratio);
        self.start_bpm + (self.target_bpm - self.start_bpm) * shaped
    }

    pub fn sample_bpm_at_progress(&self, progress: f64) -> Result<f64, SetlistCueSpecError> {
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err(SetlistCueSpecError::InvalidProgress(format!("{progress}")));
        }
        if matches!(self.curve, TempoRampCurve::Instant) {
            return Ok(self.target_bpm);
        }
        let shaped = self.curve.apply(progress);
        Ok(self.start_bpm + (self.target_bpm - self.start_bpm) * shaped)
    }

    pub fn is_complete(&self, elapsed_ms: u32) -> bool {
        if self.duration_ms == 0 || matches!(self.curve, TempoRampCurve::Instant) {
            return true;
        }
        elapsed_ms >= self.duration_ms
    }

    pub fn remaining_ms(&self, elapsed_ms: u32) -> u32 {
        self.duration_ms.saturating_sub(elapsed_ms)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransitionSource {
    ManualSelect,
    StepNext,
    StepPrevious,
    RemoteProgramChange(MidiProgramAddress),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProgramChangeMatch {
    pub song_id: String,
    pub address: MidiProgramAddress,
    pub transition_plan: TempoTransitionPlan,
    pub outgoing_programs: Vec<MidiProgramAddress>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetlistTransitionAuditRecord {
    pub sequence: u64,
    pub from_song_id: Option<String>,
    pub to_song_id: String,
    pub source: TransitionSource,
    pub start_bpm: f64,
    pub target_bpm: f64,
    pub duration_ms: u32,
    pub curve: TempoRampCurve,
    pub trigger: TransitionTriggerMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetlistTempoCueRegistry {
    songs: BTreeMap<String, SetlistSongSpec>,
    order: Vec<String>,
    program_index: BTreeMap<MidiProgramAddress, String>,
    active_song_id: Option<String>,
    armed_song_id: Option<String>,
    current_bpm: f64,
    active_plan: Option<TempoTransitionPlan>,
    audit_log: Vec<SetlistTransitionAuditRecord>,
    next_sequence: u64,
}

impl Default for SetlistTempoCueRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl SetlistTempoCueRegistry {
    pub fn new() -> Self {
        Self {
            songs: BTreeMap::new(),
            order: Vec::new(),
            program_index: BTreeMap::new(),
            active_song_id: None,
            armed_song_id: None,
            current_bpm: 120.0,
            active_plan: None,
            audit_log: Vec::new(),
            next_sequence: 1,
        }
    }

    pub fn song_count(&self) -> usize {
        self.songs.len()
    }

    pub fn ordered_song_ids(&self) -> &[String] {
        &self.order
    }

    pub fn active_song_id(&self) -> Option<&str> {
        self.active_song_id.as_deref()
    }

    pub fn armed_song_id(&self) -> Option<&str> {
        self.armed_song_id.as_deref()
    }

    pub fn current_bpm(&self) -> f64 {
        self.current_bpm
    }

    pub fn active_plan(&self) -> Option<&TempoTransitionPlan> {
        self.active_plan.as_ref()
    }

    pub fn lookup_song(&self, song_id: &str) -> Option<&SetlistSongSpec> {
        self.songs.get(song_id)
    }

    pub fn lookup_song_by_program(&self, address: MidiProgramAddress) -> Option<&str> {
        self.program_index.get(&address).map(String::as_str)
    }

    pub fn audit_log(&self) -> &[SetlistTransitionAuditRecord] {
        &self.audit_log
    }

    pub fn register_song(&mut self, spec: SetlistSongSpec) -> Result<(), SetlistCueSpecError> {
        if self.songs.len() >= MAX_SONGS_PER_SETLIST {
            return Err(SetlistCueSpecError::SetlistCapacityExceeded {
                current: self.songs.len(),
                max: MAX_SONGS_PER_SETLIST,
            });
        }
        spec.validate()?;
        if self.songs.contains_key(&spec.song_id) {
            return Err(SetlistCueSpecError::DuplicateSongId(spec.song_id));
        }
        if let Some(addr) = spec.incoming_program
            && self.program_index.contains_key(&addr)
        {
            return Err(SetlistCueSpecError::DuplicateProgramBinding {
                channel: addr.channel,
                bank_msb: addr.bank_msb,
                bank_lsb: addr.bank_lsb,
                program: addr.program,
            });
        }
        let song_id = spec.song_id.clone();
        if let Some(addr) = spec.incoming_program {
            self.program_index.insert(addr, song_id.clone());
        }
        self.order.push(song_id.clone());
        self.songs.insert(song_id, spec);
        Ok(())
    }

    pub fn add_cue_point(
        &mut self,
        song_id: &str,
        cue: SongCuePoint,
    ) -> Result<(), SetlistCueSpecError> {
        let song = self
            .songs
            .get_mut(song_id)
            .ok_or_else(|| SetlistCueSpecError::SongNotFound(song_id.to_string()))?;
        if song.cue_points.len() >= MAX_CUE_POINTS_PER_SONG {
            return Err(SetlistCueSpecError::CuePointCapacityExceeded {
                song_id: song_id.to_string(),
                max: MAX_CUE_POINTS_PER_SONG,
            });
        }
        validate_identifier(&cue.cue_id)
            .map_err(|_| SetlistCueSpecError::InvalidCuePointId(cue.cue_id.clone()))?;
        if song.cue_points.contains_key(&cue.cue_id) {
            return Err(SetlistCueSpecError::DuplicateCuePointId {
                song_id: song_id.to_string(),
                cue_id: cue.cue_id,
            });
        }
        validate_cue_position(&cue, song.time_signature)?;
        song.cue_points.insert(cue.cue_id.clone(), cue);
        Ok(())
    }

    pub fn bind_program_change(
        &mut self,
        song_id: &str,
        address: MidiProgramAddress,
    ) -> Result<(), SetlistCueSpecError> {
        address.validate()?;
        if !self.songs.contains_key(song_id) {
            return Err(SetlistCueSpecError::SongNotFound(song_id.to_string()));
        }
        if let Some(owner) = self.program_index.get(&address)
            && owner != song_id
        {
            return Err(SetlistCueSpecError::DuplicateProgramBinding {
                channel: address.channel,
                bank_msb: address.bank_msb,
                bank_lsb: address.bank_lsb,
                program: address.program,
            });
        }
        let previous = self
            .songs
            .get(song_id)
            .and_then(|song| song.incoming_program);
        if let Some(old_addr) = previous
            && old_addr != address
        {
            self.program_index.remove(&old_addr);
        }
        if let Some(song) = self.songs.get_mut(song_id) {
            song.incoming_program = Some(address);
        }
        self.program_index.insert(address, song_id.to_string());
        Ok(())
    }

    pub fn unbind_program_change(&mut self, address: MidiProgramAddress) -> bool {
        if let Some(song_id) = self.program_index.remove(&address) {
            if let Some(song) = self.songs.get_mut(&song_id)
                && song.incoming_program == Some(address)
            {
                song.incoming_program = None;
            }
            return true;
        }
        false
    }

    pub fn activate_initial_song(&mut self, song_id: &str) -> Result<f64, SetlistCueSpecError> {
        let song = self
            .songs
            .get(song_id)
            .ok_or_else(|| SetlistCueSpecError::SongNotFound(song_id.to_string()))?;
        let bpm = song.base_bpm;
        self.active_song_id = Some(song_id.to_string());
        self.armed_song_id = None;
        self.current_bpm = bpm;
        self.active_plan = None;
        self.record_audit(
            None,
            song_id.to_string(),
            TransitionSource::ManualSelect,
            bpm,
            bpm,
            0,
            TempoRampCurve::Instant,
            TransitionTriggerMode::Immediate,
        );
        Ok(bpm)
    }

    pub fn resolve_duration_ms(
        unit: TransitionUnit,
        reference_bpm: f64,
    ) -> Result<u32, SetlistCueSpecError> {
        validate_bpm(reference_bpm)?;
        match unit {
            TransitionUnit::Milliseconds(ms) => {
                if ms > MAX_TRANSITION_MS {
                    return Err(SetlistCueSpecError::InvalidTransitionDurationMs {
                        value: ms,
                        max: MAX_TRANSITION_MS,
                    });
                }
                Ok(ms)
            }
            TransitionUnit::Beats(beats) => {
                if beats == 0 || beats > MAX_TRANSITION_BEATS {
                    return Err(SetlistCueSpecError::InvalidTransitionBeats {
                        beats,
                        max: MAX_TRANSITION_BEATS,
                    });
                }
                let raw_ms = (beats as f64) * 60_000.0 / reference_bpm;
                let rounded = raw_ms.round();
                if !rounded.is_finite() || rounded < 0.0 {
                    return Err(SetlistCueSpecError::InvalidTempoBpm(format!(
                        "{reference_bpm}"
                    )));
                }
                let clamped = (rounded as u32).min(MAX_TRANSITION_MS);
                Ok(clamped)
            }
        }
    }

    pub fn plan_transition_to(
        &self,
        target_song_id: &str,
    ) -> Result<TempoTransitionPlan, SetlistCueSpecError> {
        let target = self
            .songs
            .get(target_song_id)
            .ok_or_else(|| SetlistCueSpecError::SongNotFound(target_song_id.to_string()))?;
        let from_id = self
            .active_song_id
            .clone()
            .unwrap_or_else(|| target_song_id.to_string());
        let start_bpm = if self.active_song_id.is_some() {
            self.current_bpm
        } else {
            target.base_bpm
        };
        let duration_ms = if (start_bpm - target.base_bpm).abs() <= DEFAULT_BPM_TOLERANCE {
            0
        } else {
            Self::resolve_duration_ms(target.default_transition.duration, start_bpm)?
        };
        let curve = if duration_ms == 0 {
            TempoRampCurve::Instant
        } else {
            target.default_transition.curve
        };
        Ok(TempoTransitionPlan {
            from_song_id: from_id,
            to_song_id: target.song_id.clone(),
            start_bpm,
            target_bpm: target.base_bpm,
            duration_ms,
            curve,
            trigger: target.default_transition.trigger,
        })
    }

    pub fn trigger_transition_to(
        &mut self,
        target_song_id: &str,
        source: TransitionSource,
    ) -> Result<TempoTransitionPlan, SetlistCueSpecError> {
        let plan = self.plan_transition_to(target_song_id)?;
        let from_song_id = self.active_song_id.clone();
        self.active_song_id = Some(target_song_id.to_string());
        self.armed_song_id = None;
        if plan.is_complete(0) {
            self.current_bpm = plan.target_bpm;
            self.active_plan = None;
        } else {
            self.active_plan = Some(plan.clone());
        }
        self.record_audit(
            from_song_id,
            plan.to_song_id.clone(),
            source,
            plan.start_bpm,
            plan.target_bpm,
            plan.duration_ms,
            plan.curve,
            plan.trigger,
        );
        Ok(plan)
    }

    pub fn handle_program_change(
        &mut self,
        address: MidiProgramAddress,
    ) -> Result<Option<ProgramChangeMatch>, SetlistCueSpecError> {
        address.validate()?;
        let target_id = match self.program_index.get(&address) {
            Some(id) => id.clone(),
            None => return Ok(None),
        };
        let plan =
            self.trigger_transition_to(&target_id, TransitionSource::RemoteProgramChange(address))?;
        let outgoing_programs = self
            .songs
            .get(&target_id)
            .map(|song| song.outgoing_programs.clone())
            .unwrap_or_default();
        Ok(Some(ProgramChangeMatch {
            song_id: target_id,
            address,
            transition_plan: plan,
            outgoing_programs,
        }))
    }

    pub fn advance_transition_ms(
        &mut self,
        elapsed_ms: u32,
    ) -> Result<Option<f64>, SetlistCueSpecError> {
        let plan = match &self.active_plan {
            Some(active) => active.clone(),
            None => return Ok(None),
        };
        let bpm = plan.sample_bpm_at_ms(elapsed_ms);
        validate_bpm(bpm)?;
        self.current_bpm = bpm;
        if plan.is_complete(elapsed_ms) {
            self.current_bpm = plan.target_bpm;
            self.active_plan = None;
        }
        Ok(Some(self.current_bpm))
    }

    pub fn arm_song(&mut self, song_id: &str) -> Result<(), SetlistCueSpecError> {
        if !self.songs.contains_key(song_id) {
            return Err(SetlistCueSpecError::SongNotFound(song_id.to_string()));
        }
        self.armed_song_id = Some(song_id.to_string());
        Ok(())
    }

    pub fn commit_armed_song(
        &mut self,
    ) -> Result<Option<TempoTransitionPlan>, SetlistCueSpecError> {
        let armed = match self.armed_song_id.take() {
            Some(id) => id,
            None => return Ok(None),
        };
        let plan = self.trigger_transition_to(&armed, TransitionSource::ManualSelect)?;
        Ok(Some(plan))
    }

    pub fn step_next(&mut self) -> Result<TempoTransitionPlan, SetlistCueSpecError> {
        if self.order.is_empty() {
            return Err(SetlistCueSpecError::EmptySetlist);
        }
        let next_idx = match &self.active_song_id {
            None => 0,
            Some(active_id) => {
                let current_idx = self
                    .order
                    .iter()
                    .position(|id| id == active_id)
                    .ok_or_else(|| SetlistCueSpecError::SongNotFound(active_id.clone()))?;
                (current_idx + 1).min(self.order.len() - 1)
            }
        };
        let target_id = self.order[next_idx].clone();
        self.trigger_transition_to(&target_id, TransitionSource::StepNext)
    }

    pub fn step_previous(&mut self) -> Result<TempoTransitionPlan, SetlistCueSpecError> {
        if self.order.is_empty() {
            return Err(SetlistCueSpecError::EmptySetlist);
        }
        let prev_idx = match &self.active_song_id {
            None => 0,
            Some(active_id) => {
                let current_idx = self
                    .order
                    .iter()
                    .position(|id| id == active_id)
                    .ok_or_else(|| SetlistCueSpecError::SongNotFound(active_id.clone()))?;
                current_idx.saturating_sub(1)
            }
        };
        let target_id = self.order[prev_idx].clone();
        self.trigger_transition_to(&target_id, TransitionSource::StepPrevious)
    }

    pub fn validate_all(&self) -> Result<(), SetlistCueSpecError> {
        let mut seen_programs = BTreeSet::new();
        for song in self.songs.values() {
            song.validate()?;
            if let Some(addr) = song.incoming_program
                && !seen_programs.insert(addr)
            {
                return Err(SetlistCueSpecError::DuplicateProgramBinding {
                    channel: addr.channel,
                    bank_msb: addr.bank_msb,
                    bank_lsb: addr.bank_lsb,
                    program: addr.program,
                });
            }
        }
        for id in &self.order {
            if !self.songs.contains_key(id) {
                return Err(SetlistCueSpecError::SongNotFound(id.clone()));
            }
        }
        Ok(())
    }

    pub fn export_canonical_manifest(&self) -> String {
        let mut lines = Vec::new();
        for (index, song_id) in self.order.iter().enumerate() {
            if let Some(song) = self.songs.get(song_id) {
                let pc_text = match song.incoming_program {
                    Some(addr) => format!(
                        "{}:{}:{}:{}",
                        addr.channel, addr.bank_msb, addr.bank_lsb, addr.program
                    ),
                    None => "none".to_string(),
                };
                lines.push(format!(
                    "{index}|{}|{}|{:.2}|pc={pc_text}|cues={}",
                    song.song_id,
                    song.title,
                    song.base_bpm,
                    song.cue_points.len()
                ));
            }
        }
        lines.join("\n")
    }

    #[allow(clippy::too_many_arguments)]
    fn record_audit(
        &mut self,
        from_song_id: Option<String>,
        to_song_id: String,
        source: TransitionSource,
        start_bpm: f64,
        target_bpm: f64,
        duration_ms: u32,
        curve: TempoRampCurve,
        trigger: TransitionTriggerMode,
    ) {
        let record = SetlistTransitionAuditRecord {
            sequence: self.next_sequence,
            from_song_id,
            to_song_id,
            source,
            start_bpm,
            target_bpm,
            duration_ms,
            curve,
            trigger,
        };
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.audit_log.push(record);
    }
}

fn validate_identifier(value: &str) -> Result<(), ()> {
    if value.is_empty() || value.len() > 64 {
        return Err(());
    }
    let valid = value
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-');
    if valid { Ok(()) } else { Err(()) }
}

fn validate_bpm(bpm: f64) -> Result<(), SetlistCueSpecError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(SetlistCueSpecError::InvalidTempoBpm(format!(
            "{bpm}（允许范围 {MIN_BPM}..={MAX_BPM}）"
        )));
    }
    Ok(())
}

fn validate_cue_position(
    cue: &SongCuePoint,
    sig: TimeSignature,
) -> Result<(), SetlistCueSpecError> {
    if cue.bar == 0 || cue.beat == 0 || cue.beat > sig.numerator {
        return Err(SetlistCueSpecError::InvalidCuePosition {
            bar: cue.bar,
            beat: cue.beat,
            numerator: sig.numerator,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
