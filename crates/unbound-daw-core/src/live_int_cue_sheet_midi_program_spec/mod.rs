use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(channel: u8) -> Result<Self, CueSheetError> {
        if (1..=16).contains(&channel) {
            Ok(Self(channel))
        } else {
            Err(CueSheetError::InvalidMidiChannel { channel })
        }
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn zero_based(self) -> u8 {
        self.0 - 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BankSelectAddress {
    pub msb: u8,
    pub lsb: u8,
}

impl BankSelectAddress {
    pub fn new(msb: u8, lsb: u8) -> Result<Self, CueSheetError> {
        if msb > 127 || lsb > 127 {
            Err(CueSheetError::InvalidBankAddress { msb, lsb })
        } else {
            Ok(Self { msb, lsb })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProgramChangeAddress {
    pub channel: MidiChannel,
    pub bank: Option<BankSelectAddress>,
    pub program: u8,
}

impl ProgramChangeAddress {
    pub fn new(
        channel: MidiChannel,
        bank: Option<BankSelectAddress>,
        program: u8,
    ) -> Result<Self, CueSheetError> {
        if program > 127 {
            Err(CueSheetError::InvalidProgramNumber { program })
        } else {
            Ok(Self {
                channel,
                bank,
                program,
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueTriggerMode {
    Immediate,
    BarBeatQuantized { bar: u32, beat: u8 },
    FollowPrevious { delay_ms: u32 },
    ManualArm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiTargetRole {
    PrimarySynth,
    BackupSynth,
    VocalFx,
    GuitarRig,
    LightingConsole,
    PlaybackHost,
    Auxiliary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueMidiStep {
    pub step_id: String,
    pub target_device: String,
    pub role: MidiTargetRole,
    pub address: ProgramChangeAddress,
    pub lead_time_ms: u32,
    pub send_bank_if_changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSheetEntry {
    pub cue_id: String,
    pub song_id: String,
    pub title: String,
    pub order_index: u32,
    pub timeline_ms: u64,
    pub duration_ms: u64,
    pub bpm_milli: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub trigger: CueTriggerMode,
    pub crossfade_ms: u32,
    pub steps: Vec<CueMidiStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSheetSpec {
    pub sheet_id: String,
    pub show_title: String,
    pub schema_version: u32,
    pub cues: Vec<CueSheetEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSafetyPolicy {
    pub min_switch_interval_ms: u64,
    pub max_lead_time_ms: u32,
    pub max_programs_per_cue: usize,
    pub max_follow_delay_ms: u32,
    pub max_crossfade_ms: u32,
    pub require_explicit_bank: bool,
    pub require_monotonic_timeline: bool,
    pub max_total_duration_ms: Option<u64>,
}

impl Default for CueSafetyPolicy {
    fn default() -> Self {
        Self {
            min_switch_interval_ms: 20,
            max_lead_time_ms: 2_000,
            max_programs_per_cue: 16,
            max_follow_delay_ms: 60_000,
            max_crossfade_ms: 15_000,
            require_explicit_bank: false,
            require_monotonic_timeline: true,
            max_total_duration_ms: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueValidationSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueValidationCode {
    EmptySheetId,
    EmptyShowTitle,
    UnsupportedSchemaVersion,
    EmptyCueList,
    EmptyCueId,
    EmptySongId,
    EmptyCueTitle,
    DuplicateCueId,
    NonIncreasingCueOrder,
    NonMonotonicTimeline,
    InvalidTempo,
    InvalidTimeSignature,
    InvalidTriggerQuantization,
    FollowOnFirstCue,
    FollowDelayExceeded,
    CrossfadeExceeded,
    EmptyStepId,
    DuplicateStepId,
    EmptyTargetDevice,
    InvalidBankValue,
    InvalidProgramValue,
    MissingExplicitBank,
    LeadTimeExceeded,
    LeadTimeUnderflow,
    TooManyStepsInCue,
    SwitchIntervalTooShort,
    DurationCapExceeded,
    DuplicateChannelDispatchInCue,
    RedundantSameProgramSwitch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueValidationIssue {
    pub code: CueValidationCode,
    pub severity: CueValidationSeverity,
    pub cue_id: Option<String>,
    pub step_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueValidationReport {
    pub valid: bool,
    pub total_cues: usize,
    pub total_steps: usize,
    pub unique_songs: usize,
    pub unique_channels: usize,
    pub estimated_midi_messages: usize,
    pub total_show_duration_ms: u64,
    pub issues: Vec<CueValidationIssue>,
}

impl CueValidationReport {
    pub fn error_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == CueValidationSeverity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == CueValidationSeverity::Warning)
            .count()
    }

    pub fn has_errors(&self) -> bool {
        self.error_count() > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedMidiDispatch {
    pub dispatch_time_ms: u64,
    pub cue_id: String,
    pub step_id: String,
    pub target_device: String,
    pub channel: u8,
    pub bank_msb: Option<u8>,
    pub bank_lsb: Option<u8>,
    pub program: u8,
    pub emits_bank_select: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueSheetError {
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidBankAddress {
        msb: u8,
        lsb: u8,
    },
    InvalidProgramNumber {
        program: u8,
    },
    ValidationFailed {
        error_count: usize,
        first_message: String,
    },
}

impl fmt::Display for CueSheetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道编号无效（{channel}），允许范围为 1 至 16。")
            }
            Self::InvalidBankAddress { msb, lsb } => {
                write!(
                    f,
                    "音色库地址无效（MSB={msb}, LSB={lsb}），允许范围为 0 至 127。"
                )
            }
            Self::InvalidProgramNumber { program } => {
                write!(
                    f,
                    "Program Change 编号无效（{program}），允许范围为 0 至 127。"
                )
            }
            Self::ValidationFailed {
                error_count,
                first_message,
            } => {
                write!(
                    f,
                    "Cue Sheet 校验未通过，共 {error_count} 项错误，首项错误：{first_message}"
                )
            }
        }
    }
}

impl Error for CueSheetError {}

fn push_issue(
    issues: &mut Vec<CueValidationIssue>,
    code: CueValidationCode,
    severity: CueValidationSeverity,
    cue_id: Option<&str>,
    step_id: Option<&str>,
    message: String,
) {
    issues.push(CueValidationIssue {
        code,
        severity,
        cue_id: cue_id.map(str::to_owned),
        step_id: step_id.map(str::to_owned),
        message,
    });
}

fn is_power_of_two_denominator(value: u8) -> bool {
    matches!(value, 1 | 2 | 4 | 8 | 16 | 32)
}

pub fn validate_cue_sheet(spec: &CueSheetSpec, policy: &CueSafetyPolicy) -> CueValidationReport {
    let mut issues = Vec::new();
    let mut seen_cue_ids = BTreeSet::new();
    let mut unique_songs = BTreeSet::new();
    let mut unique_channels = BTreeSet::new();
    let mut last_order: Option<u32> = None;
    let mut last_timeline_ms: Option<u64> = None;
    let mut last_dispatch_by_device_channel: BTreeMap<
        (String, u8),
        (u64, Option<BankSelectAddress>, u8),
    > = BTreeMap::new();
    let mut last_bank_by_device_channel: BTreeMap<(String, u8), BankSelectAddress> =
        BTreeMap::new();
    let mut total_steps = 0usize;
    let mut estimated_midi_messages = 0usize;
    let mut total_show_duration_ms = 0u64;

    if spec.sheet_id.trim().is_empty() {
        push_issue(
            &mut issues,
            CueValidationCode::EmptySheetId,
            CueValidationSeverity::Error,
            None,
            None,
            String::from("Cue Sheet 标识不能为空。"),
        );
    }

    if spec.show_title.trim().is_empty() {
        push_issue(
            &mut issues,
            CueValidationCode::EmptyShowTitle,
            CueValidationSeverity::Error,
            None,
            None,
            String::from("演出标题不能为空。"),
        );
    }

    if spec.schema_version != 1 {
        push_issue(
            &mut issues,
            CueValidationCode::UnsupportedSchemaVersion,
            CueValidationSeverity::Error,
            None,
            None,
            format!(
                "不支持的 Cue Sheet 规范版本（{}），当前仅支持版本 1。",
                spec.schema_version
            ),
        );
    }

    if spec.cues.is_empty() {
        push_issue(
            &mut issues,
            CueValidationCode::EmptyCueList,
            CueValidationSeverity::Error,
            None,
            None,
            String::from("Cue Sheet 至少需要包含一条 Cue 记录。"),
        );
    }

    for (cue_pos, cue) in spec.cues.iter().enumerate() {
        let cue_id_ref = cue.cue_id.as_str();

        if cue.cue_id.trim().is_empty() {
            push_issue(
                &mut issues,
                CueValidationCode::EmptyCueId,
                CueValidationSeverity::Error,
                Some(cue_id_ref),
                None,
                format!("第 {} 条 Cue 的标识不能为空。", cue_pos + 1),
            );
        } else if !seen_cue_ids.insert(cue.cue_id.clone()) {
            push_issue(
                &mut issues,
                CueValidationCode::DuplicateCueId,
                CueValidationSeverity::Error,
                Some(cue_id_ref),
                None,
                format!("存在重复的 Cue 标识：{cue_id_ref}。"),
            );
        }

        if cue.song_id.trim().is_empty() {
            push_issue(
                &mut issues,
                CueValidationCode::EmptySongId,
                CueValidationSeverity::Error,
                Some(cue_id_ref),
                None,
                format!("Cue {cue_id_ref} 的曲目标识不能为空。"),
            );
        } else {
            unique_songs.insert(cue.song_id.clone());
        }

        if cue.title.trim().is_empty() {
            push_issue(
                &mut issues,
                CueValidationCode::EmptyCueTitle,
                CueValidationSeverity::Error,
                Some(cue_id_ref),
                None,
                format!("Cue {cue_id_ref} 的标题不能为空。"),
            );
        }

        if let Some(prev_order) = last_order
            && cue.order_index <= prev_order
        {
            push_issue(
                &mut issues,
                CueValidationCode::NonIncreasingCueOrder,
                CueValidationSeverity::Error,
                Some(cue_id_ref),
                None,
                format!(
                    "Cue {cue_id_ref} 的顺序号（{}）必须严格大于上一条（{}）。",
                    cue.order_index, prev_order
                ),
            );
        }
        last_order = Some(cue.order_index);

        if policy.require_monotonic_timeline
            && let Some(prev_timeline) = last_timeline_ms
            && cue.timeline_ms < prev_timeline
        {
            push_issue(
                &mut issues,
                CueValidationCode::NonMonotonicTimeline,
                CueValidationSeverity::Error,
                Some(cue_id_ref),
                None,
                format!(
                    "Cue {cue_id_ref} 的时间轴位置（{} ms）早于上一条（{} ms）。",
                    cue.timeline_ms, prev_timeline
                ),
            );
        }
        last_timeline_ms = Some(cue.timeline_ms);

        let end_ms = cue.timeline_ms.saturating_add(cue.duration_ms);
        if end_ms > total_show_duration_ms {
            total_show_duration_ms = end_ms;
        }

        if cue.bpm_milli < 20_000 || cue.bpm_milli > 300_000 {
            push_issue(
                &mut issues,
                CueValidationCode::InvalidTempo,
                CueValidationSeverity::Error,
                Some(cue_id_ref),
                None,
                format!(
                    "Cue {cue_id_ref} 的速度值（{} mBPM）超出允许范围（20000 至 300000）。",
                    cue.bpm_milli
                ),
            );
        }

        if cue.time_sig_numerator == 0
            || cue.time_sig_numerator > 32
            || !is_power_of_two_denominator(cue.time_sig_denominator)
        {
            push_issue(
                &mut issues,
                CueValidationCode::InvalidTimeSignature,
                CueValidationSeverity::Error,
                Some(cue_id_ref),
                None,
                format!(
                    "Cue {cue_id_ref} 的拍号无效（{}/{}）。",
                    cue.time_sig_numerator, cue.time_sig_denominator
                ),
            );
        }

        match cue.trigger {
            CueTriggerMode::Immediate | CueTriggerMode::ManualArm => {}
            CueTriggerMode::BarBeatQuantized { bar, beat } => {
                if bar == 0 || beat == 0 || beat > cue.time_sig_numerator.max(1) {
                    push_issue(
                        &mut issues,
                        CueValidationCode::InvalidTriggerQuantization,
                        CueValidationSeverity::Error,
                        Some(cue_id_ref),
                        None,
                        format!(
                            "Cue {cue_id_ref} 的小节拍量化触发点无效（第 {bar} 小节第 {beat} 拍）。"
                        ),
                    );
                }
            }
            CueTriggerMode::FollowPrevious { delay_ms } => {
                if cue_pos == 0 {
                    push_issue(
                        &mut issues,
                        CueValidationCode::FollowOnFirstCue,
                        CueValidationSeverity::Error,
                        Some(cue_id_ref),
                        None,
                        format!("首条 Cue {cue_id_ref} 不能设置为跟随上一条自动触发。"),
                    );
                }
                if delay_ms > policy.max_follow_delay_ms {
                    push_issue(
                        &mut issues,
                        CueValidationCode::FollowDelayExceeded,
                        CueValidationSeverity::Error,
                        Some(cue_id_ref),
                        None,
                        format!(
                            "Cue {cue_id_ref} 的跟随延迟（{delay_ms} ms）超出上限（{} ms）。",
                            policy.max_follow_delay_ms
                        ),
                    );
                }
            }
        }

        if cue.crossfade_ms > policy.max_crossfade_ms {
            push_issue(
                &mut issues,
                CueValidationCode::CrossfadeExceeded,
                CueValidationSeverity::Error,
                Some(cue_id_ref),
                None,
                format!(
                    "Cue {cue_id_ref} 的交叉淡化时长（{} ms）超出上限（{} ms）。",
                    cue.crossfade_ms, policy.max_crossfade_ms
                ),
            );
        }

        if cue.steps.len() > policy.max_programs_per_cue {
            push_issue(
                &mut issues,
                CueValidationCode::TooManyStepsInCue,
                CueValidationSeverity::Error,
                Some(cue_id_ref),
                None,
                format!(
                    "Cue {cue_id_ref} 包含 {} 条切换步骤，超出单 Cue 上限（{}）。",
                    cue.steps.len(),
                    policy.max_programs_per_cue
                ),
            );
        }

        let mut seen_step_ids = BTreeSet::new();
        let mut seen_device_channels_in_cue = BTreeSet::new();

        for step in &cue.steps {
            total_steps += 1;
            let step_id_ref = step.step_id.as_str();
            let channel_value = step.address.channel.value();
            unique_channels.insert(channel_value);

            if step.step_id.trim().is_empty() {
                push_issue(
                    &mut issues,
                    CueValidationCode::EmptyStepId,
                    CueValidationSeverity::Error,
                    Some(cue_id_ref),
                    Some(step_id_ref),
                    format!("Cue {cue_id_ref} 存在空的步骤标识。"),
                );
            } else if !seen_step_ids.insert(step.step_id.clone()) {
                push_issue(
                    &mut issues,
                    CueValidationCode::DuplicateStepId,
                    CueValidationSeverity::Error,
                    Some(cue_id_ref),
                    Some(step_id_ref),
                    format!("Cue {cue_id_ref} 存在重复的步骤标识：{step_id_ref}。"),
                );
            }

            if step.target_device.trim().is_empty() {
                push_issue(
                    &mut issues,
                    CueValidationCode::EmptyTargetDevice,
                    CueValidationSeverity::Error,
                    Some(cue_id_ref),
                    Some(step_id_ref),
                    format!("步骤 {step_id_ref} 的目标设备名称不能为空。"),
                );
            }

            if let Some(bank) = step.address.bank {
                if bank.msb > 127 || bank.lsb > 127 {
                    push_issue(
                        &mut issues,
                        CueValidationCode::InvalidBankValue,
                        CueValidationSeverity::Error,
                        Some(cue_id_ref),
                        Some(step_id_ref),
                        format!(
                            "步骤 {step_id_ref} 的音色库地址越界（MSB={}, LSB={}）。",
                            bank.msb, bank.lsb
                        ),
                    );
                }
            } else if policy.require_explicit_bank {
                push_issue(
                    &mut issues,
                    CueValidationCode::MissingExplicitBank,
                    CueValidationSeverity::Error,
                    Some(cue_id_ref),
                    Some(step_id_ref),
                    format!("步骤 {step_id_ref} 缺少显式音色库地址（MSB/LSB）。"),
                );
            }

            if step.address.program > 127 {
                push_issue(
                    &mut issues,
                    CueValidationCode::InvalidProgramValue,
                    CueValidationSeverity::Error,
                    Some(cue_id_ref),
                    Some(step_id_ref),
                    format!(
                        "步骤 {step_id_ref} 的 Program 编号越界（{}）。",
                        step.address.program
                    ),
                );
            }

            if step.lead_time_ms > policy.max_lead_time_ms {
                push_issue(
                    &mut issues,
                    CueValidationCode::LeadTimeExceeded,
                    CueValidationSeverity::Error,
                    Some(cue_id_ref),
                    Some(step_id_ref),
                    format!(
                        "步骤 {step_id_ref} 的提前发送量（{} ms）超出上限（{} ms）。",
                        step.lead_time_ms, policy.max_lead_time_ms
                    ),
                );
            }

            let dispatch_time_ms = match cue.timeline_ms.checked_sub(u64::from(step.lead_time_ms)) {
                Some(ts) => ts,
                None => {
                    push_issue(
                        &mut issues,
                        CueValidationCode::LeadTimeUnderflow,
                        CueValidationSeverity::Error,
                        Some(cue_id_ref),
                        Some(step_id_ref),
                        format!(
                            "步骤 {step_id_ref} 的提前发送量（{} ms）大于所在 Cue 时间轴位置（{} ms）。",
                            step.lead_time_ms, cue.timeline_ms
                        ),
                    );
                    0
                }
            };

            let key = (step.target_device.clone(), channel_value);
            if !seen_device_channels_in_cue.insert(key.clone()) {
                push_issue(
                    &mut issues,
                    CueValidationCode::DuplicateChannelDispatchInCue,
                    CueValidationSeverity::Warning,
                    Some(cue_id_ref),
                    Some(step_id_ref),
                    format!(
                        "同一 Cue {cue_id_ref} 内向设备 {} 的通道 {channel_value} 发送了多次 Program Change。",
                        step.target_device
                    ),
                );
            }

            if let Some((prev_ts, prev_bank, prev_program)) =
                last_dispatch_by_device_channel.get(&key)
            {
                if dispatch_time_ms >= *prev_ts
                    && dispatch_time_ms - *prev_ts < policy.min_switch_interval_ms
                {
                    push_issue(
                        &mut issues,
                        CueValidationCode::SwitchIntervalTooShort,
                        CueValidationSeverity::Error,
                        Some(cue_id_ref),
                        Some(step_id_ref),
                        format!(
                            "设备 {} 通道 {channel_value} 的连续切换间隔（{} ms）低于安全下限（{} ms）。",
                            step.target_device,
                            dispatch_time_ms - *prev_ts,
                            policy.min_switch_interval_ms
                        ),
                    );
                }

                if *prev_bank == step.address.bank && *prev_program == step.address.program {
                    push_issue(
                        &mut issues,
                        CueValidationCode::RedundantSameProgramSwitch,
                        CueValidationSeverity::Warning,
                        Some(cue_id_ref),
                        Some(step_id_ref),
                        format!(
                            "设备 {} 通道 {channel_value} 重复切换至相同音色（Program {}）。",
                            step.target_device, step.address.program
                        ),
                    );
                }
            }

            last_dispatch_by_device_channel.insert(
                key.clone(),
                (dispatch_time_ms, step.address.bank, step.address.program),
            );

            let emits_bank = match step.address.bank {
                Some(bank) => {
                    if step.send_bank_if_changed {
                        let changed = last_bank_by_device_channel.get(&key).copied() != Some(bank);
                        last_bank_by_device_channel.insert(key, bank);
                        changed
                    } else {
                        last_bank_by_device_channel.insert(key, bank);
                        true
                    }
                }
                None => false,
            };

            estimated_midi_messages += if emits_bank { 3 } else { 1 };
        }
    }

    if let Some(cap) = policy.max_total_duration_ms
        && total_show_duration_ms > cap
    {
        push_issue(
            &mut issues,
            CueValidationCode::DurationCapExceeded,
            CueValidationSeverity::Error,
            None,
            None,
            format!("演出总时长（{total_show_duration_ms} ms）超出设定上限（{cap} ms）。"),
        );
    }

    let valid = !issues
        .iter()
        .any(|issue| issue.severity == CueValidationSeverity::Error);

    CueValidationReport {
        valid,
        total_cues: spec.cues.len(),
        total_steps,
        unique_songs: unique_songs.len(),
        unique_channels: unique_channels.len(),
        estimated_midi_messages,
        total_show_duration_ms,
        issues,
    }
}

pub fn compile_dispatch_plan(
    spec: &CueSheetSpec,
    policy: &CueSafetyPolicy,
) -> Result<Vec<PlannedMidiDispatch>, CueSheetError> {
    let report = validate_cue_sheet(spec, policy);
    if report.has_errors() {
        let first_message = report
            .issues
            .iter()
            .find(|issue| issue.severity == CueValidationSeverity::Error)
            .map(|issue| issue.message.clone())
            .unwrap_or_else(|| String::from("未知校验错误。"));
        return Err(CueSheetError::ValidationFailed {
            error_count: report.error_count(),
            first_message,
        });
    }

    let mut last_bank_by_device_channel: BTreeMap<(String, u8), BankSelectAddress> =
        BTreeMap::new();
    let mut plan = Vec::new();

    for cue in &spec.cues {
        for step in &cue.steps {
            let channel = step.address.channel.value();
            let key = (step.target_device.clone(), channel);
            let dispatch_time_ms = cue.timeline_ms.saturating_sub(u64::from(step.lead_time_ms));
            let (bank_msb, bank_lsb, emits_bank_select) = match step.address.bank {
                Some(bank) => {
                    let changed = last_bank_by_device_channel.get(&key).copied() != Some(bank);
                    last_bank_by_device_channel.insert(key, bank);
                    let emit = if step.send_bank_if_changed {
                        changed
                    } else {
                        true
                    };
                    (Some(bank.msb), Some(bank.lsb), emit)
                }
                None => (None, None, false),
            };

            plan.push(PlannedMidiDispatch {
                dispatch_time_ms,
                cue_id: cue.cue_id.clone(),
                step_id: step.step_id.clone(),
                target_device: step.target_device.clone(),
                channel,
                bank_msb,
                bank_lsb,
                program: step.address.program,
                emits_bank_select,
            });
        }
    }

    plan.sort_by(|a, b| {
        a.dispatch_time_ms
            .cmp(&b.dispatch_time_ms)
            .then_with(|| a.target_device.cmp(&b.target_device))
            .then_with(|| a.channel.cmp(&b.channel))
            .then_with(|| a.cue_id.cmp(&b.cue_id))
            .then_with(|| a.step_id.cmp(&b.step_id))
    });

    Ok(plan)
}

pub fn summarize_channel_usage(spec: &CueSheetSpec) -> BTreeMap<u8, usize> {
    let mut counts = BTreeMap::new();
    for cue in &spec.cues {
        for step in &cue.steps {
            let channel = step.address.channel.value();
            let entry = counts.entry(channel).or_insert(0);
            *entry += 1;
        }
    }
    counts
}

pub fn collect_device_targets(spec: &CueSheetSpec) -> BTreeSet<String> {
    let mut devices = BTreeSet::new();
    for cue in &spec.cues {
        for step in &cue.steps {
            if !step.target_device.trim().is_empty() {
                devices.insert(step.target_device.clone());
            }
        }
    }
    devices
}

pub fn format_issue_summary(report: &CueValidationReport) -> String {
    if report.issues.is_empty() {
        return format!(
            "校验通过：共 {} 条 Cue、{} 条切换步骤、{} 首歌、{} 个 MIDI 通道，预计发送 {} 条 MIDI 消息。",
            report.total_cues,
            report.total_steps,
            report.unique_songs,
            report.unique_channels,
            report.estimated_midi_messages
        );
    }

    let mut lines = Vec::new();
    lines.push(format!(
        "校验结果：错误 {} 项，警告 {} 项（总 Cue {} 条，步骤 {} 条）。",
        report.error_count(),
        report.warning_count(),
        report.total_cues,
        report.total_steps
    ));

    for issue in &report.issues {
        let level = match issue.severity {
            CueValidationSeverity::Error => "错误",
            CueValidationSeverity::Warning => "警告",
        };
        lines.push(format!("[{level}] {}", issue.message));
    }

    lines.join("\n")
}

#[cfg(test)]
mod tests;
