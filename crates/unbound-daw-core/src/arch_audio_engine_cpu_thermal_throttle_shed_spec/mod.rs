use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_WORKLOADS: usize = 512;
const MAX_HISTORY_LEN: usize = 256;
const BPS_SCALE: u32 = 10_000;
const MIN_TEMP_DECI_C: i32 = -400;
const MAX_TEMP_DECI_C: i32 = 1_250;
const MIN_FREQ_MHZ: u32 = 100;
const MAX_FREQ_MHZ: u32 = 10_000;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThermalShedError {
    InvalidTemperature {
        label: &'static str,
        value_deci_c: i32,
    },
    InvalidThresholdOrder {
        detail: &'static str,
    },
    InvalidHysteresis {
        value_deci_c: i32,
    },
    InvalidFrequency {
        current_mhz: u32,
        base_mhz: u32,
    },
    InvalidRatioBps {
        label: &'static str,
        value_bps: u32,
    },
    InvalidDwellTicks {
        label: &'static str,
        ticks: u64,
    },
    InvalidMaxActions {
        max_actions: usize,
    },
    EmptyWorkloadName,
    DuplicateWorkloadId {
        id: u64,
    },
    WorkloadNotFound {
        id: u64,
    },
    WorkloadCapacityExceeded {
        limit: usize,
    },
    NonMonotonicTick {
        previous_tick: u64,
        incoming_tick: u64,
    },
    ProtectedWorkloadCannotShed {
        id: u64,
    },
    ActionNotSupported {
        id: u64,
        action: ShedAction,
    },
    InvalidActionSaving {
        id: u64,
        saving_bps: u32,
        estimated_load_bps: u32,
    },
    InvalidStateTransition {
        id: u64,
        from: ShedState,
        to: ShedState,
    },
    FanPercentOutOfRange {
        percent: u8,
    },
    AuditInvariantViolated {
        reason: String,
    },
}

impl ThermalShedError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidTemperature {
                label,
                value_deci_c,
            } => format!(
                "温度参数「{label}」超出合法范围（-40.0℃ 至 125.0℃），当前值：{:.1}℃",
                (*value_deci_c as f64) / 10.0
            ),
            Self::InvalidThresholdOrder { detail } => {
                format!("温控阈值顺序非法：{detail}")
            }
            Self::InvalidHysteresis { value_deci_c } => format!(
                "迟滞带宽非法，当前值：{:.1}℃（须大于 0 且不超过 20.0℃）",
                (*value_deci_c as f64) / 10.0
            ),
            Self::InvalidFrequency {
                current_mhz,
                base_mhz,
            } => format!(
                "CPU 频率采样非法：当前 {current_mhz} MHz，基准 {base_mhz} MHz（须在 100 至 10000 MHz 范围内）"
            ),
            Self::InvalidRatioBps { label, value_bps } => {
                format!("比例参数「{label}」超出合法范围（0 至 10000 bps），当前值：{value_bps}")
            }
            Self::InvalidDwellTicks { label, ticks } => {
                format!("驻留周期参数「{label}」必须大于 0，当前值：{ticks}")
            }
            Self::InvalidMaxActions { max_actions } => {
                format!("单周期最大卸载动作数必须大于 0，当前值：{max_actions}")
            }
            Self::EmptyWorkloadName => String::from("负载节点名称不能为空"),
            Self::DuplicateWorkloadId { id } => format!("负载节点编号重复：{id}"),
            Self::WorkloadNotFound { id } => format!("未找到指定负载节点：{id}"),
            Self::WorkloadCapacityExceeded { limit } => {
                format!("负载节点数量已达上限（最大 {limit} 个）")
            }
            Self::NonMonotonicTick {
                previous_tick,
                incoming_tick,
            } => {
                format!("采样时钟未严格单调递增：上一周期 {previous_tick}，新周期 {incoming_tick}")
            }
            Self::ProtectedWorkloadCannotShed { id } => {
                format!("受保护的关键负载节点禁止卸载：{id}")
            }
            Self::ActionNotSupported { id, action } => {
                format!("负载节点 {id} 不支持降级动作「{}」", action.label_zh())
            }
            Self::InvalidActionSaving {
                id,
                saving_bps,
                estimated_load_bps,
            } => format!(
                "负载节点 {id} 的动作节省预算非法：节省 {saving_bps} bps 超过预估负载 {estimated_load_bps} bps"
            ),
            Self::InvalidStateTransition { id, from, to } => format!(
                "负载节点 {id} 的状态迁移非法：无法从「{}」迁移至「{}」",
                from.label_zh(),
                to.label_zh()
            ),
            Self::FanPercentOutOfRange { percent } => {
                format!("风扇转速百分比超出合法范围（0 至 100），当前值：{percent}%")
            }
            Self::AuditInvariantViolated { reason } => {
                format!("温控卸载不变量审计失败：{reason}")
            }
        }
    }
}

impl fmt::Display for ThermalShedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ThermalShedError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThermalLevel {
    Nominal,
    Elevated,
    Warm,
    Throttled,
    Critical,
}

impl ThermalLevel {
    pub fn rank(self) -> u8 {
        match self {
            Self::Nominal => 0,
            Self::Elevated => 1,
            Self::Warm => 2,
            Self::Throttled => 3,
            Self::Critical => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nominal => "正常",
            Self::Elevated => "轻微升温",
            Self::Warm => "温升告警",
            Self::Throttled => "降频受限",
            Self::Critical => "临界过热",
        }
    }

    pub fn default_budget_ceiling_bps(self) -> u32 {
        match self {
            Self::Nominal => 9_500,
            Self::Elevated => 8_500,
            Self::Warm => 7_200,
            Self::Throttled => 5_500,
            Self::Critical => 3_800,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorkloadKind {
    UiMetering,
    SpectrumAnalyzer,
    BackgroundBounce,
    Oversampling,
    ConvolutionTail,
    SendEffect,
    InsertPlugin,
    SynthesizerVoice,
    AudioMonitorBus,
    MasterLimiter,
}

impl WorkloadKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UiMetering => "界面电平表",
            Self::SpectrumAnalyzer => "频谱分析器",
            Self::BackgroundBounce => "后台并轨渲染",
            Self::Oversampling => "过采样处理",
            Self::ConvolutionTail => "卷积混响尾音",
            Self::SendEffect => "发送总线效果器",
            Self::InsertPlugin => "插入效果插件",
            Self::SynthesizerVoice => "合成器复音",
            Self::AudioMonitorBus => "音频监听总线",
            Self::MasterLimiter => "母带限制器",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorkloadPriority {
    Disposable,
    Low,
    Normal,
    High,
    CriticalProtected,
}

impl WorkloadPriority {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disposable => "可丢弃",
            Self::Low => "低优先级",
            Self::Normal => "普通优先级",
            Self::High => "高优先级",
            Self::CriticalProtected => "关键受保护",
        }
    }

    pub fn is_protected(self) -> bool {
        matches!(self, Self::CriticalProtected)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShedAction {
    None,
    ReduceRefreshRate,
    HalveOversampling,
    LimitVoices,
    TruncateTail,
    BypassSmooth,
    FreezeOrSuspend,
}

impl ShedAction {
    pub fn severity(self) -> u8 {
        match self {
            Self::None => 0,
            Self::ReduceRefreshRate => 1,
            Self::HalveOversampling => 2,
            Self::LimitVoices => 3,
            Self::TruncateTail => 4,
            Self::BypassSmooth => 5,
            Self::FreezeOrSuspend => 6,
        }
    }

    pub fn target_state(self) -> ShedState {
        match self {
            Self::None => ShedState::Active,
            Self::ReduceRefreshRate
            | Self::HalveOversampling
            | Self::LimitVoices
            | Self::TruncateTail => ShedState::Degraded,
            Self::BypassSmooth => ShedState::Bypassed,
            Self::FreezeOrSuspend => ShedState::Suspended,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无动作",
            Self::ReduceRefreshRate => "降低刷新率",
            Self::HalveOversampling => "过采样减半",
            Self::LimitVoices => "限制复音数",
            Self::TruncateTail => "缩短混响尾音",
            Self::BypassSmooth => "平滑旁通",
            Self::FreezeOrSuspend => "冻结或挂起",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShedState {
    Active,
    Degraded,
    Bypassed,
    Suspended,
}

impl ShedState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "正常运行",
            Self::Degraded => "已降级",
            Self::Bypassed => "已旁通",
            Self::Suspended => "已挂起",
        }
    }

    pub fn can_transition_to(self, target: Self) -> bool {
        matches!(
            (self, target),
            (Self::Active, Self::Active)
                | (Self::Active, Self::Degraded)
                | (Self::Active, Self::Bypassed)
                | (Self::Active, Self::Suspended)
                | (Self::Degraded, Self::Active)
                | (Self::Degraded, Self::Degraded)
                | (Self::Degraded, Self::Bypassed)
                | (Self::Degraded, Self::Suspended)
                | (Self::Bypassed, Self::Active)
                | (Self::Bypassed, Self::Degraded)
                | (Self::Bypassed, Self::Suspended)
                | (Self::Suspended, Self::Active)
                | (Self::Suspended, Self::Degraded)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrottlePolicy {
    pub elevated_temp_deci_c: i32,
    pub warm_temp_deci_c: i32,
    pub throttled_temp_deci_c: i32,
    pub critical_temp_deci_c: i32,
    pub hysteresis_deci_c: i32,
    pub warm_freq_ratio_bps: u32,
    pub throttled_freq_ratio_bps: u32,
    pub critical_freq_ratio_bps: u32,
    pub target_dsp_load_bps: u32,
    pub recover_headroom_bps: u32,
    pub escalate_dwell_ticks: u64,
    pub recover_dwell_ticks: u64,
    pub cooldown_ticks: u64,
    pub max_actions_per_tick: usize,
    pub fast_escalate_on_xrun: bool,
    pub battery_temp_offset_deci_c: i32,
}

impl ThrottlePolicy {
    pub fn desktop_balanced() -> Self {
        Self {
            elevated_temp_deci_c: 680,
            warm_temp_deci_c: 780,
            throttled_temp_deci_c: 860,
            critical_temp_deci_c: 940,
            hysteresis_deci_c: 40,
            warm_freq_ratio_bps: 8_800,
            throttled_freq_ratio_bps: 7_500,
            critical_freq_ratio_bps: 5_500,
            target_dsp_load_bps: 7_800,
            recover_headroom_bps: 800,
            escalate_dwell_ticks: 2,
            recover_dwell_ticks: 4,
            cooldown_ticks: 2,
            max_actions_per_tick: 3,
            fast_escalate_on_xrun: true,
            battery_temp_offset_deci_c: 40,
        }
    }

    pub fn laptop_quiet() -> Self {
        Self {
            elevated_temp_deci_c: 620,
            warm_temp_deci_c: 720,
            throttled_temp_deci_c: 800,
            critical_temp_deci_c: 890,
            hysteresis_deci_c: 50,
            warm_freq_ratio_bps: 9_000,
            throttled_freq_ratio_bps: 7_800,
            critical_freq_ratio_bps: 6_000,
            target_dsp_load_bps: 7_000,
            recover_headroom_bps: 1_000,
            escalate_dwell_ticks: 1,
            recover_dwell_ticks: 5,
            cooldown_ticks: 2,
            max_actions_per_tick: 4,
            fast_escalate_on_xrun: true,
            battery_temp_offset_deci_c: 60,
        }
    }

    pub fn live_performance_strict() -> Self {
        Self {
            elevated_temp_deci_c: 650,
            warm_temp_deci_c: 740,
            throttled_temp_deci_c: 820,
            critical_temp_deci_c: 900,
            hysteresis_deci_c: 45,
            warm_freq_ratio_bps: 9_200,
            throttled_freq_ratio_bps: 8_200,
            critical_freq_ratio_bps: 6_500,
            target_dsp_load_bps: 6_500,
            recover_headroom_bps: 1_200,
            escalate_dwell_ticks: 1,
            recover_dwell_ticks: 6,
            cooldown_ticks: 3,
            max_actions_per_tick: 4,
            fast_escalate_on_xrun: true,
            battery_temp_offset_deci_c: 50,
        }
    }

    pub fn validate(&self) -> Result<(), ThermalShedError> {
        validate_temp("轻微升温阈值", self.elevated_temp_deci_c)?;
        validate_temp("温升告警阈值", self.warm_temp_deci_c)?;
        validate_temp("降频受限阈值", self.throttled_temp_deci_c)?;
        validate_temp("临界过热阈值", self.critical_temp_deci_c)?;

        if !(self.elevated_temp_deci_c < self.warm_temp_deci_c
            && self.warm_temp_deci_c < self.throttled_temp_deci_c
            && self.throttled_temp_deci_c < self.critical_temp_deci_c)
        {
            return Err(ThermalShedError::InvalidThresholdOrder {
                detail: "温度阈值必须严格递增（轻微升温 < 温升告警 < 降频受限 < 临界过热）",
            });
        }

        if self.hysteresis_deci_c <= 0 || self.hysteresis_deci_c > 200 {
            return Err(ThermalShedError::InvalidHysteresis {
                value_deci_c: self.hysteresis_deci_c,
            });
        }

        if self.battery_temp_offset_deci_c < 0 || self.battery_temp_offset_deci_c > 200 {
            return Err(ThermalShedError::InvalidThresholdOrder {
                detail: "电池模式温度偏置必须在 0.0℃ 至 20.0℃ 范围内",
            });
        }

        validate_ratio_bps("温升告警频率比", self.warm_freq_ratio_bps)?;
        validate_ratio_bps("降频受限频率比", self.throttled_freq_ratio_bps)?;
        validate_ratio_bps("临界过热频率比", self.critical_freq_ratio_bps)?;

        if !(self.warm_freq_ratio_bps > self.throttled_freq_ratio_bps
            && self.throttled_freq_ratio_bps > self.critical_freq_ratio_bps)
        {
            return Err(ThermalShedError::InvalidThresholdOrder {
                detail: "频率降频比例阈值必须严格递减（温升告警 > 降频受限 > 临界过热）",
            });
        }

        validate_ratio_bps("目标 DSP 负载上限", self.target_dsp_load_bps)?;
        validate_ratio_bps("恢复安全裕量", self.recover_headroom_bps)?;

        if self.recover_headroom_bps >= self.target_dsp_load_bps {
            return Err(ThermalShedError::InvalidThresholdOrder {
                detail: "恢复安全裕量必须小于目标 DSP 负载上限",
            });
        }

        if self.escalate_dwell_ticks == 0 {
            return Err(ThermalShedError::InvalidDwellTicks {
                label: "升级驻留周期",
                ticks: self.escalate_dwell_ticks,
            });
        }

        if self.recover_dwell_ticks == 0 {
            return Err(ThermalShedError::InvalidDwellTicks {
                label: "恢复驻留周期",
                ticks: self.recover_dwell_ticks,
            });
        }

        if self.max_actions_per_tick == 0 {
            return Err(ThermalShedError::InvalidMaxActions {
                max_actions: self.max_actions_per_tick,
            });
        }

        Ok(())
    }

    pub fn classify_sample(&self, sample: &ThermalSample) -> ThermalLevel {
        let effective_temp = sample.effective_temp_deci_c()
            + if sample.on_battery {
                self.battery_temp_offset_deci_c
            } else {
                0
            };
        let freq_bps = sample.freq_ratio_bps();

        let temp_level = if effective_temp >= self.critical_temp_deci_c {
            ThermalLevel::Critical
        } else if effective_temp >= self.throttled_temp_deci_c {
            ThermalLevel::Throttled
        } else if effective_temp >= self.warm_temp_deci_c {
            ThermalLevel::Warm
        } else if effective_temp >= self.elevated_temp_deci_c {
            ThermalLevel::Elevated
        } else {
            ThermalLevel::Nominal
        };

        let freq_level = if freq_bps <= self.critical_freq_ratio_bps {
            ThermalLevel::Critical
        } else if freq_bps <= self.throttled_freq_ratio_bps {
            ThermalLevel::Throttled
        } else if freq_bps <= self.warm_freq_ratio_bps {
            ThermalLevel::Warm
        } else if sample.power_limit_active {
            ThermalLevel::Elevated
        } else {
            ThermalLevel::Nominal
        };

        if temp_level >= freq_level {
            temp_level
        } else {
            freq_level
        }
    }

    pub fn can_recover_one_step(&self, current: ThermalLevel, sample: &ThermalSample) -> bool {
        let effective_temp = sample.effective_temp_deci_c()
            + if sample.on_battery {
                self.battery_temp_offset_deci_c
            } else {
                0
            };
        let freq_bps = sample.freq_ratio_bps();
        let h = self.hysteresis_deci_c;

        match current {
            ThermalLevel::Nominal => false,
            ThermalLevel::Elevated => {
                effective_temp <= self.elevated_temp_deci_c - h && !sample.power_limit_active
            }
            ThermalLevel::Warm => {
                effective_temp <= self.warm_temp_deci_c - h
                    && freq_bps > self.warm_freq_ratio_bps.saturating_add(250)
            }
            ThermalLevel::Throttled => {
                effective_temp <= self.throttled_temp_deci_c - h
                    && freq_bps > self.throttled_freq_ratio_bps.saturating_add(300)
            }
            ThermalLevel::Critical => {
                effective_temp <= self.critical_temp_deci_c - h
                    && freq_bps > self.critical_freq_ratio_bps.saturating_add(350)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThermalSample {
    pub tick: u64,
    pub package_temp_deci_c: i32,
    pub hotspot_temp_deci_c: i32,
    pub current_freq_mhz: u32,
    pub base_freq_mhz: u32,
    pub dsp_load_bps: u32,
    pub xrun_delta: u32,
    pub on_battery: bool,
    pub fan_rpm_percent: u8,
    pub power_limit_active: bool,
}

impl ThermalSample {
    pub fn validate(&self) -> Result<(), ThermalShedError> {
        validate_temp("封装温度", self.package_temp_deci_c)?;
        validate_temp("热点温度", self.hotspot_temp_deci_c)?;

        if self.current_freq_mhz < MIN_FREQ_MHZ
            || self.current_freq_mhz > MAX_FREQ_MHZ
            || self.base_freq_mhz < MIN_FREQ_MHZ
            || self.base_freq_mhz > MAX_FREQ_MHZ
        {
            return Err(ThermalShedError::InvalidFrequency {
                current_mhz: self.current_freq_mhz,
                base_mhz: self.base_freq_mhz,
            });
        }

        validate_ratio_bps("DSP 实时负载", self.dsp_load_bps)?;

        if self.fan_rpm_percent > 100 {
            return Err(ThermalShedError::FanPercentOutOfRange {
                percent: self.fan_rpm_percent,
            });
        }

        Ok(())
    }

    pub fn effective_temp_deci_c(&self) -> i32 {
        if self.hotspot_temp_deci_c > self.package_temp_deci_c {
            self.hotspot_temp_deci_c
        } else {
            self.package_temp_deci_c
        }
    }

    pub fn freq_ratio_bps(&self) -> u32 {
        let ratio = (self.current_freq_mhz as u64).saturating_mul(BPS_SCALE as u64)
            / (self.base_freq_mhz.max(1) as u64);
        if ratio > BPS_SCALE as u64 {
            BPS_SCALE
        } else {
            ratio as u32
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkloadNode {
    pub id: u64,
    pub name: String,
    pub kind: WorkloadKind,
    pub priority: WorkloadPriority,
    pub estimated_load_bps: u32,
    pub active_load_bps: u32,
    pub state: ShedState,
    pub applied_action: ShedAction,
    pub min_level_to_shed: ThermalLevel,
    pub protected_for_recording: bool,
    pub action_savings_bps: BTreeMap<ShedAction, u32>,
    pub last_changed_tick: u64,
    pub transition_count: u64,
}

impl WorkloadNode {
    pub fn new(
        id: u64,
        name: impl Into<String>,
        kind: WorkloadKind,
        priority: WorkloadPriority,
        estimated_load_bps: u32,
        min_level_to_shed: ThermalLevel,
        action_savings_bps: BTreeMap<ShedAction, u32>,
    ) -> Result<Self, ThermalShedError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(ThermalShedError::EmptyWorkloadName);
        }
        validate_ratio_bps("预估负载预算", estimated_load_bps)?;
        for (&action, &saving) in &action_savings_bps {
            if action == ShedAction::None {
                continue;
            }
            if saving > estimated_load_bps {
                return Err(ThermalShedError::InvalidActionSaving {
                    id,
                    saving_bps: saving,
                    estimated_load_bps,
                });
            }
        }
        Ok(Self {
            id,
            name,
            kind,
            priority,
            estimated_load_bps,
            active_load_bps: estimated_load_bps,
            state: ShedState::Active,
            applied_action: ShedAction::None,
            min_level_to_shed,
            protected_for_recording: false,
            action_savings_bps,
            last_changed_tick: 0,
            transition_count: 0,
        })
    }

    pub fn is_protected(&self) -> bool {
        self.priority.is_protected() || self.protected_for_recording
    }

    pub fn current_saving_bps(&self) -> u32 {
        self.estimated_load_bps.saturating_sub(self.active_load_bps)
    }

    pub fn next_shed_candidate(&self, level: ThermalLevel) -> Option<(ShedAction, u32)> {
        if self.is_protected() || level < self.min_level_to_shed {
            return None;
        }
        let current_sev = self.applied_action.severity();
        let mut best: Option<(ShedAction, u32)> = None;
        for (&action, &saving) in &self.action_savings_bps {
            if action == ShedAction::None || action.severity() <= current_sev {
                continue;
            }
            let target_state = action.target_state();
            if !self.state.can_transition_to(target_state) {
                continue;
            }
            let incremental = saving.saturating_sub(self.current_saving_bps());
            if incremental == 0 {
                continue;
            }
            match best {
                None => best = Some((action, incremental)),
                Some((best_action, best_inc)) => {
                    let prefer_stronger =
                        matches!(level, ThermalLevel::Critical | ThermalLevel::Throttled);
                    let better = if prefer_stronger {
                        incremental > best_inc
                            || (incremental == best_inc
                                && action.severity() < best_action.severity())
                    } else {
                        action.severity() < best_action.severity()
                            || (action.severity() == best_action.severity()
                                && incremental > best_inc)
                    };
                    if better {
                        best = Some((action, incremental));
                    }
                }
            }
        }
        best
    }

    pub fn restore_cost_bps(&self) -> u32 {
        self.current_saving_bps()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShedCommand {
    pub workload_id: u64,
    pub workload_name: String,
    pub from_state: ShedState,
    pub to_state: ShedState,
    pub action: ShedAction,
    pub estimated_saving_bps: u32,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryCommand {
    pub workload_id: u64,
    pub workload_name: String,
    pub from_state: ShedState,
    pub to_state: ShedState,
    pub restored_load_bps: u32,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShedDecision {
    pub tick: u64,
    pub previous_level: ThermalLevel,
    pub new_level: ThermalLevel,
    pub effective_temp_deci_c: i32,
    pub freq_ratio_bps: u32,
    pub target_budget_bps: u32,
    pub observed_dsp_load_bps: u32,
    pub projected_dsp_load_bps: u32,
    pub shed_commands: Vec<ShedCommand>,
    pub recovery_commands: Vec<RecoveryCommand>,
    pub note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThermalSnapshot {
    pub tick: u64,
    pub level: ThermalLevel,
    pub effective_temp_deci_c: i32,
    pub freq_ratio_bps: u32,
    pub dsp_load_bps: u32,
    pub shed_count: usize,
    pub saved_load_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThermalAuditReport {
    pub current_level: ThermalLevel,
    pub total_workloads: usize,
    pub shed_workload_count: usize,
    pub protected_workload_count: usize,
    pub nominal_load_bps: u32,
    pub active_load_bps: u32,
    pub saved_load_bps: u32,
    pub health_score_bps: u32,
    pub checksum: u64,
    pub invariant_ok: bool,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ThermalThrottleShedCoordinator {
    policy: ThrottlePolicy,
    current_level: ThermalLevel,
    pending_level: Option<ThermalLevel>,
    pending_dwell_ticks: u64,
    last_tick: Option<u64>,
    last_action_tick: Option<u64>,
    total_ticks: u64,
    total_shed_actions: u64,
    total_restore_actions: u64,
    total_xruns: u64,
    workloads: BTreeMap<u64, WorkloadNode>,
    protected_ids: BTreeSet<u64>,
    history: Vec<ThermalSnapshot>,
}

impl ThermalThrottleShedCoordinator {
    pub fn new(policy: ThrottlePolicy) -> Result<Self, ThermalShedError> {
        policy.validate()?;
        Ok(Self {
            policy,
            current_level: ThermalLevel::Nominal,
            pending_level: None,
            pending_dwell_ticks: 0,
            last_tick: None,
            last_action_tick: None,
            total_ticks: 0,
            total_shed_actions: 0,
            total_restore_actions: 0,
            total_xruns: 0,
            workloads: BTreeMap::new(),
            protected_ids: BTreeSet::new(),
            history: Vec::new(),
        })
    }

    pub fn policy(&self) -> &ThrottlePolicy {
        &self.policy
    }

    pub fn current_level(&self) -> ThermalLevel {
        self.current_level
    }

    pub fn total_shed_actions(&self) -> u64 {
        self.total_shed_actions
    }

    pub fn total_restore_actions(&self) -> u64 {
        self.total_restore_actions
    }

    pub fn history(&self) -> &[ThermalSnapshot] {
        &self.history
    }

    pub fn workload(&self, id: u64) -> Option<&WorkloadNode> {
        self.workloads.get(&id)
    }

    pub fn register_workload(&mut self, node: WorkloadNode) -> Result<(), ThermalShedError> {
        if self.workloads.len() >= MAX_WORKLOADS {
            return Err(ThermalShedError::WorkloadCapacityExceeded {
                limit: MAX_WORKLOADS,
            });
        }
        if self.workloads.contains_key(&node.id) {
            return Err(ThermalShedError::DuplicateWorkloadId { id: node.id });
        }
        if node.is_protected() {
            self.protected_ids.insert(node.id);
        }
        self.workloads.insert(node.id, node);
        Ok(())
    }

    pub fn unregister_workload(&mut self, id: u64) -> Result<WorkloadNode, ThermalShedError> {
        self.protected_ids.remove(&id);
        self.workloads
            .remove(&id)
            .ok_or(ThermalShedError::WorkloadNotFound { id })
    }

    pub fn set_recording_protection(
        &mut self,
        id: u64,
        protected: bool,
    ) -> Result<(), ThermalShedError> {
        let node = self
            .workloads
            .get_mut(&id)
            .ok_or(ThermalShedError::WorkloadNotFound { id })?;
        node.protected_for_recording = protected;
        if node.is_protected() {
            self.protected_ids.insert(id);
            if node.state != ShedState::Active {
                node.state = ShedState::Active;
                node.applied_action = ShedAction::None;
                node.active_load_bps = node.estimated_load_bps;
                node.transition_count = node.transition_count.saturating_add(1);
            }
        } else {
            self.protected_ids.remove(&id);
        }
        Ok(())
    }

    pub fn update_workload_load(&mut self, id: u64, load_bps: u32) -> Result<(), ThermalShedError> {
        validate_ratio_bps("预估负载预算", load_bps)?;
        let node = self
            .workloads
            .get_mut(&id)
            .ok_or(ThermalShedError::WorkloadNotFound { id })?;
        node.estimated_load_bps = load_bps;
        let saved = node
            .action_savings_bps
            .get(&node.applied_action)
            .copied()
            .unwrap_or(0)
            .min(load_bps);
        node.active_load_bps = load_bps.saturating_sub(saved);
        Ok(())
    }

    pub fn apply_manual_shed(
        &mut self,
        id: u64,
        action: ShedAction,
        tick: u64,
    ) -> Result<ShedCommand, ThermalShedError> {
        let node = self
            .workloads
            .get_mut(&id)
            .ok_or(ThermalShedError::WorkloadNotFound { id })?;
        if node.is_protected() {
            return Err(ThermalShedError::ProtectedWorkloadCannotShed { id });
        }
        let saving = if action == ShedAction::None {
            0
        } else {
            *node
                .action_savings_bps
                .get(&action)
                .ok_or(ThermalShedError::ActionNotSupported { id, action })?
        };
        let to_state = action.target_state();
        if !node.state.can_transition_to(to_state) {
            return Err(ThermalShedError::InvalidStateTransition {
                id,
                from: node.state,
                to: to_state,
            });
        }
        let from_state = node.state;
        let previous_active = node.active_load_bps;
        node.state = to_state;
        node.applied_action = action;
        node.active_load_bps = node.estimated_load_bps.saturating_sub(saving);
        node.last_changed_tick = tick;
        node.transition_count = node.transition_count.saturating_add(1);
        let delta_saving = previous_active.saturating_sub(node.active_load_bps);
        self.total_shed_actions = self.total_shed_actions.saturating_add(1);
        self.last_action_tick = Some(tick);

        Ok(ShedCommand {
            workload_id: node.id,
            workload_name: node.name.clone(),
            from_state,
            to_state,
            action,
            estimated_saving_bps: delta_saving,
            reason_zh: String::from("手动触发降级卸载"),
        })
    }

    pub fn force_restore_all(&mut self, tick: u64) -> Vec<RecoveryCommand> {
        let mut commands = Vec::new();
        for node in self.workloads.values_mut() {
            if node.state == ShedState::Active && node.applied_action == ShedAction::None {
                continue;
            }
            let from_state = node.state;
            let restored = node.estimated_load_bps.saturating_sub(node.active_load_bps);
            node.state = ShedState::Active;
            node.applied_action = ShedAction::None;
            node.active_load_bps = node.estimated_load_bps;
            node.last_changed_tick = tick;
            node.transition_count = node.transition_count.saturating_add(1);
            self.total_restore_actions = self.total_restore_actions.saturating_add(1);
            commands.push(RecoveryCommand {
                workload_id: node.id,
                workload_name: node.name.clone(),
                from_state,
                to_state: ShedState::Active,
                restored_load_bps: restored,
                reason_zh: String::from("人工强制恢复全部负载"),
            });
        }
        self.last_action_tick = Some(tick);
        commands
    }

    pub fn total_nominal_load_bps(&self) -> u32 {
        self.workloads
            .values()
            .fold(0u32, |acc, n| acc.saturating_add(n.estimated_load_bps))
    }

    pub fn total_active_load_bps(&self) -> u32 {
        self.workloads
            .values()
            .fold(0u32, |acc, n| acc.saturating_add(n.active_load_bps))
    }

    pub fn total_saved_load_bps(&self) -> u32 {
        self.total_nominal_load_bps()
            .saturating_sub(self.total_active_load_bps())
    }

    pub fn effective_budget_bps(&self, level: ThermalLevel) -> u32 {
        let ceiling = level.default_budget_ceiling_bps();
        if ceiling < self.policy.target_dsp_load_bps {
            ceiling
        } else {
            self.policy.target_dsp_load_bps
        }
    }

    pub fn ingest_sample(
        &mut self,
        sample: &ThermalSample,
    ) -> Result<ShedDecision, ThermalShedError> {
        sample.validate()?;
        if let Some(prev) = self.last_tick
            && sample.tick <= prev
        {
            return Err(ThermalShedError::NonMonotonicTick {
                previous_tick: prev,
                incoming_tick: sample.tick,
            });
        }

        self.last_tick = Some(sample.tick);
        self.total_ticks = self.total_ticks.saturating_add(1);
        self.total_xruns = self.total_xruns.saturating_add(sample.xrun_delta as u64);

        let previous_level = self.current_level;
        let raw_level = self.policy.classify_sample(sample);
        self.advance_level(raw_level, sample);

        let new_level = self.current_level;
        let target_budget_bps = self.effective_budget_bps(new_level);
        let mut projected_load = sample.dsp_load_bps;
        let mut shed_commands = Vec::new();
        let mut recovery_commands = Vec::new();

        let in_cooldown = self
            .last_action_tick
            .map(|t| sample.tick.saturating_sub(t) < self.policy.cooldown_ticks)
            .unwrap_or(false);

        let urgent_pressure = new_level >= ThermalLevel::Throttled || sample.xrun_delta > 0;
        let should_shed = (projected_load > target_budget_bps || new_level >= ThermalLevel::Warm)
            && (!in_cooldown || urgent_pressure);

        if should_shed {
            shed_commands = self.plan_and_apply_sheds(
                new_level,
                target_budget_bps,
                sample.tick,
                &mut projected_load,
            );
            if !shed_commands.is_empty() {
                self.last_action_tick = Some(sample.tick);
            }
        } else if !in_cooldown
            && new_level <= ThermalLevel::Elevated
            && projected_load < target_budget_bps.saturating_sub(self.policy.recover_headroom_bps)
        {
            recovery_commands = self.plan_and_apply_recoveries(
                target_budget_bps.saturating_sub(self.policy.recover_headroom_bps),
                sample.tick,
                &mut projected_load,
            );
            if !recovery_commands.is_empty() {
                self.last_action_tick = Some(sample.tick);
            }
        }

        let shed_count = self
            .workloads
            .values()
            .filter(|n| n.state != ShedState::Active)
            .count();
        let snapshot = ThermalSnapshot {
            tick: sample.tick,
            level: new_level,
            effective_temp_deci_c: sample.effective_temp_deci_c(),
            freq_ratio_bps: sample.freq_ratio_bps(),
            dsp_load_bps: sample.dsp_load_bps,
            shed_count,
            saved_load_bps: self.total_saved_load_bps(),
        };
        if self.history.len() >= MAX_HISTORY_LEN {
            self.history.remove(0);
        }
        self.history.push(snapshot);

        let note_zh = if !shed_commands.is_empty() {
            format!(
                "当前等级「{}」，已执行 {} 项负载卸载动作",
                new_level.label_zh(),
                shed_commands.len()
            )
        } else if !recovery_commands.is_empty() {
            format!(
                "温度回落至「{}」，已恢复 {} 项负载节点",
                new_level.label_zh(),
                recovery_commands.len()
            )
        } else if in_cooldown {
            format!("当前等级「{}」，处于动作冷却期内", new_level.label_zh())
        } else {
            format!("当前等级「{}」，无需调整负载", new_level.label_zh())
        };

        Ok(ShedDecision {
            tick: sample.tick,
            previous_level,
            new_level,
            effective_temp_deci_c: sample.effective_temp_deci_c(),
            freq_ratio_bps: sample.freq_ratio_bps(),
            target_budget_bps,
            observed_dsp_load_bps: sample.dsp_load_bps,
            projected_dsp_load_bps: projected_load,
            shed_commands,
            recovery_commands,
            note_zh,
        })
    }

    fn advance_level(&mut self, raw_level: ThermalLevel, sample: &ThermalSample) {
        if raw_level > self.current_level {
            if self.policy.fast_escalate_on_xrun && sample.xrun_delta > 0 {
                self.current_level = raw_level;
                self.pending_level = None;
                self.pending_dwell_ticks = 0;
                return;
            }
            if raw_level == ThermalLevel::Critical {
                self.current_level = ThermalLevel::Critical;
                self.pending_level = None;
                self.pending_dwell_ticks = 0;
                return;
            }
            if self.pending_level == Some(raw_level) {
                self.pending_dwell_ticks = self.pending_dwell_ticks.saturating_add(1);
            } else {
                self.pending_level = Some(raw_level);
                self.pending_dwell_ticks = 1;
            }
            if self.pending_dwell_ticks >= self.policy.escalate_dwell_ticks {
                self.current_level = raw_level;
                self.pending_level = None;
                self.pending_dwell_ticks = 0;
            }
            return;
        }

        if raw_level < self.current_level
            && self.policy.can_recover_one_step(self.current_level, sample)
        {
            let next_down = step_down_level(self.current_level);
            if self.pending_level == Some(next_down) {
                self.pending_dwell_ticks = self.pending_dwell_ticks.saturating_add(1);
            } else {
                self.pending_level = Some(next_down);
                self.pending_dwell_ticks = 1;
            }
            if self.pending_dwell_ticks >= self.policy.recover_dwell_ticks {
                self.current_level = next_down;
                self.pending_level = None;
                self.pending_dwell_ticks = 0;
            }
            return;
        }

        self.pending_level = None;
        self.pending_dwell_ticks = 0;
    }

    fn plan_and_apply_sheds(
        &mut self,
        level: ThermalLevel,
        target_budget_bps: u32,
        tick: u64,
        projected_load: &mut u32,
    ) -> Vec<ShedCommand> {
        let mut commands = Vec::new();
        let max_actions = self.policy.max_actions_per_tick;

        while commands.len() < max_actions {
            let need_more = *projected_load > target_budget_bps
                || (level == ThermalLevel::Critical && commands.is_empty());
            if !need_more {
                break;
            }

            let mut candidates: Vec<(WorkloadPriority, u32, u64, ShedAction, u32)> = Vec::new();
            for node in self.workloads.values() {
                if let Some((action, inc_saving)) = node.next_shed_candidate(level) {
                    candidates.push((node.priority, inc_saving, node.id, action, inc_saving));
                }
            }
            if candidates.is_empty() {
                break;
            }

            candidates.sort_by(|a, b| {
                a.0.cmp(&b.0)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| a.2.cmp(&b.2))
            });

            let (_, _, chosen_id, action, _) = candidates[0];
            if let Some(node) = self.workloads.get_mut(&chosen_id) {
                let total_saving = node
                    .action_savings_bps
                    .get(&action)
                    .copied()
                    .unwrap_or(0)
                    .min(node.estimated_load_bps);
                let from_state = node.state;
                let to_state = action.target_state();
                let previous_active = node.active_load_bps;
                node.state = to_state;
                node.applied_action = action;
                node.active_load_bps = node.estimated_load_bps.saturating_sub(total_saving);
                node.last_changed_tick = tick;
                node.transition_count = node.transition_count.saturating_add(1);
                let actual_saving = previous_active.saturating_sub(node.active_load_bps);
                *projected_load = projected_load.saturating_sub(actual_saving);
                self.total_shed_actions = self.total_shed_actions.saturating_add(1);
                commands.push(ShedCommand {
                    workload_id: node.id,
                    workload_name: node.name.clone(),
                    from_state,
                    to_state,
                    action,
                    estimated_saving_bps: actual_saving,
                    reason_zh: format!(
                        "温控等级「{}」触发自动卸载以降低 DSP 压力",
                        level.label_zh()
                    ),
                });
            }
        }

        commands
    }

    fn plan_and_apply_recoveries(
        &mut self,
        safe_ceiling_bps: u32,
        tick: u64,
        projected_load: &mut u32,
    ) -> Vec<RecoveryCommand> {
        let mut commands = Vec::new();
        let max_actions = self.policy.max_actions_per_tick;

        let mut candidates: Vec<(WorkloadPriority, u32, u64)> = self
            .workloads
            .values()
            .filter(|n| n.state != ShedState::Active && !n.is_protected())
            .map(|n| (n.priority, n.restore_cost_bps(), n.id))
            .collect();

        candidates.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });

        for (_, cost, id) in candidates {
            if commands.len() >= max_actions {
                break;
            }
            if projected_load.saturating_add(cost) > safe_ceiling_bps {
                continue;
            }
            if let Some(node) = self.workloads.get_mut(&id) {
                let from_state = node.state;
                let restored = node.estimated_load_bps.saturating_sub(node.active_load_bps);
                node.state = ShedState::Active;
                node.applied_action = ShedAction::None;
                node.active_load_bps = node.estimated_load_bps;
                node.last_changed_tick = tick;
                node.transition_count = node.transition_count.saturating_add(1);
                *projected_load = projected_load.saturating_add(restored);
                self.total_restore_actions = self.total_restore_actions.saturating_add(1);
                commands.push(RecoveryCommand {
                    workload_id: node.id,
                    workload_name: node.name.clone(),
                    from_state,
                    to_state: ShedState::Active,
                    restored_load_bps: restored,
                    reason_zh: String::from("温度与频率稳定回落，安全恢复负载"),
                });
            }
        }

        commands
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_u32(hash, self.current_level.rank() as u32);
        hash = fnv1a_u64(hash, self.total_ticks);
        hash = fnv1a_u64(hash, self.total_shed_actions);
        hash = fnv1a_u64(hash, self.total_restore_actions);
        hash = fnv1a_i32(hash, self.policy.elevated_temp_deci_c);
        hash = fnv1a_i32(hash, self.policy.warm_temp_deci_c);
        hash = fnv1a_i32(hash, self.policy.throttled_temp_deci_c);
        hash = fnv1a_i32(hash, self.policy.critical_temp_deci_c);
        for node in self.workloads.values() {
            hash = fnv1a_u64(hash, node.id);
            hash = fnv1a_u32(hash, node.estimated_load_bps);
            hash = fnv1a_u32(hash, node.active_load_bps);
            hash = fnv1a_u32(hash, node.applied_action.severity() as u32);
        }
        hash
    }

    pub fn audit_invariants(&self) -> Result<ThermalAuditReport, ThermalShedError> {
        self.policy.validate()?;
        let mut warnings_zh = Vec::new();
        let mut shed_workload_count = 0usize;
        let mut protected_workload_count = 0usize;

        for node in self.workloads.values() {
            if node.active_load_bps > node.estimated_load_bps {
                return Err(ThermalShedError::AuditInvariantViolated {
                    reason: format!(
                        "负载节点 {} 的活跃负载 {} 超过预估负载 {}",
                        node.id, node.active_load_bps, node.estimated_load_bps
                    ),
                });
            }
            if node.is_protected() {
                protected_workload_count += 1;
                if node.state != ShedState::Active || node.applied_action != ShedAction::None {
                    return Err(ThermalShedError::AuditInvariantViolated {
                        reason: format!("受保护负载节点 {} 处于非活跃状态", node.id),
                    });
                }
            }
            if node.state != ShedState::Active {
                shed_workload_count += 1;
            }
        }

        if self.current_level >= ThermalLevel::Throttled {
            warnings_zh.push(format!(
                "当前处于「{}」状态，建议检查散热或增大音频缓冲",
                self.current_level.label_zh()
            ));
        }
        if self.total_xruns > 0 {
            warnings_zh.push(format!(
                "累计检测到 {} 次音频欠载（xrun）",
                self.total_xruns
            ));
        }

        let level_penalty = (self.current_level.rank() as u32).saturating_mul(1_500);
        let shed_penalty = (shed_workload_count as u32).saturating_mul(250).min(2_500);
        let xrun_penalty = (self.total_xruns as u32).saturating_mul(400).min(2_000);
        let health_score_bps = BPS_SCALE
            .saturating_sub(level_penalty)
            .saturating_sub(shed_penalty)
            .saturating_sub(xrun_penalty);

        Ok(ThermalAuditReport {
            current_level: self.current_level,
            total_workloads: self.workloads.len(),
            shed_workload_count,
            protected_workload_count,
            nominal_load_bps: self.total_nominal_load_bps(),
            active_load_bps: self.total_active_load_bps(),
            saved_load_bps: self.total_saved_load_bps(),
            health_score_bps,
            checksum: self.checksum_fnv1a64(),
            invariant_ok: true,
            warnings_zh,
        })
    }

    pub fn render_summary_zh(&self) -> String {
        let shed_count = self
            .workloads
            .values()
            .filter(|n| n.state != ShedState::Active)
            .count();
        format!(
            "温控等级：{}｜负载节点：{}（已卸载 {}，受保护 {}）｜标称负载：{} bps｜活跃负载：{} bps｜累计卸载/恢复：{}/{}｜校验和：0x{:016x}",
            self.current_level.label_zh(),
            self.workloads.len(),
            shed_count,
            self.protected_ids.len(),
            self.total_nominal_load_bps(),
            self.total_active_load_bps(),
            self.total_shed_actions,
            self.total_restore_actions,
            self.checksum_fnv1a64()
        )
    }
}

fn step_down_level(level: ThermalLevel) -> ThermalLevel {
    match level {
        ThermalLevel::Nominal | ThermalLevel::Elevated => ThermalLevel::Nominal,
        ThermalLevel::Warm => ThermalLevel::Elevated,
        ThermalLevel::Throttled => ThermalLevel::Warm,
        ThermalLevel::Critical => ThermalLevel::Throttled,
    }
}

fn validate_temp(label: &'static str, value_deci_c: i32) -> Result<(), ThermalShedError> {
    if !(MIN_TEMP_DECI_C..=MAX_TEMP_DECI_C).contains(&value_deci_c) {
        return Err(ThermalShedError::InvalidTemperature {
            label,
            value_deci_c,
        });
    }
    Ok(())
}

fn validate_ratio_bps(label: &'static str, value_bps: u32) -> Result<(), ThermalShedError> {
    if value_bps > BPS_SCALE {
        return Err(ThermalShedError::InvalidRatioBps { label, value_bps });
    }
    Ok(())
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ (byte as u64)).wrapping_mul(FNV_PRIME)
}

fn fnv1a_u32(mut hash: u64, value: u32) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

fn fnv1a_i32(hash: u64, value: i32) -> u64 {
    fnv1a_u32(hash, value as u32)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

#[cfg(test)]
mod tests;
