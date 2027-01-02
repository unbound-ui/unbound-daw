use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 999_000;
const MAX_TIME_SIG_NUMERATOR: u8 = 32;
const MAX_GRACE_WINDOW_MS: u32 = 5_000;
const MAX_CYCLE_BARS: u32 = 256;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const PPQ_PER_BEAT: u32 = 960;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SceneTempoTimeSigError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(&self) -> Result<(), SceneTempoTimeSigError> {
        if self.numerator == 0 || self.numerator > MAX_TIME_SIG_NUMERATOR {
            return Err(SceneTempoTimeSigError::InvalidTimeSignatureNumerator {
                numerator: self.numerator,
            });
        }
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_denom {
            return Err(SceneTempoTimeSigError::InvalidTimeSignatureDenominator {
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn beats_per_bar(&self) -> u32 {
        u32::from(self.numerator)
    }

    pub fn beat_duration_us(&self, bpm_milli: u32) -> Result<u64, SceneTempoTimeSigError> {
        validate_bpm_milli(bpm_milli)?;
        self.validate()?;
        let numerator: u128 = 60_000_000_000u128.saturating_mul(4);
        let denominator: u128 = u128::from(bpm_milli).saturating_mul(u128::from(self.denominator));
        if denominator == 0 {
            return Err(SceneTempoTimeSigError::InvalidBpm { bpm_milli });
        }
        let micros = numerator / denominator;
        Ok(micros.min(u128::from(u64::MAX)) as u64)
    }

    pub fn bar_duration_us(&self, bpm_milli: u32) -> Result<u64, SceneTempoTimeSigError> {
        let beat_us = self.beat_duration_us(bpm_milli)?;
        Ok(beat_us.saturating_mul(u64::from(self.numerator)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneTempoPolicy {
    KeepCurrent,
    ApplyTempo {
        target_bpm_milli: u32,
    },
    ApplyTimeSig {
        target_sig: TimeSignature,
    },
    ApplyBoth {
        target_bpm_milli: u32,
        target_sig: TimeSignature,
    },
}

impl SceneTempoPolicy {
    pub fn validate(&self) -> Result<(), SceneTempoTimeSigError> {
        match *self {
            Self::KeepCurrent => Ok(()),
            Self::ApplyTempo { target_bpm_milli } => validate_bpm_milli(target_bpm_milli),
            Self::ApplyTimeSig { target_sig } => target_sig.validate(),
            Self::ApplyBoth {
                target_bpm_milli,
                target_sig,
            } => {
                validate_bpm_milli(target_bpm_milli)?;
                target_sig.validate()
            }
        }
    }

    pub fn resolve(
        &self,
        fallback_bpm_milli: u32,
        fallback_sig: TimeSignature,
    ) -> (u32, TimeSignature) {
        match *self {
            Self::KeepCurrent => (fallback_bpm_milli, fallback_sig),
            Self::ApplyTempo { target_bpm_milli } => (target_bpm_milli, fallback_sig),
            Self::ApplyTimeSig { target_sig } => (fallback_bpm_milli, target_sig),
            Self::ApplyBoth {
                target_bpm_milli,
                target_sig,
            } => (target_bpm_milli, target_sig),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchQuantization {
    Immediate,
    NextBeat,
    NextBar,
    NextTwoBars,
    NextFourBars,
    NextEightBars,
    EndOfCurrentCycle { cycle_bars: u32 },
}

impl LaunchQuantization {
    pub fn validate(&self) -> Result<(), SceneTempoTimeSigError> {
        if let Self::EndOfCurrentCycle { cycle_bars } = *self
            && (cycle_bars == 0 || cycle_bars > MAX_CYCLE_BARS)
        {
            return Err(SceneTempoTimeSigError::InvalidCycleBars { cycle_bars });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollbackReason {
    SceneLaunchAborted,
    AudioEngineNotReady,
    QuantizeWindowExpired,
    ManualRevert,
    PrimaryFailoverFallback,
    InvalidTargetState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportSnapshot {
    pub sample_pos: u64,
    pub sample_rate_hz: u32,
    pub current_bpm_milli: u32,
    pub current_sig: TimeSignature,
    pub current_bar: u64,
    pub beat_in_bar: u32,
    pub tick_in_beat: u32,
}

impl TransportSnapshot {
    pub fn validate(&self) -> Result<(), SceneTempoTimeSigError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_bpm_milli(self.current_bpm_milli)?;
        self.current_sig.validate()?;
        if self.beat_in_bar >= u32::from(self.current_sig.numerator) {
            return Err(SceneTempoTimeSigError::BeatOutOfRange {
                beat_in_bar: self.beat_in_bar,
                numerator: self.current_sig.numerator,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneLaunchSpec {
    pub scene_id: u32,
    pub scene_name: String,
    pub policy: SceneTempoPolicy,
    pub quantization: LaunchQuantization,
    pub allow_mid_bar_fallback: bool,
    pub grace_window_ms: u32,
    pub rollback_on_failure: bool,
}

impl SceneLaunchSpec {
    pub fn validate(&self) -> Result<(), SceneTempoTimeSigError> {
        if self.scene_name.trim().is_empty() {
            return Err(SceneTempoTimeSigError::InvalidSceneName);
        }
        self.policy.validate()?;
        self.quantization.validate()?;
        if self.grace_window_ms > MAX_GRACE_WINDOW_MS {
            return Err(SceneTempoTimeSigError::InvalidGraceWindow {
                grace_window_ms: self.grace_window_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingSwitchStatus {
    Armed,
    Applied,
    RolledBack { reason: RollbackReason },
    Superseded { by_scene_id: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTempoTimeSigSwitch {
    pub switch_id: u64,
    pub scene_id: u32,
    pub armed_at_sample: u64,
    pub target_bar: u64,
    pub target_beat: u32,
    pub deadline_sample: u64,
    pub previous_bpm_milli: u32,
    pub previous_sig: TimeSignature,
    pub target_bpm_milli: u32,
    pub target_sig: TimeSignature,
    pub quantization: LaunchQuantization,
    pub rollback_on_failure: bool,
    pub status: PendingSwitchStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchEvent {
    pub switch_id: u64,
    pub scene_id: u32,
    pub at_sample: u64,
    pub bar: u64,
    pub bpm_milli: u32,
    pub sig: TimeSignature,
    pub status: PendingSwitchStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneTempoTimeSigError {
    InvalidBpm { bpm_milli: u32 },
    InvalidTimeSignatureNumerator { numerator: u8 },
    InvalidTimeSignatureDenominator { denominator: u8 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidSceneName,
    InvalidCycleBars { cycle_bars: u32 },
    InvalidGraceWindow { grace_window_ms: u32 },
    SceneNotFound { scene_id: u32 },
    SwitchNotFound { switch_id: u64 },
    SwitchAlreadyFinalized { switch_id: u64 },
    BeatOutOfRange { beat_in_bar: u32, numerator: u8 },
    RegistryFull { capacity: usize },
    NoRollbackAnchor,
}

impl fmt::Display for SceneTempoTimeSigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidBpm { bpm_milli } => {
                write!(f, "曲速数值超出有效范围：{bpm_milli} 毫拍每分钟")
            }
            Self::InvalidTimeSignatureNumerator { numerator } => {
                write!(f, "拍号分子无效：{numerator}")
            }
            Self::InvalidTimeSignatureDenominator { denominator } => {
                write!(
                    f,
                    "拍号分母无效，必须为 2 的幂且在 1..=32 内：{denominator}"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率超出有效范围：{sample_rate_hz} Hz")
            }
            Self::InvalidSceneName => write!(f, "场景名称不能为空"),
            Self::InvalidCycleBars { cycle_bars } => {
                write!(f, "循环小节数超出有效范围：{cycle_bars}")
            }
            Self::InvalidGraceWindow { grace_window_ms } => {
                write!(f, "量化宽限窗口超出有效范围：{grace_window_ms} 毫秒")
            }
            Self::SceneNotFound { scene_id } => write!(f, "未找到场景编号：{scene_id}"),
            Self::SwitchNotFound { switch_id } => write!(f, "未找到切换事务编号：{switch_id}"),
            Self::SwitchAlreadyFinalized { switch_id } => {
                write!(f, "切换事务已完成，无法再次变更：{switch_id}")
            }
            Self::BeatOutOfRange {
                beat_in_bar,
                numerator,
            } => write!(f, "当前拍号索引越界：{beat_in_bar}，拍号分子为 {numerator}"),
            Self::RegistryFull { capacity } => {
                write!(f, "场景注册表已达容量上限：{capacity}")
            }
            Self::NoRollbackAnchor => write!(f, "当前不存在可用的曲速与拍号回滚锚点"),
        }
    }
}

impl std::error::Error for SceneTempoTimeSigError {}

pub struct SceneTempoTimeSigEngine {
    max_scenes: usize,
    max_audit_events: usize,
    scenes: BTreeMap<u32, SceneLaunchSpec>,
    pending: Option<PendingTempoTimeSigSwitch>,
    active_scene_id: Option<u32>,
    next_switch_id: u64,
    current_bpm_milli: u32,
    current_sig: TimeSignature,
    rollback_anchor: Option<(u32, TimeSignature)>,
    history: BTreeMap<u64, SwitchEvent>,
    audit_order: Vec<u64>,
}

impl SceneTempoTimeSigEngine {
    pub fn new(
        initial_bpm_milli: u32,
        initial_sig: TimeSignature,
        max_scenes: usize,
        max_audit_events: usize,
    ) -> Result<Self, SceneTempoTimeSigError> {
        validate_bpm_milli(initial_bpm_milli)?;
        initial_sig.validate()?;
        Ok(Self {
            max_scenes,
            max_audit_events,
            scenes: BTreeMap::new(),
            pending: None,
            active_scene_id: None,
            next_switch_id: 1,
            current_bpm_milli: initial_bpm_milli,
            current_sig: initial_sig,
            rollback_anchor: Some((initial_bpm_milli, initial_sig)),
            history: BTreeMap::new(),
            audit_order: Vec::new(),
        })
    }

    pub fn register_scene(&mut self, spec: SceneLaunchSpec) -> Result<(), SceneTempoTimeSigError> {
        spec.validate()?;
        if !self.scenes.contains_key(&spec.scene_id) && self.scenes.len() >= self.max_scenes {
            return Err(SceneTempoTimeSigError::RegistryFull {
                capacity: self.max_scenes,
            });
        }
        self.scenes.insert(spec.scene_id, spec);
        Ok(())
    }

    pub fn remove_scene(
        &mut self,
        scene_id: u32,
    ) -> Result<SceneLaunchSpec, SceneTempoTimeSigError> {
        self.scenes
            .remove(&scene_id)
            .ok_or(SceneTempoTimeSigError::SceneNotFound { scene_id })
    }

    pub fn scene(&self, scene_id: u32) -> Option<&SceneLaunchSpec> {
        self.scenes.get(&scene_id)
    }

    pub fn scene_ids(&self) -> BTreeSet<u32> {
        self.scenes.keys().copied().collect()
    }

    pub fn current_bpm_milli(&self) -> u32 {
        self.current_bpm_milli
    }

    pub fn current_sig(&self) -> TimeSignature {
        self.current_sig
    }

    pub fn active_scene_id(&self) -> Option<u32> {
        self.active_scene_id
    }

    pub fn pending_switch(&self) -> Option<&PendingTempoTimeSigSwitch> {
        self.pending.as_ref()
    }

    pub fn rollback_anchor(&self) -> Option<(u32, TimeSignature)> {
        self.rollback_anchor
    }

    pub fn audit_events(&self) -> Vec<&SwitchEvent> {
        let mut events = Vec::with_capacity(self.audit_order.len());
        for id in &self.audit_order {
            if let Some(event) = self.history.get(id) {
                events.push(event);
            }
        }
        events
    }

    pub fn applied_count(&self) -> usize {
        self.history
            .values()
            .filter(|ev| ev.status == PendingSwitchStatus::Applied)
            .count()
    }

    pub fn rollback_count(&self) -> usize {
        self.history
            .values()
            .filter(|ev| matches!(ev.status, PendingSwitchStatus::RolledBack { .. }))
            .count()
    }

    pub fn arm_scene_launch(
        &mut self,
        scene_id: u32,
        snapshot: &TransportSnapshot,
    ) -> Result<PendingTempoTimeSigSwitch, SceneTempoTimeSigError> {
        snapshot.validate()?;
        let spec = self
            .scenes
            .get(&scene_id)
            .ok_or(SceneTempoTimeSigError::SceneNotFound { scene_id })?
            .clone();

        if let Some(prev) = self.pending.take() {
            let superseded = SwitchEvent {
                switch_id: prev.switch_id,
                scene_id: prev.scene_id,
                at_sample: snapshot.sample_pos,
                bar: snapshot.current_bar,
                bpm_milli: self.current_bpm_milli,
                sig: self.current_sig,
                status: PendingSwitchStatus::Superseded {
                    by_scene_id: scene_id,
                },
            };
            self.record_event(superseded);
        }

        let (target_bpm_milli, target_sig) = spec
            .policy
            .resolve(self.current_bpm_milli, self.current_sig);
        let (target_bar, target_beat) = compute_quantized_boundary(snapshot, spec.quantization)?;
        let deadline_sample =
            compute_deadline_sample(snapshot, target_bar, target_beat, spec.grace_window_ms)?;

        let switch_id = self.next_switch_id;
        self.next_switch_id = self.next_switch_id.saturating_add(1);

        let armed = PendingTempoTimeSigSwitch {
            switch_id,
            scene_id,
            armed_at_sample: snapshot.sample_pos,
            target_bar,
            target_beat,
            deadline_sample,
            previous_bpm_milli: self.current_bpm_milli,
            previous_sig: self.current_sig,
            target_bpm_milli,
            target_sig,
            quantization: spec.quantization,
            rollback_on_failure: spec.rollback_on_failure,
            status: PendingSwitchStatus::Armed,
        };

        self.pending = Some(armed.clone());
        Ok(armed)
    }

    pub fn advance_to_snapshot(
        &mut self,
        snapshot: &TransportSnapshot,
        engine_ready: bool,
    ) -> Result<Option<SwitchEvent>, SceneTempoTimeSigError> {
        snapshot.validate()?;
        let Some(current_pending) = self.pending.clone() else {
            return Ok(None);
        };
        if current_pending.status != PendingSwitchStatus::Armed {
            return Err(SceneTempoTimeSigError::SwitchAlreadyFinalized {
                switch_id: current_pending.switch_id,
            });
        }

        let boundary_reached = (snapshot.current_bar > current_pending.target_bar)
            || (snapshot.current_bar == current_pending.target_bar
                && snapshot.beat_in_bar >= current_pending.target_beat);

        if !boundary_reached {
            return Ok(None);
        }

        if snapshot.sample_pos > current_pending.deadline_sample {
            if current_pending.rollback_on_failure {
                let event = self.rollback_pending(
                    RollbackReason::QuantizeWindowExpired,
                    snapshot.sample_pos,
                    snapshot.current_bar,
                )?;
                return Ok(Some(event));
            }
            return Ok(None);
        }

        if !engine_ready {
            let event = self.rollback_pending(
                RollbackReason::AudioEngineNotReady,
                snapshot.sample_pos,
                snapshot.current_bar,
            )?;
            return Ok(Some(event));
        }

        if validate_bpm_milli(current_pending.target_bpm_milli).is_err()
            || current_pending.target_sig.validate().is_err()
        {
            let event = self.rollback_pending(
                RollbackReason::InvalidTargetState,
                snapshot.sample_pos,
                snapshot.current_bar,
            )?;
            return Ok(Some(event));
        }

        self.rollback_anchor = Some((self.current_bpm_milli, self.current_sig));
        self.current_bpm_milli = current_pending.target_bpm_milli;
        self.current_sig = current_pending.target_sig;
        self.active_scene_id = Some(current_pending.scene_id);
        self.pending = None;

        let event = SwitchEvent {
            switch_id: current_pending.switch_id,
            scene_id: current_pending.scene_id,
            at_sample: snapshot.sample_pos,
            bar: snapshot.current_bar,
            bpm_milli: self.current_bpm_milli,
            sig: self.current_sig,
            status: PendingSwitchStatus::Applied,
        };
        self.record_event(event.clone());
        Ok(Some(event))
    }

    pub fn rollback_pending(
        &mut self,
        reason: RollbackReason,
        at_sample: u64,
        bar: u64,
    ) -> Result<SwitchEvent, SceneTempoTimeSigError> {
        let Some(pending) = self.pending.take() else {
            return Err(SceneTempoTimeSigError::SwitchNotFound { switch_id: 0 });
        };
        if pending.status != PendingSwitchStatus::Armed {
            return Err(SceneTempoTimeSigError::SwitchAlreadyFinalized {
                switch_id: pending.switch_id,
            });
        }
        self.current_bpm_milli = pending.previous_bpm_milli;
        self.current_sig = pending.previous_sig;
        let event = SwitchEvent {
            switch_id: pending.switch_id,
            scene_id: pending.scene_id,
            at_sample,
            bar,
            bpm_milli: self.current_bpm_milli,
            sig: self.current_sig,
            status: PendingSwitchStatus::RolledBack { reason },
        };
        self.record_event(event.clone());
        Ok(event)
    }

    pub fn revert_to_anchor(
        &mut self,
        at_sample: u64,
        bar: u64,
    ) -> Result<SwitchEvent, SceneTempoTimeSigError> {
        let Some((anchor_bpm, anchor_sig)) = self.rollback_anchor else {
            return Err(SceneTempoTimeSigError::NoRollbackAnchor);
        };
        self.pending = None;
        self.current_bpm_milli = anchor_bpm;
        self.current_sig = anchor_sig;
        let switch_id = self.next_switch_id;
        self.next_switch_id = self.next_switch_id.saturating_add(1);
        let event = SwitchEvent {
            switch_id,
            scene_id: self.active_scene_id.unwrap_or(0),
            at_sample,
            bar,
            bpm_milli: self.current_bpm_milli,
            sig: self.current_sig,
            status: PendingSwitchStatus::RolledBack {
                reason: RollbackReason::ManualRevert,
            },
        };
        self.record_event(event.clone());
        Ok(event)
    }

    pub fn cancel_pending(
        &mut self,
        at_sample: u64,
        bar: u64,
    ) -> Result<Option<SwitchEvent>, SceneTempoTimeSigError> {
        if self.pending.is_none() {
            return Ok(None);
        }
        let event = self.rollback_pending(RollbackReason::SceneLaunchAborted, at_sample, bar)?;
        Ok(Some(event))
    }

    fn record_event(&mut self, event: SwitchEvent) {
        if self.max_audit_events == 0 {
            return;
        }
        if self.audit_order.len() >= self.max_audit_events {
            let oldest = self.audit_order.remove(0);
            self.history.remove(&oldest);
        }
        let id = event.switch_id;
        self.audit_order.push(id);
        self.history.insert(id, event);
    }
}

fn validate_bpm_milli(bpm_milli: u32) -> Result<(), SceneTempoTimeSigError> {
    if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli) {
        return Err(SceneTempoTimeSigError::InvalidBpm { bpm_milli });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), SceneTempoTimeSigError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(SceneTempoTimeSigError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn compute_quantized_boundary(
    snapshot: &TransportSnapshot,
    quantization: LaunchQuantization,
) -> Result<(u64, u32), SceneTempoTimeSigError> {
    quantization.validate()?;
    let beats_per_bar = u32::from(snapshot.current_sig.numerator);
    match quantization {
        LaunchQuantization::Immediate => Ok((snapshot.current_bar, snapshot.beat_in_bar)),
        LaunchQuantization::NextBeat => {
            if snapshot.tick_in_beat == 0 {
                Ok((snapshot.current_bar, snapshot.beat_in_bar))
            } else {
                let next_beat = snapshot.beat_in_bar.saturating_add(1);
                if next_beat >= beats_per_bar {
                    Ok((snapshot.current_bar.saturating_add(1), 0))
                } else {
                    Ok((snapshot.current_bar, next_beat))
                }
            }
        }
        LaunchQuantization::NextBar => {
            if snapshot.beat_in_bar == 0 && snapshot.tick_in_beat == 0 {
                Ok((snapshot.current_bar, 0))
            } else {
                Ok((snapshot.current_bar.saturating_add(1), 0))
            }
        }
        LaunchQuantization::NextTwoBars => Ok((next_multiple_bar(snapshot, 2), 0)),
        LaunchQuantization::NextFourBars => Ok((next_multiple_bar(snapshot, 4), 0)),
        LaunchQuantization::NextEightBars => Ok((next_multiple_bar(snapshot, 8), 0)),
        LaunchQuantization::EndOfCurrentCycle { cycle_bars } => {
            Ok((next_multiple_bar(snapshot, u64::from(cycle_bars)), 0))
        }
    }
}

fn next_multiple_bar(snapshot: &TransportSnapshot, step: u64) -> u64 {
    if step == 0 {
        return snapshot.current_bar;
    }
    let at_bar_start = snapshot.beat_in_bar == 0 && snapshot.tick_in_beat == 0;
    if at_bar_start && snapshot.current_bar.is_multiple_of(step) {
        return snapshot.current_bar;
    }
    let rem = snapshot.current_bar % step;
    snapshot
        .current_bar
        .saturating_add(step.saturating_sub(rem))
}

fn compute_deadline_sample(
    snapshot: &TransportSnapshot,
    target_bar: u64,
    target_beat: u32,
    grace_window_ms: u32,
) -> Result<u64, SceneTempoTimeSigError> {
    let beat_us = snapshot
        .current_sig
        .beat_duration_us(snapshot.current_bpm_milli)?;
    let beats_per_bar = u64::from(snapshot.current_sig.numerator);
    let current_total_beats = snapshot
        .current_bar
        .saturating_mul(beats_per_bar)
        .saturating_add(u64::from(snapshot.beat_in_bar));
    let target_total_beats = target_bar
        .saturating_mul(beats_per_bar)
        .saturating_add(u64::from(target_beat));
    let delta_beats = target_total_beats.saturating_sub(current_total_beats);
    let tick_offset_us = u128::from(beat_us).saturating_mul(u128::from(snapshot.tick_in_beat))
        / u128::from(PPQ_PER_BEAT);
    let wait_us = u128::from(delta_beats)
        .saturating_mul(u128::from(beat_us))
        .saturating_sub(tick_offset_us);
    let wait_samples = wait_us.saturating_mul(u128::from(snapshot.sample_rate_hz)) / 1_000_000u128;
    let grace_samples =
        u128::from(grace_window_ms).saturating_mul(u128::from(snapshot.sample_rate_hz)) / 1_000u128;
    let total_offset = wait_samples
        .saturating_add(grace_samples)
        .min(u128::from(u64::MAX)) as u64;
    Ok(snapshot.sample_pos.saturating_add(total_offset))
}

#[cfg(test)]
mod tests;
