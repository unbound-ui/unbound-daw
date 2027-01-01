use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MIDI_CHANNEL_MAX: u8 = 15;
const MIDI_DATA_MAX: u8 = 127;
const CC_BANK_SELECT_MSB: u8 = 0;
const CC_BANK_SELECT_LSB: u8 = 32;
const CC_SUSTAIN_PEDAL: u8 = 64;
const CC_ALL_SOUND_OFF: u8 = 120;
const CC_RESET_ALL_CONTROLLERS: u8 = 121;
const CC_ALL_NOTES_OFF: u8 = 123;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BankSelectOrder {
    MsbLsbProgram,
    LsbMsbProgram,
    ProgramOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwitchTransitionMode {
    FadeOutThenSwitch,
    CrossfadeDualSlot,
    DrainTailThenSwitch,
    ImmediateCutWhenSilent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HangingNotePolicy {
    ReleaseSustainThenAllNotesOff,
    AllSoundOffImmediate,
    FullReset,
    KeepSustainedNotes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwitchStage {
    FadeOut,
    ClearHangingNotes,
    SendBankAndProgram,
    SettleGuard,
    FadeIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiSwitchEventKind {
    ControlChange { controller: u8, value: u8 },
    ProgramChange { program: u8 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProgramBankError {
    InvalidChannel { channel: u8 },
    InvalidBankMsb { value: u8 },
    InvalidBankLsb { value: u8 },
    InvalidProgram { value: u8 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidFadeDuration { fade_ms: f64 },
    InvalidSettleDuration { settle_ms: f64 },
    InvalidTailDrainDuration { tail_ms: f64 },
    InvalidCoalesceWindow { window_ms: f64 },
    InvalidSilenceThreshold { threshold_db: f64 },
    InvalidTimestamp { timestamp_ms: f64 },
    InvalidNormalizedProgress { progress: f64 },
    InvalidTransitionWindow { min_ms: f64, max_ms: f64 },
    EmptySwitchQueue,
    SlotCountOutOfRange { slots: usize },
}

impl fmt::Display for ProgramBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "通道编号超出合法范围：{channel}，允许范围为 0 到 15")
            }
            Self::InvalidBankMsb { value } => {
                write!(
                    f,
                    "音色库高位数值超出合法范围：{value}，允许范围为 0 到 127"
                )
            }
            Self::InvalidBankLsb { value } => {
                write!(
                    f,
                    "音色库低位数值超出合法范围：{value}，允许范围为 0 到 127"
                )
            }
            Self::InvalidProgram { value } => {
                write!(f, "音色程序号超出合法范围：{value}，允许范围为 0 到 127")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率非法：{sample_rate_hz} 赫兹，必须大于 0 且不超过 384000"
                )
            }
            Self::InvalidFadeDuration { fade_ms } => {
                write!(
                    f,
                    "淡出或淡入时长非法：{fade_ms} 毫秒，必须为有限数值且位于允许区间内"
                )
            }
            Self::InvalidSettleDuration { settle_ms } => {
                write!(
                    f,
                    "切换稳定保护时长非法：{settle_ms} 毫秒，必须为非负有限数值"
                )
            }
            Self::InvalidTailDrainDuration { tail_ms } => {
                write!(f, "尾音排空时长非法：{tail_ms} 毫秒，必须为非负有限数值")
            }
            Self::InvalidCoalesceWindow { window_ms } => {
                write!(
                    f,
                    "防抖合并窗口时长非法：{window_ms} 毫秒，必须为非负有限数值"
                )
            }
            Self::InvalidSilenceThreshold { threshold_db } => {
                write!(
                    f,
                    "静音判定阈值非法：{threshold_db} 分贝，必须为有限数值且不高于 0"
                )
            }
            Self::InvalidTimestamp { timestamp_ms } => {
                write!(f, "请求时间戳非法：{timestamp_ms} 毫秒，必须为非负有限数值")
            }
            Self::InvalidNormalizedProgress { progress } => {
                write!(f, "归一化进度非法：{progress}，必须位于 0.0 到 1.0 之间")
            }
            Self::InvalidTransitionWindow { min_ms, max_ms } => {
                write!(
                    f,
                    "过渡时长上下限配置非法：下限 {min_ms} 毫秒，上限 {max_ms} 毫秒"
                )
            }
            Self::EmptySwitchQueue => write!(f, "切换请求队列为空，无法规划音色切换"),
            Self::SlotCountOutOfRange { slots } => {
                write!(f, "并发音色槽位数量非法：{slots}，允许范围为 1 到 4")
            }
        }
    }
}

impl Error for ProgramBankError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiProgramAddress {
    pub channel: u8,
    pub bank_msb: Option<u8>,
    pub bank_lsb: Option<u8>,
    pub program: u8,
}

impl MidiProgramAddress {
    pub fn new(
        channel: u8,
        bank_msb: Option<u8>,
        bank_lsb: Option<u8>,
        program: u8,
    ) -> Result<Self, ProgramBankError> {
        let addr = Self {
            channel,
            bank_msb,
            bank_lsb,
            program,
        };
        addr.validate()?;
        Ok(addr)
    }

    pub fn new_program_only(channel: u8, program: u8) -> Result<Self, ProgramBankError> {
        Self::new(channel, None, None, program)
    }

    pub fn validate(&self) -> Result<(), ProgramBankError> {
        if self.channel > MIDI_CHANNEL_MAX {
            return Err(ProgramBankError::InvalidChannel {
                channel: self.channel,
            });
        }
        if let Some(msb) = self.bank_msb
            && msb > MIDI_DATA_MAX
        {
            return Err(ProgramBankError::InvalidBankMsb { value: msb });
        }
        if let Some(lsb) = self.bank_lsb
            && lsb > MIDI_DATA_MAX
        {
            return Err(ProgramBankError::InvalidBankLsb { value: lsb });
        }
        if self.program > MIDI_DATA_MAX {
            return Err(ProgramBankError::InvalidProgram {
                value: self.program,
            });
        }
        Ok(())
    }

    pub fn bank_index_14bit(&self) -> Option<u16> {
        match (self.bank_msb, self.bank_lsb) {
            (Some(msb), Some(lsb)) => Some((u16::from(msb) << 7) | u16::from(lsb)),
            (Some(msb), None) => Some(u16::from(msb) << 7),
            (None, Some(lsb)) => Some(u16::from(lsb)),
            (None, None) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiSwitchEvent {
    pub offset_samples: u64,
    pub channel: u8,
    pub kind: MidiSwitchEventKind,
    pub stage: SwitchStage,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AntiPopConfig {
    pub sample_rate_hz: u32,
    pub fade_out_ms: f64,
    pub fade_in_ms: f64,
    pub settle_guard_ms: f64,
    pub tail_drain_ms: f64,
    pub silence_threshold_db: f64,
    pub min_fade_ms: f64,
    pub max_fade_ms: f64,
    pub coalesce_window_ms: f64,
    pub fade_curve: FadeCurve,
    pub bank_order: BankSelectOrder,
    pub transition_mode: SwitchTransitionMode,
    pub hanging_note_policy: HangingNotePolicy,
    pub active_slots: usize,
    pub deduplicate_same_address: bool,
}

impl AntiPopConfig {
    pub fn default_live() -> Self {
        Self {
            sample_rate_hz: 48_000,
            fade_out_ms: 8.0,
            fade_in_ms: 5.0,
            settle_guard_ms: 2.0,
            tail_drain_ms: 20.0,
            silence_threshold_db: -60.0,
            min_fade_ms: 1.0,
            max_fade_ms: 250.0,
            coalesce_window_ms: 15.0,
            fade_curve: FadeCurve::EqualPower,
            bank_order: BankSelectOrder::MsbLsbProgram,
            transition_mode: SwitchTransitionMode::FadeOutThenSwitch,
            hanging_note_policy: HangingNotePolicy::ReleaseSustainThenAllNotesOff,
            active_slots: 1,
            deduplicate_same_address: true,
        }
    }

    pub fn validate(&self) -> Result<(), ProgramBankError> {
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 384_000 {
            return Err(ProgramBankError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.min_fade_ms.is_finite()
            || !self.max_fade_ms.is_finite()
            || self.min_fade_ms < 0.0
            || self.max_fade_ms < self.min_fade_ms
        {
            return Err(ProgramBankError::InvalidTransitionWindow {
                min_ms: self.min_fade_ms,
                max_ms: self.max_fade_ms,
            });
        }
        if !self.fade_out_ms.is_finite()
            || self.fade_out_ms < self.min_fade_ms
            || self.fade_out_ms > self.max_fade_ms
        {
            return Err(ProgramBankError::InvalidFadeDuration {
                fade_ms: self.fade_out_ms,
            });
        }
        if !self.fade_in_ms.is_finite()
            || self.fade_in_ms < self.min_fade_ms
            || self.fade_in_ms > self.max_fade_ms
        {
            return Err(ProgramBankError::InvalidFadeDuration {
                fade_ms: self.fade_in_ms,
            });
        }
        if !self.settle_guard_ms.is_finite() || self.settle_guard_ms < 0.0 {
            return Err(ProgramBankError::InvalidSettleDuration {
                settle_ms: self.settle_guard_ms,
            });
        }
        if !self.tail_drain_ms.is_finite() || self.tail_drain_ms < 0.0 {
            return Err(ProgramBankError::InvalidTailDrainDuration {
                tail_ms: self.tail_drain_ms,
            });
        }
        if !self.coalesce_window_ms.is_finite() || self.coalesce_window_ms < 0.0 {
            return Err(ProgramBankError::InvalidCoalesceWindow {
                window_ms: self.coalesce_window_ms,
            });
        }
        if !self.silence_threshold_db.is_finite() || self.silence_threshold_db > 0.0 {
            return Err(ProgramBankError::InvalidSilenceThreshold {
                threshold_db: self.silence_threshold_db,
            });
        }
        if self.active_slots == 0 || self.active_slots > 4 {
            return Err(ProgramBankError::SlotCountOutOfRange {
                slots: self.active_slots,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PatchSwitchRequest {
    pub request_id: u64,
    pub requested_at_ms: f64,
    pub address: MidiProgramAddress,
    pub measured_peak_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeWindowSamples {
    pub fade_out_samples: u64,
    pub clear_offset_samples: u64,
    pub switch_offset_samples: u64,
    pub settle_samples: u64,
    pub fade_in_samples: u64,
    pub total_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramSwitchPlan {
    pub request_id: u64,
    pub target: MidiProgramAddress,
    pub mode: SwitchTransitionMode,
    pub skipped_as_duplicate: bool,
    pub bypassed_fade_as_silent: bool,
    pub windows: FadeWindowSamples,
    pub events: Vec<MidiSwitchEvent>,
    pub coalesced_request_ids: Vec<u64>,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveSwitchSummary {
    pub total_requests: usize,
    pub executed_plans: usize,
    pub coalesced_count: usize,
    pub skipped_duplicate_count: usize,
    pub silent_bypass_count: usize,
    pub total_midi_events: usize,
    pub max_total_latency_samples: u64,
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> Result<u64, ProgramBankError> {
    if sample_rate_hz == 0 || sample_rate_hz > 384_000 {
        return Err(ProgramBankError::InvalidSampleRate { sample_rate_hz });
    }
    if !ms.is_finite() || ms < 0.0 {
        return Err(ProgramBankError::InvalidFadeDuration { fade_ms: ms });
    }
    let raw = (ms * f64::from(sample_rate_hz) / 1000.0).round();
    if !raw.is_finite() || raw < 0.0 {
        return Err(ProgramBankError::InvalidFadeDuration { fade_ms: ms });
    }
    Ok(raw as u64)
}

pub fn samples_to_ms(samples: u64, sample_rate_hz: u32) -> Result<f64, ProgramBankError> {
    if sample_rate_hz == 0 || sample_rate_hz > 384_000 {
        return Err(ProgramBankError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(samples as f64 * 1000.0 / f64::from(sample_rate_hz))
}

pub fn evaluate_fade_out_gain(curve: FadeCurve, progress: f64) -> Result<f64, ProgramBankError> {
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(ProgramBankError::InvalidNormalizedProgress { progress });
    }
    let gain = match curve {
        FadeCurve::Linear => 1.0 - progress,
        FadeCurve::EqualPower => (progress * FRAC_PI_2).cos(),
        FadeCurve::SCurve => {
            let s = progress * progress * (3.0 - 2.0 * progress);
            1.0 - s
        }
        FadeCurve::Exponential => {
            let inv = 1.0 - progress;
            inv * inv * inv
        }
    };
    Ok(gain.clamp(0.0, 1.0))
}

pub fn evaluate_fade_in_gain(curve: FadeCurve, progress: f64) -> Result<f64, ProgramBankError> {
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(ProgramBankError::InvalidNormalizedProgress { progress });
    }
    let gain = match curve {
        FadeCurve::Linear => progress,
        FadeCurve::EqualPower => (progress * FRAC_PI_2).sin(),
        FadeCurve::SCurve => progress * progress * (3.0 - 2.0 * progress),
        FadeCurve::Exponential => progress * progress * progress,
    };
    Ok(gain.clamp(0.0, 1.0))
}

pub fn build_hanging_note_events(
    channel: u8,
    policy: HangingNotePolicy,
    offset_samples: u64,
) -> Result<Vec<MidiSwitchEvent>, ProgramBankError> {
    if channel > MIDI_CHANNEL_MAX {
        return Err(ProgramBankError::InvalidChannel { channel });
    }
    let mut events = Vec::new();
    let push_cc = |events: &mut Vec<MidiSwitchEvent>, controller: u8| {
        events.push(MidiSwitchEvent {
            offset_samples,
            channel,
            kind: MidiSwitchEventKind::ControlChange {
                controller,
                value: 0,
            },
            stage: SwitchStage::ClearHangingNotes,
        });
    };
    match policy {
        HangingNotePolicy::ReleaseSustainThenAllNotesOff => {
            push_cc(&mut events, CC_SUSTAIN_PEDAL);
            push_cc(&mut events, CC_ALL_NOTES_OFF);
        }
        HangingNotePolicy::AllSoundOffImmediate => {
            push_cc(&mut events, CC_ALL_SOUND_OFF);
        }
        HangingNotePolicy::FullReset => {
            push_cc(&mut events, CC_SUSTAIN_PEDAL);
            push_cc(&mut events, CC_ALL_NOTES_OFF);
            push_cc(&mut events, CC_ALL_SOUND_OFF);
            push_cc(&mut events, CC_RESET_ALL_CONTROLLERS);
        }
        HangingNotePolicy::KeepSustainedNotes => {}
    }
    Ok(events)
}

pub fn build_bank_program_events(
    address: &MidiProgramAddress,
    order: BankSelectOrder,
    offset_samples: u64,
) -> Result<Vec<MidiSwitchEvent>, ProgramBankError> {
    address.validate()?;
    let mut events = Vec::new();
    let push_cc = |events: &mut Vec<MidiSwitchEvent>, controller: u8, value: u8| {
        events.push(MidiSwitchEvent {
            offset_samples,
            channel: address.channel,
            kind: MidiSwitchEventKind::ControlChange { controller, value },
            stage: SwitchStage::SendBankAndProgram,
        });
    };
    match order {
        BankSelectOrder::MsbLsbProgram => {
            if let Some(msb) = address.bank_msb {
                push_cc(&mut events, CC_BANK_SELECT_MSB, msb);
            }
            if let Some(lsb) = address.bank_lsb {
                push_cc(&mut events, CC_BANK_SELECT_LSB, lsb);
            }
        }
        BankSelectOrder::LsbMsbProgram => {
            if let Some(lsb) = address.bank_lsb {
                push_cc(&mut events, CC_BANK_SELECT_LSB, lsb);
            }
            if let Some(msb) = address.bank_msb {
                push_cc(&mut events, CC_BANK_SELECT_MSB, msb);
            }
        }
        BankSelectOrder::ProgramOnly => {}
    }
    events.push(MidiSwitchEvent {
        offset_samples,
        channel: address.channel,
        kind: MidiSwitchEventKind::ProgramChange {
            program: address.program,
        },
        stage: SwitchStage::SendBankAndProgram,
    });
    Ok(events)
}

fn fnv_feed_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv_feed_u8(hash: &mut u64, value: u8) {
    *hash ^= u64::from(value);
    *hash = hash.wrapping_mul(FNV_PRIME);
}

pub fn compute_plan_digest(
    target: &MidiProgramAddress,
    mode: SwitchTransitionMode,
    windows: &FadeWindowSamples,
    events: &[MidiSwitchEvent],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv_feed_u8(&mut hash, target.channel);
    fnv_feed_u8(&mut hash, target.bank_msb.unwrap_or(0xff));
    fnv_feed_u8(&mut hash, target.bank_lsb.unwrap_or(0xff));
    fnv_feed_u8(&mut hash, target.program);
    fnv_feed_u8(&mut hash, mode as u8);
    fnv_feed_u64(&mut hash, windows.fade_out_samples);
    fnv_feed_u64(&mut hash, windows.clear_offset_samples);
    fnv_feed_u64(&mut hash, windows.switch_offset_samples);
    fnv_feed_u64(&mut hash, windows.settle_samples);
    fnv_feed_u64(&mut hash, windows.fade_in_samples);
    fnv_feed_u64(&mut hash, windows.total_samples);
    fnv_feed_u64(&mut hash, events.len() as u64);
    for event in events {
        fnv_feed_u64(&mut hash, event.offset_samples);
        fnv_feed_u8(&mut hash, event.channel);
        fnv_feed_u8(&mut hash, event.stage as u8);
        match event.kind {
            MidiSwitchEventKind::ControlChange { controller, value } => {
                fnv_feed_u8(&mut hash, 1);
                fnv_feed_u8(&mut hash, controller);
                fnv_feed_u8(&mut hash, value);
            }
            MidiSwitchEventKind::ProgramChange { program } => {
                fnv_feed_u8(&mut hash, 2);
                fnv_feed_u8(&mut hash, program);
            }
        }
    }
    hash
}

pub fn plan_single_switch(
    config: &AntiPopConfig,
    current: Option<&MidiProgramAddress>,
    request: &PatchSwitchRequest,
    coalesced_request_ids: Vec<u64>,
) -> Result<ProgramSwitchPlan, ProgramBankError> {
    config.validate()?;
    request.address.validate()?;
    if !request.requested_at_ms.is_finite() || request.requested_at_ms < 0.0 {
        return Err(ProgramBankError::InvalidTimestamp {
            timestamp_ms: request.requested_at_ms,
        });
    }
    if config.deduplicate_same_address && current == Some(&request.address) {
        let windows = FadeWindowSamples {
            fade_out_samples: 0,
            clear_offset_samples: 0,
            switch_offset_samples: 0,
            settle_samples: 0,
            fade_in_samples: 0,
            total_samples: 0,
        };
        let events = Vec::new();
        let digest =
            compute_plan_digest(&request.address, config.transition_mode, &windows, &events);
        return Ok(ProgramSwitchPlan {
            request_id: request.request_id,
            target: request.address,
            mode: config.transition_mode,
            skipped_as_duplicate: true,
            bypassed_fade_as_silent: false,
            windows,
            events,
            coalesced_request_ids,
            digest_fnv1a64: digest,
        });
    }

    let is_silent = request.measured_peak_db <= config.silence_threshold_db;
    let bypassed_fade_as_silent =
        config.transition_mode == SwitchTransitionMode::ImmediateCutWhenSilent && is_silent;

    let effective_mode = if config.transition_mode == SwitchTransitionMode::CrossfadeDualSlot
        && config.active_slots < 2
    {
        SwitchTransitionMode::FadeOutThenSwitch
    } else {
        config.transition_mode
    };

    let fade_out_samples = if bypassed_fade_as_silent {
        0
    } else {
        ms_to_samples(config.fade_out_ms, config.sample_rate_hz)?
    };
    let tail_samples = if effective_mode == SwitchTransitionMode::DrainTailThenSwitch
        && !bypassed_fade_as_silent
    {
        ms_to_samples(config.tail_drain_ms, config.sample_rate_hz)?
    } else {
        0
    };
    let settle_samples = if bypassed_fade_as_silent {
        0
    } else {
        ms_to_samples(config.settle_guard_ms, config.sample_rate_hz)?
    };
    let fade_in_samples = if bypassed_fade_as_silent {
        0
    } else {
        ms_to_samples(config.fade_in_ms, config.sample_rate_hz)?
    };

    let clear_offset_samples = fade_out_samples.saturating_add(tail_samples);
    let switch_offset_samples = match effective_mode {
        SwitchTransitionMode::CrossfadeDualSlot => 0,
        _ => clear_offset_samples,
    };
    let total_samples = match effective_mode {
        SwitchTransitionMode::CrossfadeDualSlot => fade_out_samples.max(fade_in_samples),
        _ => switch_offset_samples
            .saturating_add(settle_samples)
            .saturating_add(fade_in_samples),
    };

    let windows = FadeWindowSamples {
        fade_out_samples,
        clear_offset_samples,
        switch_offset_samples,
        settle_samples,
        fade_in_samples,
        total_samples,
    };

    let mut events = Vec::new();
    if effective_mode == SwitchTransitionMode::CrossfadeDualSlot {
        events.extend(build_bank_program_events(
            &request.address,
            config.bank_order,
            0,
        )?);
        events.extend(build_hanging_note_events(
            request.address.channel,
            config.hanging_note_policy,
            fade_out_samples,
        )?);
    } else {
        events.extend(build_hanging_note_events(
            request.address.channel,
            config.hanging_note_policy,
            clear_offset_samples,
        )?);
        events.extend(build_bank_program_events(
            &request.address,
            config.bank_order,
            switch_offset_samples,
        )?);
    }

    let digest = compute_plan_digest(&request.address, effective_mode, &windows, &events);
    Ok(ProgramSwitchPlan {
        request_id: request.request_id,
        target: request.address,
        mode: effective_mode,
        skipped_as_duplicate: false,
        bypassed_fade_as_silent,
        windows,
        events,
        coalesced_request_ids,
        digest_fnv1a64: digest,
    })
}

pub fn coalesce_switch_requests(
    requests: &[PatchSwitchRequest],
    window_ms: f64,
) -> Result<Vec<(PatchSwitchRequest, Vec<u64>)>, ProgramBankError> {
    if requests.is_empty() {
        return Err(ProgramBankError::EmptySwitchQueue);
    }
    if !window_ms.is_finite() || window_ms < 0.0 {
        return Err(ProgramBankError::InvalidCoalesceWindow { window_ms });
    }
    let mut by_channel: BTreeMap<u8, Vec<PatchSwitchRequest>> = BTreeMap::new();
    for req in requests {
        req.address.validate()?;
        if !req.requested_at_ms.is_finite() || req.requested_at_ms < 0.0 {
            return Err(ProgramBankError::InvalidTimestamp {
                timestamp_ms: req.requested_at_ms,
            });
        }
        by_channel
            .entry(req.address.channel)
            .or_default()
            .push(*req);
    }

    let mut result = Vec::new();
    for group in by_channel.values_mut() {
        group.sort_by(|a, b| {
            a.requested_at_ms
                .total_cmp(&b.requested_at_ms)
                .then_with(|| a.request_id.cmp(&b.request_id))
        });
        let mut current = group[0];
        let mut dropped = Vec::new();
        for next in group.iter().skip(1) {
            if next.requested_at_ms - current.requested_at_ms <= window_ms {
                dropped.push(current.request_id);
                current = *next;
            } else {
                result.push((current, dropped));
                current = *next;
                dropped = Vec::new();
            }
        }
        result.push((current, dropped));
    }

    result.sort_by(|(a, _), (b, _)| {
        a.requested_at_ms
            .total_cmp(&b.requested_at_ms)
            .then_with(|| a.address.channel.cmp(&b.address.channel))
            .then_with(|| a.request_id.cmp(&b.request_id))
    });
    Ok(result)
}

pub fn plan_switch_batch(
    config: &AntiPopConfig,
    initial: Option<&MidiProgramAddress>,
    requests: &[PatchSwitchRequest],
) -> Result<(Vec<ProgramSwitchPlan>, LiveSwitchSummary), ProgramBankError> {
    config.validate()?;
    let coalesced = coalesce_switch_requests(requests, config.coalesce_window_ms)?;
    let mut active_by_channel: BTreeMap<u8, MidiProgramAddress> = BTreeMap::new();
    if let Some(addr) = initial {
        addr.validate()?;
        active_by_channel.insert(addr.channel, *addr);
    }

    let mut plans = Vec::with_capacity(coalesced.len());
    let mut summary = LiveSwitchSummary {
        total_requests: requests.len(),
        executed_plans: 0,
        coalesced_count: 0,
        skipped_duplicate_count: 0,
        silent_bypass_count: 0,
        total_midi_events: 0,
        max_total_latency_samples: 0,
    };

    for (req, dropped) in coalesced {
        summary.coalesced_count += dropped.len();
        let current = active_by_channel.get(&req.address.channel);
        let plan = plan_single_switch(config, current, &req, dropped)?;
        if plan.skipped_as_duplicate {
            summary.skipped_duplicate_count += 1;
        } else {
            summary.executed_plans += 1;
            active_by_channel.insert(req.address.channel, req.address);
        }
        if plan.bypassed_fade_as_silent {
            summary.silent_bypass_count += 1;
        }
        summary.total_midi_events += plan.events.len();
        if plan.windows.total_samples > summary.max_total_latency_samples {
            summary.max_total_latency_samples = plan.windows.total_samples;
        }
        plans.push(plan);
    }

    Ok((plans, summary))
}

pub fn verify_event_order(events: &[MidiSwitchEvent]) -> bool {
    events.windows(2).all(|pair| {
        let a = pair[0];
        let b = pair[1];
        a.offset_samples <= b.offset_samples
    })
}

pub fn format_switch_plan_report(plan: &ProgramSwitchPlan) -> String {
    let bank_text = match (plan.target.bank_msb, plan.target.bank_lsb) {
        (Some(msb), Some(lsb)) => format!("{msb}/{lsb}"),
        (Some(msb), None) => format!("{msb}/无"),
        (None, Some(lsb)) => format!("无/{lsb}"),
        (None, None) => String::from("无"),
    };
    format!(
        "请求={} 通道={} 音色库={} 程序={} 总延迟采样={} 事件数={} 摘要={:016x}",
        plan.request_id,
        plan.target.channel,
        bank_text,
        plan.target.program,
        plan.windows.total_samples,
        plan.events.len(),
        plan.digest_fnv1a64
    )
}

#[cfg(test)]
mod tests;
