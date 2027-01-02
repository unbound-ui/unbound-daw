use core::fmt;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MidiLearnError {
    EmptyPortName,
    InvalidChannel(u8),
    InvalidControlNumber(u8),
    InvalidRawValue { value: u16, max: u16 },
    InvalidDebounceMs(u64),
    InvalidConfirmHits(u32),
    SessionNotActive,
    EmptyTargetId,
    InvalidRange { min_bits: u64, max_bits: u64 },
    NonFiniteValue,
    InvalidLogCurveBias,
    InvalidSoftLatchThreshold,
    ConflictRejected { binding_count: usize },
    DuplicateMacroTarget,
    MacroSlotEmpty,
    TargetNotFound,
}

impl fmt::Display for MidiLearnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPortName => write!(f, "MIDI 端口名称不能为空"),
            Self::InvalidChannel(ch) => write!(f, "MIDI 通道超出有效范围 (0..=15)：{ch}"),
            Self::InvalidControlNumber(num) => {
                write!(f, "MIDI 控制号或音符号超出有效范围 (0..=127)：{num}")
            }
            Self::InvalidRawValue { value, max } => {
                write!(f, "MIDI 原始值超出有效范围 (0..={max})：{value}")
            }
            Self::InvalidDebounceMs(ms) => {
                write!(f, "防抖窗口必须大于 0 毫秒，当前为 {ms} 毫秒")
            }
            Self::InvalidConfirmHits(hits) => {
                write!(f, "确认命中次数必须大于 0，当前为 {hits}")
            }
            Self::SessionNotActive => write!(f, "当前 MIDI Learn 捕获会话未处于活跃状态"),
            Self::EmptyTargetId => write!(f, "目标参数标识不能为空"),
            Self::InvalidRange { min_bits, max_bits } => {
                let min_v = f64::from_bits(*min_bits);
                let max_v = f64::from_bits(*max_bits);
                write!(
                    f,
                    "目标映射范围无效：最小值 ({min_v}) 必须小于或等于最大值 ({max_v})"
                )
            }
            Self::NonFiniteValue => write!(f, "映射参数包含非有限浮点数"),
            Self::InvalidLogCurveBias => write!(f, "对数映射曲线基底必须大于 0 且不等于 1"),
            Self::InvalidSoftLatchThreshold => {
                write!(f, "软锁存阈值必须位于 (0.0, 1.0] 区间内")
            }
            Self::ConflictRejected { binding_count } => {
                write!(f, "检测到 {binding_count} 项现有映射冲突，仲裁策略拒绝覆盖")
            }
            Self::DuplicateMacroTarget => write!(f, "多目标宏绑定中已存在相同的目标参数"),
            Self::MacroSlotEmpty => write!(f, "未找到对应的 MIDI 绑定槽位"),
            Self::TargetNotFound => write!(f, "未找到对应的目标参数绑定"),
        }
    }
}

impl std::error::Error for MidiLearnError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiMessageKind {
    ControlChange { controller: u8 },
    NoteOnOff { note: u8 },
    PitchBend,
}

impl MidiMessageKind {
    pub fn max_raw_value(self) -> u16 {
        match self {
            Self::ControlChange { .. } | Self::NoteOnOff { .. } => 127,
            Self::PitchBend => 16383,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiSourceKey {
    pub port: String,
    pub channel: u8,
    pub kind: MidiMessageKind,
}

impl MidiSourceKey {
    pub fn new(
        port: impl Into<String>,
        channel: u8,
        kind: MidiMessageKind,
    ) -> Result<Self, MidiLearnError> {
        let port_text = port.into();
        if port_text.trim().is_empty() {
            return Err(MidiLearnError::EmptyPortName);
        }
        if channel > 15 {
            return Err(MidiLearnError::InvalidChannel(channel));
        }
        match kind {
            MidiMessageKind::ControlChange { controller } if controller > 127 => {
                return Err(MidiLearnError::InvalidControlNumber(controller));
            }
            MidiMessageKind::NoteOnOff { note } if note > 127 => {
                return Err(MidiLearnError::InvalidControlNumber(note));
            }
            _ => {}
        }
        Ok(Self {
            port: port_text,
            channel,
            kind,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiEvent {
    pub timestamp_ms: u64,
    pub raw_value: u16,
    pub is_release: bool,
}

impl MidiEvent {
    pub fn validate(&self, kind: MidiMessageKind) -> Result<(), MidiLearnError> {
        let max = kind.max_raw_value();
        if self.raw_value > max {
            return Err(MidiLearnError::InvalidRawValue {
                value: self.raw_value,
                max,
            });
        }
        Ok(())
    }

    pub fn normalized_value(&self, kind: MidiMessageKind) -> Result<f64, MidiLearnError> {
        self.validate(kind)?;
        let max = f64::from(kind.max_raw_value());
        Ok((f64::from(self.raw_value) / max).clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LearnSessionState {
    Idle,
    Armed,
    Captured,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureCandidate {
    pub source: MidiSourceKey,
    pub first_seen_ms: u64,
    pub last_seen_ms: u64,
    pub hit_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiLearnSession {
    state: LearnSessionState,
    debounce_ms: u64,
    min_confirm_hits: u32,
    last_event_ms_by_source: BTreeMap<MidiSourceKey, u64>,
    pending_by_source: BTreeMap<MidiSourceKey, CaptureCandidate>,
    captured: Option<MidiSourceKey>,
}

impl MidiLearnSession {
    pub fn new(debounce_ms: u64, min_confirm_hits: u32) -> Result<Self, MidiLearnError> {
        if debounce_ms == 0 {
            return Err(MidiLearnError::InvalidDebounceMs(debounce_ms));
        }
        if min_confirm_hits == 0 {
            return Err(MidiLearnError::InvalidConfirmHits(min_confirm_hits));
        }
        Ok(Self {
            state: LearnSessionState::Idle,
            debounce_ms,
            min_confirm_hits,
            last_event_ms_by_source: BTreeMap::new(),
            pending_by_source: BTreeMap::new(),
            captured: None,
        })
    }

    pub fn arm(&mut self) {
        self.state = LearnSessionState::Armed;
        self.last_event_ms_by_source.clear();
        self.pending_by_source.clear();
        self.captured = None;
    }

    pub fn cancel(&mut self) {
        self.state = LearnSessionState::Cancelled;
        self.pending_by_source.clear();
        self.captured = None;
    }

    pub fn state(&self) -> LearnSessionState {
        self.state
    }

    pub fn captured(&self) -> Option<&MidiSourceKey> {
        self.captured.as_ref()
    }

    pub fn pending_candidates(&self) -> &BTreeMap<MidiSourceKey, CaptureCandidate> {
        &self.pending_by_source
    }

    pub fn ingest(
        &mut self,
        source: MidiSourceKey,
        event: MidiEvent,
    ) -> Result<Option<MidiSourceKey>, MidiLearnError> {
        if self.state != LearnSessionState::Armed {
            return Err(MidiLearnError::SessionNotActive);
        }
        event.validate(source.kind)?;
        if let Some(prev_ms) = self.last_event_ms_by_source.get(&source).copied()
            && event.timestamp_ms.saturating_sub(prev_ms) < self.debounce_ms
        {
            return Ok(None);
        }
        self.last_event_ms_by_source
            .insert(source.clone(), event.timestamp_ms);
        let hits = match self.pending_by_source.get_mut(&source) {
            Some(candidate) => {
                candidate.last_seen_ms = event.timestamp_ms;
                candidate.hit_count = candidate.hit_count.saturating_add(1);
                candidate.hit_count
            }
            None => {
                self.pending_by_source.insert(
                    source.clone(),
                    CaptureCandidate {
                        source: source.clone(),
                        first_seen_ms: event.timestamp_ms,
                        last_seen_ms: event.timestamp_ms,
                        hit_count: 1,
                    },
                );
                1
            }
        };
        if hits >= self.min_confirm_hits {
            self.state = LearnSessionState::Captured;
            self.captured = Some(source.clone());
            return Ok(Some(source));
        }
        Ok(None)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MappingCurve {
    Linear,
    Logarithmic { base: f64 },
}

impl MappingCurve {
    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if let Self::Logarithmic { base } = *self
            && (!base.is_finite() || base <= 0.0 || (base - 1.0).abs() <= f64::EPSILON)
        {
            return Err(MidiLearnError::InvalidLogCurveBias);
        }
        Ok(())
    }

    pub fn apply(&self, normalized: f64) -> f64 {
        let clamped = normalized.clamp(0.0, 1.0);
        match *self {
            Self::Linear => clamped,
            Self::Logarithmic { base } => (base.powf(clamped) - 1.0) / (base - 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchMode {
    Momentary,
    Toggle,
    SoftLatch,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TargetMapping {
    pub target_id: String,
    pub min_value: f64,
    pub max_value: f64,
    pub inverted: bool,
    pub curve: MappingCurve,
    pub switch_mode: Option<SwitchMode>,
    pub soft_latch_threshold: f64,
    latch_state: bool,
    latch_armed: bool,
}

impl TargetMapping {
    pub fn new_continuous(
        target_id: impl Into<String>,
        min_value: f64,
        max_value: f64,
        inverted: bool,
        curve: MappingCurve,
    ) -> Result<Self, MidiLearnError> {
        let id = target_id.into();
        validate_target_fields(&id, min_value, max_value)?;
        curve.validate()?;
        Ok(Self {
            target_id: id,
            min_value,
            max_value,
            inverted,
            curve,
            switch_mode: None,
            soft_latch_threshold: 0.5,
            latch_state: false,
            latch_armed: false,
        })
    }

    pub fn new_switch(
        target_id: impl Into<String>,
        min_value: f64,
        max_value: f64,
        inverted: bool,
        switch_mode: SwitchMode,
        soft_latch_threshold: f64,
    ) -> Result<Self, MidiLearnError> {
        let id = target_id.into();
        validate_target_fields(&id, min_value, max_value)?;
        if !soft_latch_threshold.is_finite()
            || soft_latch_threshold <= 0.0
            || soft_latch_threshold > 1.0
        {
            return Err(MidiLearnError::InvalidSoftLatchThreshold);
        }
        Ok(Self {
            target_id: id,
            min_value,
            max_value,
            inverted,
            curve: MappingCurve::Linear,
            switch_mode: Some(switch_mode),
            soft_latch_threshold,
            latch_state: false,
            latch_armed: false,
        })
    }

    pub fn latch_state(&self) -> bool {
        self.latch_state
    }

    pub fn evaluate_continuous(&self, normalized_input: f64) -> f64 {
        let clamped = normalized_input.clamp(0.0, 1.0);
        let curved = self.curve.apply(clamped).clamp(0.0, 1.0);
        let shaped = if self.inverted { 1.0 - curved } else { curved };
        let mapped = self.min_value + shaped * (self.max_value - self.min_value);
        mapped.clamp(self.min_value, self.max_value)
    }

    pub fn evaluate_switch(&mut self, normalized_input: f64, is_release: bool) -> bool {
        let clamped = normalized_input.clamp(0.0, 1.0);
        let active_input = !is_release && clamped >= self.soft_latch_threshold;
        let raw_state = match self.switch_mode {
            Some(SwitchMode::Momentary) => active_input,
            Some(SwitchMode::Toggle) => {
                if active_input {
                    if !self.latch_armed {
                        self.latch_state = !self.latch_state;
                        self.latch_armed = true;
                    }
                } else {
                    self.latch_armed = false;
                }
                self.latch_state
            }
            Some(SwitchMode::SoftLatch) => {
                if active_input {
                    self.latch_armed = true;
                } else if self.latch_armed {
                    self.latch_state = !self.latch_state;
                    self.latch_armed = false;
                }
                self.latch_state
            }
            None => active_input,
        };
        if self.inverted { !raw_state } else { raw_state }
    }

    pub fn evaluate_value(&mut self, normalized_input: f64, is_release: bool) -> f64 {
        if self.switch_mode.is_some() {
            if self.evaluate_switch(normalized_input, is_release) {
                self.max_value
            } else {
                self.min_value
            }
        } else {
            self.evaluate_continuous(normalized_input)
        }
    }
}

fn validate_target_fields(
    target_id: &str,
    min_value: f64,
    max_value: f64,
) -> Result<(), MidiLearnError> {
    if target_id.trim().is_empty() {
        return Err(MidiLearnError::EmptyTargetId);
    }
    if !min_value.is_finite() || !max_value.is_finite() {
        return Err(MidiLearnError::NonFiniteValue);
    }
    if min_value > max_value {
        return Err(MidiLearnError::InvalidRange {
            min_bits: min_value.to_bits(),
            max_bits: max_value.to_bits(),
        });
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictPolicy {
    Replace,
    CoexistMacro,
    Reject,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConflictResolution {
    CreatedNew,
    ReplacedExisting { removed_targets: Vec<String> },
    MergedIntoMacro { total_targets: usize },
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroBinding {
    pub source: MidiSourceKey,
    pub targets: Vec<TargetMapping>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct MidiBindingRegistry {
    bindings: BTreeMap<MidiSourceKey, MacroBinding>,
}

impl MidiBindingRegistry {
    pub fn new() -> Self {
        Self {
            bindings: BTreeMap::new(),
        }
    }

    pub fn detect_conflicts(&self, source: &MidiSourceKey) -> Vec<String> {
        match self.bindings.get(source) {
            Some(binding) => binding
                .targets
                .iter()
                .map(|target| target.target_id.clone())
                .collect(),
            None => Vec::new(),
        }
    }

    pub fn bind_with_policy(
        &mut self,
        source: MidiSourceKey,
        target: TargetMapping,
        policy: ConflictPolicy,
    ) -> Result<ConflictResolution, MidiLearnError> {
        match self.bindings.get_mut(&source) {
            None => {
                self.bindings.insert(
                    source.clone(),
                    MacroBinding {
                        source,
                        targets: vec![target],
                    },
                );
                Ok(ConflictResolution::CreatedNew)
            }
            Some(existing) => match policy {
                ConflictPolicy::Reject => Err(MidiLearnError::ConflictRejected {
                    binding_count: existing.targets.len(),
                }),
                ConflictPolicy::Replace => {
                    let removed_targets = existing
                        .targets
                        .iter()
                        .map(|item| item.target_id.clone())
                        .collect();
                    existing.targets = vec![target];
                    Ok(ConflictResolution::ReplacedExisting { removed_targets })
                }
                ConflictPolicy::CoexistMacro => {
                    if existing
                        .targets
                        .iter()
                        .any(|item| item.target_id == target.target_id)
                    {
                        return Err(MidiLearnError::DuplicateMacroTarget);
                    }
                    existing.targets.push(target);
                    Ok(ConflictResolution::MergedIntoMacro {
                        total_targets: existing.targets.len(),
                    })
                }
            },
        }
    }

    pub fn binding(&self, source: &MidiSourceKey) -> Option<&MacroBinding> {
        self.bindings.get(source)
    }

    pub fn remove_target(
        &mut self,
        source: &MidiSourceKey,
        target_id: &str,
    ) -> Result<(), MidiLearnError> {
        let binding = self
            .bindings
            .get_mut(source)
            .ok_or(MidiLearnError::MacroSlotEmpty)?;
        let Some(pos) = binding
            .targets
            .iter()
            .position(|item| item.target_id == target_id)
        else {
            return Err(MidiLearnError::TargetNotFound);
        };
        binding.targets.remove(pos);
        if binding.targets.is_empty() {
            self.bindings.remove(source);
        }
        Ok(())
    }

    pub fn remove_source(&mut self, source: &MidiSourceKey) -> Option<MacroBinding> {
        self.bindings.remove(source)
    }

    pub fn process_event(
        &mut self,
        source: &MidiSourceKey,
        event: MidiEvent,
    ) -> Result<BTreeMap<String, f64>, MidiLearnError> {
        let normalized = event.normalized_value(source.kind)?;
        let binding = self
            .bindings
            .get_mut(source)
            .ok_or(MidiLearnError::MacroSlotEmpty)?;
        let mut results = BTreeMap::new();
        for target in &mut binding.targets {
            let value = target.evaluate_value(normalized, event.is_release);
            results.insert(target.target_id.clone(), value);
        }
        Ok(results)
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn total_target_count(&self) -> usize {
        self.bindings
            .values()
            .map(|binding| binding.targets.len())
            .sum()
    }
}

#[cfg(test)]
mod tests;
