#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const DEFAULT_FADER_BANK_SIZE: usize = 8;
pub const MAX_FADER_BANK_SIZE: usize = 32;
pub const MAX_CHANNEL_SLOTS: usize = 1024;
pub const DEFAULT_PICKUP_WINDOW_NORM: f64 = 0.02;
pub const MAX_PICKUP_WINDOW_NORM: f64 = 0.25;
pub const DEFAULT_ECHO_SUPPRESSION_MS: u32 = 120;
pub const MAX_ECHO_SUPPRESSION_MS: u32 = 2000;
pub const DEFAULT_MOTOR_SETTLE_MS: u32 = 8;
pub const DEFAULT_SCRIBBLE_REFRESH_MS: u32 = 33;
pub const MCU_PITCHBEND_MAX: u16 = 16383;
pub const MCU_PITCHBEND_UNITY_0DB: u16 = 12288;
pub const SUBNORMAL_FLOOR: f64 = 1.0e-24;
pub const FADER_LABEL_WIDTH: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FaderPickupMode {
    ImmediateJump,
    PickupLatch,
    ValueScaling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FaderBankFilter {
    AllChannels,
    AudioOnly,
    InstrumentOnly,
    BusAndVca,
    SelectedOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankStepDirection {
    BankPrev,
    BankNext,
    NudgePrev,
    NudgeNext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelKind {
    Audio,
    Instrument,
    Bus,
    Vca,
    Master,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderTouchState {
    Released,
    Touched,
    MotorMoving,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickupCatchState {
    Locked,
    WaitingForCross,
    ScalingCatchUp,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FaderBankError {
    InvalidBankSize {
        found: usize,
        max: usize,
    },
    InvalidPickupWindow {
        value: f64,
    },
    InvalidEchoSuppressionMs {
        found: u32,
        max: u32,
    },
    InvalidMotorSettleMs {
        found: u32,
    },
    InvalidScribbleRefreshMs {
        found: u32,
    },
    InvalidChannelCount {
        found: usize,
        max: usize,
    },
    StripOutOfRange {
        strip_index: usize,
        bank_size: usize,
    },
    ChannelIdNotFound {
        channel_id: u32,
    },
    DuplicateChannelId {
        channel_id: u32,
    },
    InvalidNormalizedValue {
        value: f64,
    },
    InvalidRawFaderValue {
        raw: u16,
        max: u16,
    },
    InvalidTaperExponent {
        value: f64,
    },
    InvalidDeadband {
        deadband: u16,
        max: u16,
    },
    InvalidUnityPoint {
        unity: u16,
        max: u16,
    },
    InvalidTimestampRegression {
        previous_ms: u64,
        current_ms: u64,
    },
    InvalidBankPage {
        page_index: usize,
        page_count: usize,
    },
}

impl fmt::Display for FaderBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBankSize { found, max } => {
                write!(f, "推子组宽度无效：{found}，允许范围为 1..={max}")
            }
            Self::InvalidPickupWindow { value } => {
                write!(
                    f,
                    "拾取窗口无效：{value}，必须为有限值且位于 0.001..={MAX_PICKUP_WINDOW_NORM}"
                )
            }
            Self::InvalidEchoSuppressionMs { found, max } => {
                write!(f, "防回环抑制时长无效：{found} 毫秒，上限为 {max} 毫秒")
            }
            Self::InvalidMotorSettleMs { found } => {
                write!(f, "电动推子最小反馈间隔无效：{found} 毫秒，必须大于 0")
            }
            Self::InvalidScribbleRefreshMs { found } => {
                write!(f, "通道条刷新间隔无效：{found} 毫秒，必须大于 0")
            }
            Self::InvalidChannelCount { found, max } => {
                write!(f, "通道数量超出上限：{found}，最大允许 {max}")
            }
            Self::StripOutOfRange {
                strip_index,
                bank_size,
            } => {
                write!(f, "推子条索引越界：{strip_index}，当前组宽度为 {bank_size}")
            }
            Self::ChannelIdNotFound { channel_id } => {
                write!(f, "未找到通道标识：{channel_id}")
            }
            Self::DuplicateChannelId { channel_id } => {
                write!(f, "检测到重复通道标识：{channel_id}")
            }
            Self::InvalidNormalizedValue { value } => {
                write!(f, "归一化推子值无效：{value}，必须为有限值且位于 0.0..=1.0")
            }
            Self::InvalidRawFaderValue { raw, max } => {
                write!(f, "硬件原始推子值越界：{raw}，最大允许 {max}")
            }
            Self::InvalidTaperExponent { value } => {
                write!(f, "推子曲线指数无效：{value}，必须为有限正数")
            }
            Self::InvalidDeadband { deadband, max } => {
                write!(f, "推子死区参数无效：{deadband}，必须小于 {max}")
            }
            Self::InvalidUnityPoint { unity, max } => {
                write!(f, "推子零分贝基准点无效：{unity}，必须位于 1..={max}")
            }
            Self::InvalidTimestampRegression {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "时间戳出现回退：上次 {previous_ms} 毫秒，当前 {current_ms} 毫秒"
                )
            }
            Self::InvalidBankPage {
                page_index,
                page_count,
            } => {
                write!(
                    f,
                    "目标组页索引越界：{page_index}，当前总页数为 {page_count}"
                )
            }
        }
    }
}

impl std::error::Error for FaderBankError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderBankConfig {
    pub bank_size: usize,
    pub pickup_mode: FaderPickupMode,
    pub pickup_window_norm: f64,
    pub echo_suppression_ms: u32,
    pub motor_settle_ms: u32,
    pub scribble_refresh_ms: u32,
    pub wrap_pages: bool,
    pub follow_selection: bool,
    pub filter: FaderBankFilter,
}

impl Default for FaderBankConfig {
    fn default() -> Self {
        Self::default_mcu_8ch()
    }
}

impl FaderBankConfig {
    #[must_use]
    pub const fn default_mcu_8ch() -> Self {
        Self {
            bank_size: DEFAULT_FADER_BANK_SIZE,
            pickup_mode: FaderPickupMode::PickupLatch,
            pickup_window_norm: DEFAULT_PICKUP_WINDOW_NORM,
            echo_suppression_ms: DEFAULT_ECHO_SUPPRESSION_MS,
            motor_settle_ms: DEFAULT_MOTOR_SETTLE_MS,
            scribble_refresh_ms: DEFAULT_SCRIBBLE_REFRESH_MS,
            wrap_pages: false,
            follow_selection: true,
            filter: FaderBankFilter::AllChannels,
        }
    }

    pub fn validate(&self) -> Result<(), FaderBankError> {
        if self.bank_size == 0 || self.bank_size > MAX_FADER_BANK_SIZE {
            return Err(FaderBankError::InvalidBankSize {
                found: self.bank_size,
                max: MAX_FADER_BANK_SIZE,
            });
        }
        if !self.pickup_window_norm.is_finite()
            || self.pickup_window_norm < 0.001
            || self.pickup_window_norm > MAX_PICKUP_WINDOW_NORM
        {
            return Err(FaderBankError::InvalidPickupWindow {
                value: self.pickup_window_norm,
            });
        }
        if self.echo_suppression_ms > MAX_ECHO_SUPPRESSION_MS {
            return Err(FaderBankError::InvalidEchoSuppressionMs {
                found: self.echo_suppression_ms,
                max: MAX_ECHO_SUPPRESSION_MS,
            });
        }
        if self.motor_settle_ms == 0 {
            return Err(FaderBankError::InvalidMotorSettleMs {
                found: self.motor_settle_ms,
            });
        }
        if self.scribble_refresh_ms == 0 {
            return Err(FaderBankError::InvalidScribbleRefreshMs {
                found: self.scribble_refresh_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderCalibration {
    pub raw_min: u16,
    pub raw_unity_0db: u16,
    pub raw_max: u16,
    pub deadband_raw: u16,
    pub taper_exponent: f64,
}

impl Default for FaderCalibration {
    fn default() -> Self {
        Self::mcu_default()
    }
}

impl FaderCalibration {
    #[must_use]
    pub const fn mcu_default() -> Self {
        Self {
            raw_min: 0,
            raw_unity_0db: MCU_PITCHBEND_UNITY_0DB,
            raw_max: MCU_PITCHBEND_MAX,
            deadband_raw: 0,
            taper_exponent: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), FaderBankError> {
        if self.raw_max <= self.raw_min {
            return Err(FaderBankError::InvalidRawFaderValue {
                raw: self.raw_max,
                max: MCU_PITCHBEND_MAX,
            });
        }
        let span = self.raw_max.saturating_sub(self.raw_min);
        if self.deadband_raw >= span {
            return Err(FaderBankError::InvalidDeadband {
                deadband: self.deadband_raw,
                max: span,
            });
        }
        if self.raw_unity_0db <= self.raw_min || self.raw_unity_0db >= self.raw_max {
            return Err(FaderBankError::InvalidUnityPoint {
                unity: self.raw_unity_0db,
                max: self.raw_max,
            });
        }
        if !self.taper_exponent.is_finite()
            || self.taper_exponent <= 0.0
            || self.taper_exponent > 8.0
        {
            return Err(FaderBankError::InvalidTaperExponent {
                value: self.taper_exponent,
            });
        }
        Ok(())
    }

    pub fn norm_to_raw(&self, norm: f64) -> Result<u16, FaderBankError> {
        self.validate()?;
        if !norm.is_finite() || !(0.0..=1.0).contains(&norm) {
            return Err(FaderBankError::InvalidNormalizedValue { value: norm });
        }
        let clean = sanitize_norm(norm);
        let shaped = clean.powf(1.0 / self.taper_exponent).clamp(0.0, 1.0);
        let span = f64::from(self.raw_max - self.raw_min);
        let raw_f = f64::from(self.raw_min) + shaped * span;
        let rounded = raw_f
            .round()
            .clamp(f64::from(self.raw_min), f64::from(self.raw_max));
        Ok(rounded as u16)
    }

    pub fn raw_to_norm(&self, raw: u16) -> Result<f64, FaderBankError> {
        self.validate()?;
        if raw < self.raw_min || raw > self.raw_max {
            return Err(FaderBankError::InvalidRawFaderValue {
                raw,
                max: self.raw_max,
            });
        }
        let effective = if raw.saturating_sub(self.raw_min) <= self.deadband_raw {
            self.raw_min
        } else {
            raw
        };
        let span = f64::from(self.raw_max - self.raw_min);
        let linear = f64::from(effective - self.raw_min) / span;
        Ok(sanitize_norm(linear.powf(self.taper_exponent)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelDescriptor {
    pub channel_id: u32,
    pub kind: ChannelKind,
    pub selected: bool,
    pub label_ascii: [u8; FADER_LABEL_WIDTH],
}

impl ChannelDescriptor {
    #[must_use]
    pub fn new(channel_id: u32, kind: ChannelKind, selected: bool, label: &str) -> Self {
        let mut label_ascii = [b' '; FADER_LABEL_WIDTH];
        for (slot, byte) in label_ascii.iter_mut().zip(label.bytes()) {
            *slot = if (0x20..=0x7e).contains(&byte) {
                byte
            } else {
                b' '
            };
        }
        Self {
            channel_id,
            kind,
            selected,
            label_ascii,
        }
    }

    #[must_use]
    pub const fn matches_filter(&self, filter: FaderBankFilter) -> bool {
        match filter {
            FaderBankFilter::AllChannels => true,
            FaderBankFilter::AudioOnly => matches!(self.kind, ChannelKind::Audio),
            FaderBankFilter::InstrumentOnly => matches!(self.kind, ChannelKind::Instrument),
            FaderBankFilter::BusAndVca => matches!(self.kind, ChannelKind::Bus | ChannelKind::Vca),
            FaderBankFilter::SelectedOnly => self.selected,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelFaderSlot {
    pub channel_id: u32,
    pub host_norm: f64,
    pub hardware_norm: f64,
    pub last_hw_event_ms: Option<u64>,
    pub last_motor_tx_ms: Option<u64>,
    pub touch_state: FaderTouchState,
    pub pickup_state: PickupCatchState,
    pub scale_anchor_hw: f64,
    pub scale_anchor_host: f64,
}

impl ChannelFaderSlot {
    #[must_use]
    pub const fn new(channel_id: u32, initial_host_norm: f64) -> Self {
        let clean = sanitize_norm(initial_host_norm);
        Self {
            channel_id,
            host_norm: clean,
            hardware_norm: clean,
            last_hw_event_ms: None,
            last_motor_tx_ms: None,
            touch_state: FaderTouchState::Released,
            pickup_state: PickupCatchState::Locked,
            scale_anchor_hw: clean,
            scale_anchor_host: clean,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickupStepOutcome {
    pub applied_norm: f64,
    pub host_updated: bool,
    pub pickup_state: PickupCatchState,
    pub motor_tx_allowed: bool,
    pub delta_norm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorWriteCommand {
    pub strip_index: usize,
    pub channel_id: u32,
    pub target_norm: f64,
    pub target_raw: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaderBankState {
    pub config: FaderBankConfig,
    pub calibration: FaderCalibration,
    channels: Vec<ChannelDescriptor>,
    slots: BTreeMap<u32, ChannelFaderSlot>,
    offset: usize,
    last_scribble_tx_ms: Option<u64>,
}

impl FaderBankState {
    pub fn new(
        config: FaderBankConfig,
        calibration: FaderCalibration,
        channels: Vec<ChannelDescriptor>,
    ) -> Result<Self, FaderBankError> {
        config.validate()?;
        calibration.validate()?;
        if channels.len() > MAX_CHANNEL_SLOTS {
            return Err(FaderBankError::InvalidChannelCount {
                found: channels.len(),
                max: MAX_CHANNEL_SLOTS,
            });
        }
        let mut seen = BTreeSet::new();
        let mut slots = BTreeMap::new();
        for ch in &channels {
            if !seen.insert(ch.channel_id) {
                return Err(FaderBankError::DuplicateChannelId {
                    channel_id: ch.channel_id,
                });
            }
            slots.insert(ch.channel_id, ChannelFaderSlot::new(ch.channel_id, 0.0));
        }
        Ok(Self {
            config,
            calibration,
            channels,
            slots,
            offset: 0,
            last_scribble_tx_ms: None,
        })
    }

    #[must_use]
    pub const fn offset(&self) -> usize {
        self.offset
    }

    #[must_use]
    pub fn slot(&self, channel_id: u32) -> Option<&ChannelFaderSlot> {
        self.slots.get(&channel_id)
    }

    #[must_use]
    pub fn filtered_channels(&self) -> Vec<ChannelDescriptor> {
        self.channels
            .iter()
            .copied()
            .filter(|ch| ch.matches_filter(self.config.filter))
            .collect()
    }

    #[must_use]
    pub fn filtered_count(&self) -> usize {
        self.channels
            .iter()
            .filter(|ch| ch.matches_filter(self.config.filter))
            .count()
    }

    #[must_use]
    pub fn max_offset(&self) -> usize {
        self.filtered_count().saturating_sub(self.config.bank_size)
    }

    #[must_use]
    pub fn page_count(&self) -> usize {
        let count = self.filtered_count();
        if count == 0 {
            return 0;
        }
        count.div_ceil(self.config.bank_size)
    }

    #[must_use]
    pub fn current_page(&self) -> usize {
        if self.filtered_count() == 0 {
            return 0;
        }
        self.offset / self.config.bank_size
    }

    #[must_use]
    pub fn visible_channels(&self) -> Vec<ChannelDescriptor> {
        let filtered = self.filtered_channels();
        if filtered.is_empty() {
            return Vec::new();
        }
        let max_off = filtered.len().saturating_sub(self.config.bank_size);
        let start = self.offset.min(max_off);
        let end = start
            .saturating_add(self.config.bank_size)
            .min(filtered.len());
        filtered[start..end].to_vec()
    }

    pub fn set_filter(&mut self, filter: FaderBankFilter) {
        if self.config.filter != filter {
            self.config.filter = filter;
            let max_off = self.max_offset();
            self.offset = self.offset.min(max_off);
            self.reset_pickup_on_bank_switch();
        }
    }

    pub fn step_bank(&mut self, direction: BankStepDirection) -> usize {
        let count = self.filtered_count();
        if count == 0 {
            self.offset = 0;
            return 0;
        }
        let max_off = count.saturating_sub(self.config.bank_size);
        let prev_offset = self.offset;
        self.offset = match direction {
            BankStepDirection::BankNext => {
                let next = self.offset.saturating_add(self.config.bank_size);
                if next > max_off {
                    if self.config.wrap_pages && self.offset == max_off {
                        0
                    } else {
                        max_off
                    }
                } else {
                    next
                }
            }
            BankStepDirection::BankPrev => {
                if self.offset == 0 {
                    if self.config.wrap_pages { max_off } else { 0 }
                } else {
                    self.offset.saturating_sub(self.config.bank_size)
                }
            }
            BankStepDirection::NudgeNext => {
                if self.offset >= max_off {
                    if self.config.wrap_pages { 0 } else { max_off }
                } else {
                    self.offset.saturating_add(1)
                }
            }
            BankStepDirection::NudgePrev => {
                if self.offset == 0 {
                    if self.config.wrap_pages { max_off } else { 0 }
                } else {
                    self.offset.saturating_sub(1)
                }
            }
        };
        if self.offset != prev_offset {
            self.reset_pickup_on_bank_switch();
        }
        self.offset
    }

    pub fn jump_to_page(&mut self, page_index: usize) -> Result<usize, FaderBankError> {
        let total_pages = self.page_count();
        if page_index >= total_pages {
            return Err(FaderBankError::InvalidBankPage {
                page_index,
                page_count: total_pages,
            });
        }
        let max_off = self.max_offset();
        let target = page_index
            .saturating_mul(self.config.bank_size)
            .min(max_off);
        if target != self.offset {
            self.offset = target;
            self.reset_pickup_on_bank_switch();
        }
        Ok(self.offset)
    }

    pub fn focus_channel(&mut self, channel_id: u32) -> Result<usize, FaderBankError> {
        let filtered = self.filtered_channels();
        let pos = filtered
            .iter()
            .position(|ch| ch.channel_id == channel_id)
            .ok_or(FaderBankError::ChannelIdNotFound { channel_id })?;
        if !self.config.follow_selection {
            return Ok(self.offset);
        }
        let max_off = filtered.len().saturating_sub(self.config.bank_size);
        let target_offset = (pos / self.config.bank_size)
            .saturating_mul(self.config.bank_size)
            .min(max_off);
        if target_offset != self.offset {
            self.offset = target_offset;
            self.reset_pickup_on_bank_switch();
        }
        Ok(self.offset)
    }

    pub fn strip_to_channel(&self, strip_index: usize) -> Result<Option<u32>, FaderBankError> {
        if strip_index >= self.config.bank_size {
            return Err(FaderBankError::StripOutOfRange {
                strip_index,
                bank_size: self.config.bank_size,
            });
        }
        let visible = self.visible_channels();
        Ok(visible.get(strip_index).map(|ch| ch.channel_id))
    }

    #[must_use]
    pub fn channel_to_strip(&self, channel_id: u32) -> Option<usize> {
        self.visible_channels()
            .iter()
            .position(|ch| ch.channel_id == channel_id)
    }

    pub fn set_host_norm(&mut self, channel_id: u32, host_norm: f64) -> Result<(), FaderBankError> {
        if !host_norm.is_finite() || !(0.0..=1.0).contains(&host_norm) {
            return Err(FaderBankError::InvalidNormalizedValue { value: host_norm });
        }
        let clean = sanitize_norm(host_norm);
        let slot = self
            .slots
            .get_mut(&channel_id)
            .ok_or(FaderBankError::ChannelIdNotFound { channel_id })?;
        slot.host_norm = clean;
        if (slot.hardware_norm - clean).abs() > self.config.pickup_window_norm {
            match self.config.pickup_mode {
                FaderPickupMode::ImmediateJump => {
                    slot.pickup_state = PickupCatchState::Locked;
                }
                FaderPickupMode::PickupLatch => {
                    slot.pickup_state = PickupCatchState::WaitingForCross;
                }
                FaderPickupMode::ValueScaling => {
                    slot.pickup_state = PickupCatchState::ScalingCatchUp;
                    slot.scale_anchor_hw = slot.hardware_norm;
                    slot.scale_anchor_host = clean;
                }
            }
        }
        Ok(())
    }

    pub fn set_touch(
        &mut self,
        channel_id: u32,
        touched: bool,
        now_ms: u64,
    ) -> Result<(), FaderBankError> {
        let slot = self
            .slots
            .get_mut(&channel_id)
            .ok_or(FaderBankError::ChannelIdNotFound { channel_id })?;
        if let Some(prev) = slot.last_hw_event_ms
            && now_ms < prev
        {
            return Err(FaderBankError::InvalidTimestampRegression {
                previous_ms: prev,
                current_ms: now_ms,
            });
        }
        slot.last_hw_event_ms = Some(now_ms);
        slot.touch_state = if touched {
            FaderTouchState::Touched
        } else {
            FaderTouchState::Released
        };
        Ok(())
    }

    pub fn apply_hardware_raw(
        &mut self,
        channel_id: u32,
        raw: u16,
        now_ms: u64,
    ) -> Result<PickupStepOutcome, FaderBankError> {
        let hw_norm = self.calibration.raw_to_norm(raw)?;
        self.apply_hardware_fader(channel_id, hw_norm, now_ms)
    }

    pub fn apply_hardware_fader(
        &mut self,
        channel_id: u32,
        hw_norm: f64,
        now_ms: u64,
    ) -> Result<PickupStepOutcome, FaderBankError> {
        if !hw_norm.is_finite() || !(0.0..=1.0).contains(&hw_norm) {
            return Err(FaderBankError::InvalidNormalizedValue { value: hw_norm });
        }
        let clean_hw = sanitize_norm(hw_norm);
        let window = self.config.pickup_window_norm;
        let mode = self.config.pickup_mode;
        let echo_ms = u64::from(self.config.echo_suppression_ms);

        let slot = self
            .slots
            .get_mut(&channel_id)
            .ok_or(FaderBankError::ChannelIdNotFound { channel_id })?;
        if let Some(prev) = slot.last_hw_event_ms
            && now_ms < prev
        {
            return Err(FaderBankError::InvalidTimestampRegression {
                previous_ms: prev,
                current_ms: now_ms,
            });
        }

        let prev_hw = slot.hardware_norm;
        let prev_host = slot.host_norm;
        slot.hardware_norm = clean_hw;
        slot.last_hw_event_ms = Some(now_ms);

        let outcome = match mode {
            FaderPickupMode::ImmediateJump => {
                slot.host_norm = clean_hw;
                slot.pickup_state = PickupCatchState::Locked;
                PickupStepOutcome {
                    applied_norm: clean_hw,
                    host_updated: (clean_hw - prev_host).abs() > SUBNORMAL_FLOOR,
                    pickup_state: PickupCatchState::Locked,
                    motor_tx_allowed: false,
                    delta_norm: clean_hw - prev_host,
                }
            }
            FaderPickupMode::PickupLatch => {
                let within_window = (clean_hw - prev_host).abs() <= window;
                let crossed = (prev_hw < prev_host && clean_hw >= prev_host)
                    || (prev_hw > prev_host && clean_hw <= prev_host);
                if slot.pickup_state == PickupCatchState::Locked || within_window || crossed {
                    slot.pickup_state = PickupCatchState::Locked;
                    slot.host_norm = clean_hw;
                    PickupStepOutcome {
                        applied_norm: clean_hw,
                        host_updated: (clean_hw - prev_host).abs() > SUBNORMAL_FLOOR,
                        pickup_state: PickupCatchState::Locked,
                        motor_tx_allowed: false,
                        delta_norm: clean_hw - prev_host,
                    }
                } else {
                    slot.pickup_state = PickupCatchState::WaitingForCross;
                    PickupStepOutcome {
                        applied_norm: prev_host,
                        host_updated: false,
                        pickup_state: PickupCatchState::WaitingForCross,
                        motor_tx_allowed: false,
                        delta_norm: 0.0,
                    }
                }
            }
            FaderPickupMode::ValueScaling => {
                if slot.pickup_state == PickupCatchState::Locked
                    || (clean_hw - prev_host).abs() <= window
                {
                    slot.pickup_state = PickupCatchState::Locked;
                    slot.host_norm = clean_hw;
                    PickupStepOutcome {
                        applied_norm: clean_hw,
                        host_updated: (clean_hw - prev_host).abs() > SUBNORMAL_FLOOR,
                        pickup_state: PickupCatchState::Locked,
                        motor_tx_allowed: false,
                        delta_norm: clean_hw - prev_host,
                    }
                } else {
                    let scaled = compute_scaled_target(
                        clean_hw,
                        slot.scale_anchor_hw,
                        slot.scale_anchor_host,
                    );
                    let next_state = if (scaled - clean_hw).abs() <= window {
                        PickupCatchState::Locked
                    } else {
                        PickupCatchState::ScalingCatchUp
                    };
                    slot.pickup_state = next_state;
                    slot.host_norm = if next_state == PickupCatchState::Locked {
                        clean_hw
                    } else {
                        scaled
                    };
                    PickupStepOutcome {
                        applied_norm: slot.host_norm,
                        host_updated: (slot.host_norm - prev_host).abs() > SUBNORMAL_FLOOR,
                        pickup_state: next_state,
                        motor_tx_allowed: false,
                        delta_norm: slot.host_norm - prev_host,
                    }
                }
            }
        };

        let _ = echo_ms;
        Ok(outcome)
    }

    pub fn plan_motor_feedback(&mut self, now_ms: u64) -> Vec<MotorWriteCommand> {
        let visible = self.visible_channels();
        let echo_ms = u64::from(self.config.echo_suppression_ms);
        let settle_ms = u64::from(self.config.motor_settle_ms);
        let mut commands = Vec::new();

        for (strip_index, ch) in visible.iter().enumerate() {
            let Some(slot) = self.slots.get_mut(&ch.channel_id) else {
                continue;
            };
            if slot.touch_state == FaderTouchState::Touched {
                continue;
            }
            if let Some(last_hw) = slot.last_hw_event_ms
                && now_ms.saturating_sub(last_hw) < echo_ms
            {
                continue;
            }
            if let Some(last_tx) = slot.last_motor_tx_ms
                && now_ms.saturating_sub(last_tx) < settle_ms
            {
                continue;
            }
            if (slot.host_norm - slot.hardware_norm).abs() <= SUBNORMAL_FLOOR {
                continue;
            }
            let Ok(target_raw) = self.calibration.norm_to_raw(slot.host_norm) else {
                continue;
            };
            slot.last_motor_tx_ms = Some(now_ms);
            slot.touch_state = FaderTouchState::MotorMoving;
            commands.push(MotorWriteCommand {
                strip_index,
                channel_id: ch.channel_id,
                target_norm: slot.host_norm,
                target_raw,
            });
        }
        commands
    }

    pub fn should_refresh_scribble(&mut self, now_ms: u64) -> bool {
        let interval = u64::from(self.config.scribble_refresh_ms);
        if let Some(last_tx) = self.last_scribble_tx_ms
            && now_ms.saturating_sub(last_tx) < interval
        {
            return false;
        }
        self.last_scribble_tx_ms = Some(now_ms);
        true
    }

    pub fn reset_pickup_on_bank_switch(&mut self) {
        let window = self.config.pickup_window_norm;
        let mode = self.config.pickup_mode;
        for slot in self.slots.values_mut() {
            if (slot.host_norm - slot.hardware_norm).abs() <= window {
                slot.pickup_state = PickupCatchState::Locked;
                continue;
            }
            slot.pickup_state = match mode {
                FaderPickupMode::ImmediateJump => PickupCatchState::Locked,
                FaderPickupMode::PickupLatch => PickupCatchState::WaitingForCross,
                FaderPickupMode::ValueScaling => {
                    slot.scale_anchor_hw = slot.hardware_norm;
                    slot.scale_anchor_host = slot.host_norm;
                    PickupCatchState::ScalingCatchUp
                }
            };
        }
    }
}

#[must_use]
pub const fn sanitize_norm(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    let clamped = if value < 0.0 {
        0.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    };
    if clamped < SUBNORMAL_FLOOR {
        0.0
    } else {
        clamped
    }
}

#[must_use]
fn compute_scaled_target(current_hw: f64, anchor_hw: f64, anchor_host: f64) -> f64 {
    let hw = sanitize_norm(current_hw);
    let a_hw = sanitize_norm(anchor_hw);
    let a_host = sanitize_norm(anchor_host);
    if hw >= a_hw {
        let denom = (1.0 - a_hw).max(1.0e-6);
        let t = ((hw - a_hw) / denom).clamp(0.0, 1.0);
        sanitize_norm(a_host + (1.0 - a_host) * t)
    } else {
        let denom = a_hw.max(1.0e-6);
        let t = ((a_hw - hw) / denom).clamp(0.0, 1.0);
        sanitize_norm(a_host * (1.0 - t))
    }
}
