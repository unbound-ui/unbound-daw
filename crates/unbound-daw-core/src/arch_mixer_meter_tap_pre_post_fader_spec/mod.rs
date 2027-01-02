use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_CLIP_THRESHOLD_DB: f64 = -60.0;
const MAX_CLIP_THRESHOLD_DB: f64 = 24.0;
const MIN_SAMPLE_LEVEL_DB: f64 = -180.0;
const MIN_HOLD_DURATION_MS: u32 = 100;
const MAX_HOLD_DURATION_MS: u32 = 60_000;
const SILENCE_FLOOR_DB: f64 = -180.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeterTapPoint {
    Input,
    PreFx,
    PreFader,
    PostFader,
    PostPan,
}

impl MeterTapPoint {
    pub fn all() -> [Self; 5] {
        [
            Self::Input,
            Self::PreFx,
            Self::PreFader,
            Self::PostFader,
            Self::PostPan,
        ]
    }

    pub fn stage_order(self) -> u8 {
        match self {
            Self::Input => 0,
            Self::PreFx => 1,
            Self::PreFader => 2,
            Self::PostFader => 3,
            Self::PostPan => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入电平",
            Self::PreFx => "效果前",
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
            Self::PostPan => "声像后",
        }
    }

    pub fn is_fx_affected(self) -> bool {
        matches!(self, Self::PreFader | Self::PostFader | Self::PostPan)
    }

    pub fn is_fader_affected(self) -> bool {
        matches!(self, Self::PostFader | Self::PostPan)
    }

    pub fn is_pan_affected(self) -> bool {
        matches!(self, Self::PostPan)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipHoldPolicy {
    ManualOnly,
    AutoDecay { hold_ms: u32 },
    TransportPlayReset,
}

impl ClipHoldPolicy {
    pub fn hold_duration_ms(self) -> u32 {
        match self {
            Self::AutoDecay { hold_ms } => hold_ms,
            Self::ManualOnly | Self::TransportPlayReset => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipState {
    pub latched_left: bool,
    pub latched_right: bool,
    pub peak_left_db: f64,
    pub peak_right_db: f64,
    pub hold_remaining_ms: u32,
    pub clip_count_left: u64,
    pub clip_count_right: u64,
}

impl Default for ClipState {
    fn default() -> Self {
        Self {
            latched_left: false,
            latched_right: false,
            peak_left_db: SILENCE_FLOOR_DB,
            peak_right_db: SILENCE_FLOOR_DB,
            hold_remaining_ms: 0,
            clip_count_left: 0,
            clip_count_right: 0,
        }
    }
}

impl ClipState {
    pub fn is_any_latched(self) -> bool {
        self.latched_left || self.latched_right
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterSampleFrame {
    pub left_db: f64,
    pub right_db: f64,
    pub elapsed_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeterTapSwitchError {
    EmptyChannelId,
    DuplicateChannelId,
    ChannelNotFound,
    SameTapPoint,
    InvalidThresholdDb,
    InvalidHoldDurationMs,
    InvalidSampleLevelDb,
    TapLockedDuringCalibration,
    InvariantMismatch,
}

impl MeterTapSwitchError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::EmptyChannelId => "混音通道标识不能为空",
            Self::DuplicateChannelId => "混音通道标识已存在，禁止重复注册",
            Self::ChannelNotFound => "混音通道不存在",
            Self::SameTapPoint => "目标电平表采样点与当前采样点相同",
            Self::InvalidThresholdDb => "削波阈值无效，须为有限数值且介于 -60.0 与 24.0 分贝之间",
            Self::InvalidHoldDurationMs => "削波保持时长无效，须介于 100 与 60000 毫秒之间",
            Self::InvalidSampleLevelDb => "采样电平无效，须为有限数值且不低于 -180.0 分贝",
            Self::TapLockedDuringCalibration => "校准锁定期间禁止切换电平表采样点",
            Self::InvariantMismatch => "电平表采样点注册表内部状态不一致",
        }
    }
}

impl fmt::Display for MeterTapSwitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for MeterTapSwitchError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMeterState {
    pub channel_id: String,
    pub active_tap: MeterTapPoint,
    pub previous_tap: Option<MeterTapPoint>,
    pub clip_threshold_db: f64,
    pub hold_policy: ClipHoldPolicy,
    pub clip_state: ClipState,
    pub calibration_locked: bool,
    pub reset_on_tap_switch: bool,
    pub switch_count: u64,
    pub total_reset_count: u64,
    pub last_reading_left_db: f64,
    pub last_reading_right_db: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapSwitchReport {
    pub channel_id: String,
    pub from_tap: MeterTapPoint,
    pub to_tap: MeterTapPoint,
    pub clip_was_reset: bool,
    pub fx_scope_changed: bool,
    pub fader_scope_changed: bool,
    pub pan_scope_changed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BatchSwitchReport {
    pub switched: Vec<TapSwitchReport>,
    pub skipped_same_tap: BTreeSet<String>,
    pub blocked_locked: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct MeterTapRegistry {
    channels: BTreeMap<String, ChannelMeterState>,
    global_default_tap: MeterTapPoint,
    global_clip_threshold_db: f64,
    global_hold_policy: ClipHoldPolicy,
    locked_channels: BTreeSet<String>,
}

fn validate_threshold_db(threshold_db: f64) -> Result<(), MeterTapSwitchError> {
    if !threshold_db.is_finite()
        || !(MIN_CLIP_THRESHOLD_DB..=MAX_CLIP_THRESHOLD_DB).contains(&threshold_db)
    {
        return Err(MeterTapSwitchError::InvalidThresholdDb);
    }
    Ok(())
}

fn validate_hold_policy(policy: ClipHoldPolicy) -> Result<(), MeterTapSwitchError> {
    if let ClipHoldPolicy::AutoDecay { hold_ms } = policy
        && !(MIN_HOLD_DURATION_MS..=MAX_HOLD_DURATION_MS).contains(&hold_ms)
    {
        return Err(MeterTapSwitchError::InvalidHoldDurationMs);
    }
    Ok(())
}

fn validate_sample_db(level_db: f64) -> Result<(), MeterTapSwitchError> {
    if !level_db.is_finite() || level_db < MIN_SAMPLE_LEVEL_DB {
        return Err(MeterTapSwitchError::InvalidSampleLevelDb);
    }
    Ok(())
}

impl MeterTapRegistry {
    pub fn new(
        default_tap: MeterTapPoint,
        clip_threshold_db: f64,
        hold_policy: ClipHoldPolicy,
    ) -> Result<Self, MeterTapSwitchError> {
        validate_threshold_db(clip_threshold_db)?;
        validate_hold_policy(hold_policy)?;
        Ok(Self {
            channels: BTreeMap::new(),
            global_default_tap: default_tap,
            global_clip_threshold_db: clip_threshold_db,
            global_hold_policy: hold_policy,
            locked_channels: BTreeSet::new(),
        })
    }

    pub fn global_default_tap(&self) -> MeterTapPoint {
        self.global_default_tap
    }

    pub fn global_clip_threshold_db(&self) -> f64 {
        self.global_clip_threshold_db
    }

    pub fn global_hold_policy(&self) -> ClipHoldPolicy {
        self.global_hold_policy
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn channel(&self, channel_id: &str) -> Option<&ChannelMeterState> {
        self.channels.get(channel_id)
    }

    pub fn register_channel(
        &mut self,
        channel_id: &str,
        initial_tap: Option<MeterTapPoint>,
        reset_on_tap_switch: bool,
    ) -> Result<(), MeterTapSwitchError> {
        if channel_id.trim().is_empty() {
            return Err(MeterTapSwitchError::EmptyChannelId);
        }
        if self.channels.contains_key(channel_id) {
            return Err(MeterTapSwitchError::DuplicateChannelId);
        }
        let state = ChannelMeterState {
            channel_id: channel_id.to_owned(),
            active_tap: initial_tap.unwrap_or(self.global_default_tap),
            previous_tap: None,
            clip_threshold_db: self.global_clip_threshold_db,
            hold_policy: self.global_hold_policy,
            clip_state: ClipState::default(),
            calibration_locked: false,
            reset_on_tap_switch,
            switch_count: 0,
            total_reset_count: 0,
            last_reading_left_db: SILENCE_FLOOR_DB,
            last_reading_right_db: SILENCE_FLOOR_DB,
        };
        self.channels.insert(channel_id.to_owned(), state);
        Ok(())
    }

    pub fn switch_tap(
        &mut self,
        channel_id: &str,
        target_tap: MeterTapPoint,
    ) -> Result<TapSwitchReport, MeterTapSwitchError> {
        let state = self
            .channels
            .get_mut(channel_id)
            .ok_or(MeterTapSwitchError::ChannelNotFound)?;
        if state.calibration_locked {
            return Err(MeterTapSwitchError::TapLockedDuringCalibration);
        }
        if state.active_tap == target_tap {
            return Err(MeterTapSwitchError::SameTapPoint);
        }

        let from_tap = state.active_tap;
        state.previous_tap = Some(from_tap);
        state.active_tap = target_tap;
        state.switch_count = state.switch_count.saturating_add(1);

        let mut clip_was_reset = false;
        if state.reset_on_tap_switch {
            state.clip_state.reset();
            state.last_reading_left_db = SILENCE_FLOOR_DB;
            state.last_reading_right_db = SILENCE_FLOOR_DB;
            state.total_reset_count = state.total_reset_count.saturating_add(1);
            clip_was_reset = true;
        }

        Ok(TapSwitchReport {
            channel_id: state.channel_id.clone(),
            from_tap,
            to_tap: target_tap,
            clip_was_reset,
            fx_scope_changed: from_tap.is_fx_affected() != target_tap.is_fx_affected(),
            fader_scope_changed: from_tap.is_fader_affected() != target_tap.is_fader_affected(),
            pan_scope_changed: from_tap.is_pan_affected() != target_tap.is_pan_affected(),
        })
    }

    pub fn switch_all_taps(&mut self, target_tap: MeterTapPoint) -> BatchSwitchReport {
        let mut report = BatchSwitchReport::default();
        let ids: Vec<String> = self.channels.keys().cloned().collect();
        for id in ids {
            match self.switch_tap(&id, target_tap) {
                Ok(item) => report.switched.push(item),
                Err(MeterTapSwitchError::SameTapPoint) => {
                    report.skipped_same_tap.insert(id);
                }
                Err(MeterTapSwitchError::TapLockedDuringCalibration) => {
                    report.blocked_locked.insert(id);
                }
                Err(_) => {}
            }
        }
        report
    }

    pub fn ingest_sample(
        &mut self,
        channel_id: &str,
        frame: MeterSampleFrame,
    ) -> Result<ClipState, MeterTapSwitchError> {
        validate_sample_db(frame.left_db)?;
        validate_sample_db(frame.right_db)?;

        let state = self
            .channels
            .get_mut(channel_id)
            .ok_or(MeterTapSwitchError::ChannelNotFound)?;

        if let ClipHoldPolicy::AutoDecay { hold_ms } = state.hold_policy
            && state.clip_state.is_any_latched()
        {
            if frame.elapsed_ms >= state.clip_state.hold_remaining_ms {
                state.clip_state.reset();
                state.total_reset_count = state.total_reset_count.saturating_add(1);
            } else {
                state.clip_state.hold_remaining_ms = state
                    .clip_state
                    .hold_remaining_ms
                    .saturating_sub(frame.elapsed_ms);
            }
            let _ = hold_ms;
        }

        state.last_reading_left_db = frame.left_db;
        state.last_reading_right_db = frame.right_db;

        if frame.left_db > state.clip_state.peak_left_db {
            state.clip_state.peak_left_db = frame.left_db;
        }
        if frame.right_db > state.clip_state.peak_right_db {
            state.clip_state.peak_right_db = frame.right_db;
        }

        let left_clipped = frame.left_db >= state.clip_threshold_db;
        let right_clipped = frame.right_db >= state.clip_threshold_db;

        if left_clipped {
            state.clip_state.latched_left = true;
            state.clip_state.clip_count_left = state.clip_state.clip_count_left.saturating_add(1);
        }
        if right_clipped {
            state.clip_state.latched_right = true;
            state.clip_state.clip_count_right = state.clip_state.clip_count_right.saturating_add(1);
        }

        if (left_clipped || right_clipped)
            && let ClipHoldPolicy::AutoDecay { hold_ms } = state.hold_policy
        {
            state.clip_state.hold_remaining_ms = hold_ms;
        }

        Ok(state.clip_state)
    }

    pub fn reset_channel_clip(
        &mut self,
        channel_id: &str,
    ) -> Result<ClipState, MeterTapSwitchError> {
        let state = self
            .channels
            .get_mut(channel_id)
            .ok_or(MeterTapSwitchError::ChannelNotFound)?;
        state.clip_state.reset();
        state.total_reset_count = state.total_reset_count.saturating_add(1);
        Ok(state.clip_state)
    }

    pub fn reset_all_clips(&mut self) -> usize {
        let mut reset_total = 0usize;
        for state in self.channels.values_mut() {
            state.clip_state.reset();
            state.total_reset_count = state.total_reset_count.saturating_add(1);
            reset_total = reset_total.saturating_add(1);
        }
        reset_total
    }

    pub fn notify_transport_play(&mut self) -> usize {
        let mut reset_total = 0usize;
        for state in self.channels.values_mut() {
            if state.hold_policy == ClipHoldPolicy::TransportPlayReset
                && state.clip_state.is_any_latched()
            {
                state.clip_state.reset();
                state.total_reset_count = state.total_reset_count.saturating_add(1);
                reset_total = reset_total.saturating_add(1);
            }
        }
        reset_total
    }

    pub fn set_calibration_lock(
        &mut self,
        channel_id: &str,
        locked: bool,
    ) -> Result<(), MeterTapSwitchError> {
        let state = self
            .channels
            .get_mut(channel_id)
            .ok_or(MeterTapSwitchError::ChannelNotFound)?;
        state.calibration_locked = locked;
        if locked {
            self.locked_channels.insert(channel_id.to_owned());
        } else {
            self.locked_channels.remove(channel_id);
        }
        Ok(())
    }

    pub fn set_hold_policy(
        &mut self,
        channel_id: &str,
        policy: ClipHoldPolicy,
    ) -> Result<(), MeterTapSwitchError> {
        validate_hold_policy(policy)?;
        let state = self
            .channels
            .get_mut(channel_id)
            .ok_or(MeterTapSwitchError::ChannelNotFound)?;
        state.hold_policy = policy;
        state.clip_state.hold_remaining_ms = match policy {
            ClipHoldPolicy::AutoDecay { hold_ms } if state.clip_state.is_any_latched() => hold_ms,
            _ => 0,
        };
        Ok(())
    }

    pub fn set_clip_threshold(
        &mut self,
        channel_id: &str,
        threshold_db: f64,
    ) -> Result<(), MeterTapSwitchError> {
        validate_threshold_db(threshold_db)?;
        let state = self
            .channels
            .get_mut(channel_id)
            .ok_or(MeterTapSwitchError::ChannelNotFound)?;
        state.clip_threshold_db = threshold_db;
        Ok(())
    }

    pub fn channels_at_tap(&self, tap: MeterTapPoint) -> BTreeSet<String> {
        self.channels
            .iter()
            .filter_map(|(id, state)| {
                if state.active_tap == tap {
                    Some(id.clone())
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn clipped_channels(&self) -> BTreeSet<String> {
        self.channels
            .iter()
            .filter_map(|(id, state)| {
                if state.clip_state.is_any_latched() {
                    Some(id.clone())
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn tap_distribution(&self) -> BTreeMap<MeterTapPoint, usize> {
        let mut counts = BTreeMap::new();
        for tap in MeterTapPoint::all() {
            counts.insert(tap, 0usize);
        }
        for state in self.channels.values() {
            if let Some(entry) = counts.get_mut(&state.active_tap) {
                *entry = entry.saturating_add(1);
            }
        }
        counts
    }

    pub fn audit_invariants(&self) -> Result<(), MeterTapSwitchError> {
        validate_threshold_db(self.global_clip_threshold_db)?;
        validate_hold_policy(self.global_hold_policy)?;
        let mut expected_locked = BTreeSet::new();
        for (key, state) in &self.channels {
            if key != &state.channel_id {
                return Err(MeterTapSwitchError::InvariantMismatch);
            }
            validate_threshold_db(state.clip_threshold_db)?;
            validate_hold_policy(state.hold_policy)?;
            if state.calibration_locked {
                expected_locked.insert(key.clone());
            }
            if state.previous_tap == Some(state.active_tap) {
                return Err(MeterTapSwitchError::InvariantMismatch);
            }
            if let ClipHoldPolicy::AutoDecay { hold_ms } = state.hold_policy {
                if state.clip_state.hold_remaining_ms > hold_ms {
                    return Err(MeterTapSwitchError::InvariantMismatch);
                }
            } else if state.clip_state.hold_remaining_ms != 0 {
                return Err(MeterTapSwitchError::InvariantMismatch);
            }
        }
        if expected_locked != self.locked_channels {
            return Err(MeterTapSwitchError::InvariantMismatch);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
