use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_TRIM_DB: f64 = -48.0;
const DEFAULT_MAX_TRIM_DB: f64 = 24.0;
const DEFAULT_MIN_FADER_DB: f64 = -120.0;
const DEFAULT_MAX_FADER_DB: f64 = 12.0;
const DEFAULT_WARNING_MARGIN_DB: f64 = 3.0;
const DEFAULT_MAX_AUDIT_ENTRIES: usize = 256;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputTrimSpecError {
    InvalidChannelId(String),
    DuplicateChannel(String),
    ChannelNotFound(String),
    ChannelLocked(String),
    InvalidTrimRange {
        min_db: String,
        max_db: String,
    },
    TrimOutOfRange {
        channel_id: String,
        value_db: String,
        min_db: String,
        max_db: String,
    },
    FaderOutOfRange {
        channel_id: String,
        value_db: String,
        min_db: String,
        max_db: String,
    },
    InvalidReferenceLevel(String),
    NonFiniteValue {
        field: String,
    },
    InvalidHeadroomConfig(String),
    InvalidAuditCapacity,
    InvalidStepLimit(String),
}

impl fmt::Display for InputTrimSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelId(id) => write!(f, "通道标识无效：{}", id),
            Self::DuplicateChannel(id) => write!(f, "通道已存在：{}", id),
            Self::ChannelNotFound(id) => write!(f, "未找到通道：{}", id),
            Self::ChannelLocked(id) => write!(f, "通道已锁定，禁止修改输入前置增益：{}", id),
            Self::InvalidTrimRange { min_db, max_db } => {
                write!(
                    f,
                    "输入增益范围无效：最小值 {} dB 大于或等于最大值 {} dB",
                    min_db, max_db
                )
            }
            Self::TrimOutOfRange {
                channel_id,
                value_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "通道 {} 的输入增益 {} dB 超出允许范围 [{}, {}] dB",
                    channel_id, value_db, min_db, max_db
                )
            }
            Self::FaderOutOfRange {
                channel_id,
                value_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "通道 {} 的推子电平 {} dB 超出允许范围 [{}, {}] dB",
                    channel_id, value_db, min_db, max_db
                )
            }
            Self::InvalidReferenceLevel(msg) => write!(f, "校准参考电平无效：{}", msg),
            Self::NonFiniteValue { field } => write!(f, "字段 {} 存在非有限数值", field),
            Self::InvalidHeadroomConfig(msg) => write!(f, "余量标定配置无效：{}", msg),
            Self::InvalidAuditCapacity => write!(f, "审计日志容量必须大于零"),
            Self::InvalidStepLimit(msg) => write!(f, "单步微调限幅无效：{}", msg),
        }
    }
}

impl Error for InputTrimSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CalibrationStandard {
    AnalogZeroVuMinus18Dbfs,
    AnalogZeroVuMinus14Dbfs,
    K20System,
    K14System,
    K12System,
    EbuR128Minus23Lufs,
}

impl CalibrationStandard {
    pub fn reference_dbfs(self) -> f64 {
        match self {
            Self::AnalogZeroVuMinus18Dbfs => -18.0,
            Self::AnalogZeroVuMinus14Dbfs => -14.0,
            Self::K20System => -20.0,
            Self::K14System => -14.0,
            Self::K12System => -12.0,
            Self::EbuR128Minus23Lufs => -23.0,
        }
    }

    pub fn true_peak_ceiling_dbfs(self) -> f64 {
        match self {
            Self::AnalogZeroVuMinus18Dbfs => -1.0,
            Self::AnalogZeroVuMinus14Dbfs => -1.0,
            Self::K20System => -1.0,
            Self::K14System => -1.0,
            Self::K12System => -0.5,
            Self::EbuR128Minus23Lufs => -1.0,
        }
    }

    pub fn target_headroom_db(self) -> f64 {
        match self {
            Self::AnalogZeroVuMinus18Dbfs => 18.0,
            Self::AnalogZeroVuMinus14Dbfs => 14.0,
            Self::K20System => 20.0,
            Self::K14System => 14.0,
            Self::K12System => 12.0,
            Self::EbuR128Minus23Lufs => 23.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AnalogZeroVuMinus18Dbfs => "模拟零VU(-18 dBFS)",
            Self::AnalogZeroVuMinus14Dbfs => "模拟零VU(-14 dBFS)",
            Self::K20System => "K-20 宽动态余量",
            Self::K14System => "K-14 流行母带余量",
            Self::K12System => "K-12 广播余量",
            Self::EbuR128Minus23Lufs => "EBU R128(-23 LUFS)",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceLevelConfig {
    pub standard: CalibrationStandard,
    pub reference_dbfs: f64,
    pub true_peak_ceiling_dbfs: f64,
    pub target_headroom_db: f64,
    pub warning_margin_db: f64,
    pub min_trim_db: f64,
    pub max_trim_db: f64,
    pub max_auto_step_db: f64,
}

impl ReferenceLevelConfig {
    pub fn from_standard(standard: CalibrationStandard) -> Self {
        Self {
            standard,
            reference_dbfs: standard.reference_dbfs(),
            true_peak_ceiling_dbfs: standard.true_peak_ceiling_dbfs(),
            target_headroom_db: standard.target_headroom_db(),
            warning_margin_db: DEFAULT_WARNING_MARGIN_DB,
            min_trim_db: DEFAULT_MIN_TRIM_DB,
            max_trim_db: DEFAULT_MAX_TRIM_DB,
            max_auto_step_db: 12.0,
        }
    }

    pub fn validate(&self) -> Result<(), InputTrimSpecError> {
        ensure_finite(self.reference_dbfs, "reference_dbfs")?;
        ensure_finite(self.true_peak_ceiling_dbfs, "true_peak_ceiling_dbfs")?;
        ensure_finite(self.target_headroom_db, "target_headroom_db")?;
        ensure_finite(self.warning_margin_db, "warning_margin_db")?;
        ensure_finite(self.min_trim_db, "min_trim_db")?;
        ensure_finite(self.max_trim_db, "max_trim_db")?;
        ensure_finite(self.max_auto_step_db, "max_auto_step_db")?;

        if self.min_trim_db >= self.max_trim_db {
            return Err(InputTrimSpecError::InvalidTrimRange {
                min_db: format!("{:.2}", self.min_trim_db),
                max_db: format!("{:.2}", self.max_trim_db),
            });
        }
        if self.reference_dbfs > self.true_peak_ceiling_dbfs {
            return Err(InputTrimSpecError::InvalidReferenceLevel(
                "参考电平不能高于真峰值上限".to_string(),
            ));
        }
        if self.reference_dbfs < -60.0 || self.reference_dbfs > 0.0 {
            return Err(InputTrimSpecError::InvalidReferenceLevel(
                "参考电平必须位于 [-60.0, 0.0] dBFS".to_string(),
            ));
        }
        if self.true_peak_ceiling_dbfs > 0.0 || self.true_peak_ceiling_dbfs < -24.0 {
            return Err(InputTrimSpecError::InvalidHeadroomConfig(
                "真峰值上限必须位于 [-24.0, 0.0] dBFS".to_string(),
            ));
        }
        if self.target_headroom_db <= 0.0 || self.warning_margin_db < 0.0 {
            return Err(InputTrimSpecError::InvalidHeadroomConfig(
                "目标余量必须大于零且告警边际不能为负".to_string(),
            ));
        }
        if self.max_auto_step_db <= 0.0 {
            return Err(InputTrimSpecError::InvalidStepLimit(
                "单步自动微调上限必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InputPad {
    Off,
    Minus10Db,
    Minus20Db,
}

impl InputPad {
    pub fn attenuation_db(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Minus10Db => -10.0,
            Self::Minus20Db => -20.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InputTrimConfig {
    pub trim_db: f64,
    pub pad: InputPad,
    pub polarity_inverted: bool,
    pub bypassed: bool,
}

impl InputTrimConfig {
    pub fn unity() -> Self {
        Self {
            trim_db: 0.0,
            pad: InputPad::Off,
            polarity_inverted: false,
            bypassed: false,
        }
    }

    pub fn effective_gain_db(&self) -> f64 {
        if self.bypassed {
            0.0
        } else {
            self.trim_db + self.pad.attenuation_db()
        }
    }

    pub fn effective_linear_gain(&self) -> f64 {
        let magnitude = db_to_linear(self.effective_gain_db());
        if self.polarity_inverted && !self.bypassed {
            -magnitude
        } else {
            magnitude
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GainStageStatus {
    Optimal,
    BelowReferenceFloor,
    HeadroomWarning,
    TruePeakExceeded,
    Clipped,
}

impl GainStageStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Optimal => "余量健康",
            Self::BelowReferenceFloor => "低于参考下限",
            Self::HeadroomWarning => "余量偏紧告警",
            Self::TruePeakExceeded => "超出真峰值上限",
            Self::Clipped => "已发生削波",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelGainStage {
    pub channel_id: String,
    pub label: String,
    pub trim: InputTrimConfig,
    pub fader_db: f64,
    pub measured_rms_dbfs: f64,
    pub measured_true_peak_dbfs: f64,
    pub locked: bool,
    pub tags: BTreeSet<String>,
}

impl ChannelGainStage {
    pub fn validate(&self, cfg: &ReferenceLevelConfig) -> Result<(), InputTrimSpecError> {
        validate_channel_id(&self.channel_id)?;
        ensure_finite(self.trim.trim_db, "trim_db")?;
        ensure_finite(self.fader_db, "fader_db")?;
        ensure_finite(self.measured_rms_dbfs, "measured_rms_dbfs")?;
        ensure_finite(self.measured_true_peak_dbfs, "measured_true_peak_dbfs")?;

        if self.trim.trim_db < cfg.min_trim_db || self.trim.trim_db > cfg.max_trim_db {
            return Err(InputTrimSpecError::TrimOutOfRange {
                channel_id: self.channel_id.clone(),
                value_db: format!("{:.2}", self.trim.trim_db),
                min_db: format!("{:.2}", cfg.min_trim_db),
                max_db: format!("{:.2}", cfg.max_trim_db),
            });
        }
        if self.fader_db < DEFAULT_MIN_FADER_DB || self.fader_db > DEFAULT_MAX_FADER_DB {
            return Err(InputTrimSpecError::FaderOutOfRange {
                channel_id: self.channel_id.clone(),
                value_db: format!("{:.2}", self.fader_db),
                min_db: format!("{:.2}", DEFAULT_MIN_FADER_DB),
                max_db: format!("{:.2}", DEFAULT_MAX_FADER_DB),
            });
        }
        Ok(())
    }

    pub fn trimmed_rms_dbfs(&self) -> f64 {
        self.measured_rms_dbfs + self.trim.effective_gain_db()
    }

    pub fn trimmed_true_peak_dbfs(&self) -> f64 {
        self.measured_true_peak_dbfs + self.trim.effective_gain_db()
    }

    pub fn post_fader_rms_dbfs(&self) -> f64 {
        self.trimmed_rms_dbfs() + self.fader_db
    }

    pub fn post_fader_true_peak_dbfs(&self) -> f64 {
        self.trimmed_true_peak_dbfs() + self.fader_db
    }

    pub fn headroom_to_full_scale_db(&self) -> f64 {
        0.0 - self.trimmed_true_peak_dbfs()
    }

    pub fn headroom_to_ceiling_db(&self, cfg: &ReferenceLevelConfig) -> f64 {
        cfg.true_peak_ceiling_dbfs - self.trimmed_true_peak_dbfs()
    }

    pub fn evaluate_status(&self, cfg: &ReferenceLevelConfig) -> GainStageStatus {
        let peak = self.trimmed_true_peak_dbfs();
        let rms = self.trimmed_rms_dbfs();
        if peak >= 0.0 {
            GainStageStatus::Clipped
        } else if peak > cfg.true_peak_ceiling_dbfs {
            GainStageStatus::TruePeakExceeded
        } else if peak > cfg.true_peak_ceiling_dbfs - cfg.warning_margin_db {
            GainStageStatus::HeadroomWarning
        } else if rms < cfg.reference_dbfs - cfg.warning_margin_db {
            GainStageStatus::BelowReferenceFloor
        } else {
            GainStageStatus::Optimal
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelCalibrationAction {
    pub channel_id: String,
    pub previous_trim_db: f64,
    pub recommended_trim_db: f64,
    pub delta_db: f64,
    pub peak_limited: bool,
    pub step_limited: bool,
    pub resulting_status: GainStageStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutoTrimPlan {
    pub reference_dbfs: f64,
    pub true_peak_ceiling_dbfs: f64,
    pub actions: BTreeMap<String, ChannelCalibrationAction>,
    pub skipped_locked: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusCalibrationSummary {
    pub channel_count: usize,
    pub locked_count: usize,
    pub optimal_count: usize,
    pub warning_count: usize,
    pub exceeded_count: usize,
    pub clipped_count: usize,
    pub below_floor_count: usize,
    pub uncorrelated_rms_sum_dbfs: f64,
    pub coherent_peak_sum_dbfs: f64,
    pub min_headroom_to_ceiling_db: f64,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub sequence: u64,
    pub action: String,
    pub channel_id: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct MixerInputTrimRegistry {
    config: ReferenceLevelConfig,
    channels: BTreeMap<String, ChannelGainStage>,
    audit_log: Vec<AuditEntry>,
    max_audit_entries: usize,
    next_sequence: u64,
}

impl MixerInputTrimRegistry {
    pub fn new(
        config: ReferenceLevelConfig,
        max_audit_entries: usize,
    ) -> Result<Self, InputTrimSpecError> {
        config.validate()?;
        if max_audit_entries == 0 {
            return Err(InputTrimSpecError::InvalidAuditCapacity);
        }
        Ok(Self {
            config,
            channels: BTreeMap::new(),
            audit_log: Vec::new(),
            max_audit_entries,
            next_sequence: 1,
        })
    }

    pub fn with_default_audit(config: ReferenceLevelConfig) -> Result<Self, InputTrimSpecError> {
        Self::new(config, DEFAULT_MAX_AUDIT_ENTRIES)
    }

    pub fn config(&self) -> &ReferenceLevelConfig {
        &self.config
    }

    pub fn update_config(
        &mut self,
        config: ReferenceLevelConfig,
    ) -> Result<(), InputTrimSpecError> {
        config.validate()?;
        for ch in self.channels.values() {
            ch.validate(&config)?;
        }
        let detail = format!("切换参考标准为 {}", config.standard.label_zh());
        self.config = config;
        self.record_audit("更新校准标准", "全局", detail);
        Ok(())
    }

    pub fn register_channel(
        &mut self,
        channel: ChannelGainStage,
    ) -> Result<(), InputTrimSpecError> {
        channel.validate(&self.config)?;
        if self.channels.contains_key(&channel.channel_id) {
            return Err(InputTrimSpecError::DuplicateChannel(channel.channel_id));
        }
        let id = channel.channel_id.clone();
        let detail = format!("初始增益 {:.2} dB", channel.trim.trim_db);
        self.channels.insert(id.clone(), channel);
        self.record_audit("注册通道", &id, detail);
        Ok(())
    }

    pub fn get_channel(&self, channel_id: &str) -> Option<&ChannelGainStage> {
        self.channels.get(channel_id)
    }

    pub fn channel_ids(&self) -> BTreeSet<String> {
        self.channels.keys().cloned().collect()
    }

    pub fn set_channel_lock(
        &mut self,
        channel_id: &str,
        locked: bool,
    ) -> Result<(), InputTrimSpecError> {
        let ch = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| InputTrimSpecError::ChannelNotFound(channel_id.to_string()))?;
        ch.locked = locked;
        let detail = if locked {
            "已锁定".to_string()
        } else {
            "已解锁".to_string()
        };
        self.record_audit("变更锁定状态", channel_id, detail);
        Ok(())
    }

    pub fn set_input_trim(
        &mut self,
        channel_id: &str,
        trim_db: f64,
    ) -> Result<(), InputTrimSpecError> {
        ensure_finite(trim_db, "trim_db")?;
        let min_db = self.config.min_trim_db;
        let max_db = self.config.max_trim_db;
        let ch = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| InputTrimSpecError::ChannelNotFound(channel_id.to_string()))?;
        if ch.locked {
            return Err(InputTrimSpecError::ChannelLocked(channel_id.to_string()));
        }
        if trim_db < min_db || trim_db > max_db {
            return Err(InputTrimSpecError::TrimOutOfRange {
                channel_id: channel_id.to_string(),
                value_db: format!("{:.2}", trim_db),
                min_db: format!("{:.2}", min_db),
                max_db: format!("{:.2}", max_db),
            });
        }
        let prev = ch.trim.trim_db;
        ch.trim.trim_db = trim_db;
        self.record_audit(
            "调整输入增益",
            channel_id,
            format!("{:.2} dB -> {:.2} dB", prev, trim_db),
        );
        Ok(())
    }

    pub fn set_input_pad(
        &mut self,
        channel_id: &str,
        pad: InputPad,
    ) -> Result<(), InputTrimSpecError> {
        let ch = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| InputTrimSpecError::ChannelNotFound(channel_id.to_string()))?;
        if ch.locked {
            return Err(InputTrimSpecError::ChannelLocked(channel_id.to_string()));
        }
        ch.trim.pad = pad;
        self.record_audit(
            "切换衰减垫",
            channel_id,
            format!("{:.1} dB", pad.attenuation_db()),
        );
        Ok(())
    }

    pub fn set_polarity_inverted(
        &mut self,
        channel_id: &str,
        inverted: bool,
    ) -> Result<(), InputTrimSpecError> {
        let ch = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| InputTrimSpecError::ChannelNotFound(channel_id.to_string()))?;
        if ch.locked {
            return Err(InputTrimSpecError::ChannelLocked(channel_id.to_string()));
        }
        ch.trim.polarity_inverted = inverted;
        let detail = if inverted {
            "反相".to_string()
        } else {
            "正相".to_string()
        };
        self.record_audit("切换极性", channel_id, detail);
        Ok(())
    }

    pub fn update_measurements(
        &mut self,
        channel_id: &str,
        measured_rms_dbfs: f64,
        measured_true_peak_dbfs: f64,
    ) -> Result<GainStageStatus, InputTrimSpecError> {
        ensure_finite(measured_rms_dbfs, "measured_rms_dbfs")?;
        ensure_finite(measured_true_peak_dbfs, "measured_true_peak_dbfs")?;
        let cfg = self.config.clone();
        let ch = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| InputTrimSpecError::ChannelNotFound(channel_id.to_string()))?;
        ch.measured_rms_dbfs = measured_rms_dbfs;
        ch.measured_true_peak_dbfs = measured_true_peak_dbfs;
        let status = ch.evaluate_status(&cfg);
        self.record_audit(
            "更新测量电平",
            channel_id,
            format!(
                "RMS {:.2} dBFS, TP {:.2} dBFS",
                measured_rms_dbfs, measured_true_peak_dbfs
            ),
        );
        Ok(status)
    }

    pub fn recommend_trim_for_channel(
        &self,
        channel_id: &str,
    ) -> Result<ChannelCalibrationAction, InputTrimSpecError> {
        let ch = self
            .channels
            .get(channel_id)
            .ok_or_else(|| InputTrimSpecError::ChannelNotFound(channel_id.to_string()))?;
        Ok(compute_recommended_trim(ch, &self.config))
    }

    pub fn build_auto_trim_plan(&self) -> AutoTrimPlan {
        let mut actions = BTreeMap::new();
        let mut skipped_locked = BTreeSet::new();
        for (id, ch) in &self.channels {
            if ch.locked || ch.trim.bypassed {
                skipped_locked.insert(id.clone());
                continue;
            }
            actions.insert(id.clone(), compute_recommended_trim(ch, &self.config));
        }
        AutoTrimPlan {
            reference_dbfs: self.config.reference_dbfs,
            true_peak_ceiling_dbfs: self.config.true_peak_ceiling_dbfs,
            actions,
            skipped_locked,
        }
    }

    pub fn apply_auto_trim_plan(
        &mut self,
        plan: &AutoTrimPlan,
    ) -> Result<usize, InputTrimSpecError> {
        for (id, action) in &plan.actions {
            let ch = self
                .channels
                .get(id)
                .ok_or_else(|| InputTrimSpecError::ChannelNotFound(id.clone()))?;
            if ch.locked {
                return Err(InputTrimSpecError::ChannelLocked(id.clone()));
            }
            ensure_finite(action.recommended_trim_db, "recommended_trim_db")?;
            if action.recommended_trim_db < self.config.min_trim_db
                || action.recommended_trim_db > self.config.max_trim_db
            {
                return Err(InputTrimSpecError::TrimOutOfRange {
                    channel_id: id.clone(),
                    value_db: format!("{:.2}", action.recommended_trim_db),
                    min_db: format!("{:.2}", self.config.min_trim_db),
                    max_db: format!("{:.2}", self.config.max_trim_db),
                });
            }
        }
        let mut applied = 0usize;
        for (id, action) in &plan.actions {
            if let Some(ch) = self.channels.get_mut(id) {
                ch.trim.trim_db = action.recommended_trim_db;
                applied += 1;
            }
            self.record_audit(
                "应用自动校准",
                id,
                format!(
                    "{:.2} dB -> {:.2} dB (增量 {:.2} dB)",
                    action.previous_trim_db, action.recommended_trim_db, action.delta_db
                ),
            );
        }
        Ok(applied)
    }

    pub fn summarize_bus(&self) -> BusCalibrationSummary {
        let mut locked_count = 0usize;
        let mut optimal_count = 0usize;
        let mut warning_count = 0usize;
        let mut exceeded_count = 0usize;
        let mut clipped_count = 0usize;
        let mut below_floor_count = 0usize;
        let mut power_sum = 0.0_f64;
        let mut amp_sum = 0.0_f64;
        let mut min_headroom = f64::INFINITY;

        for ch in self.channels.values() {
            if ch.locked {
                locked_count += 1;
            }
            match ch.evaluate_status(&self.config) {
                GainStageStatus::Optimal => optimal_count += 1,
                GainStageStatus::BelowReferenceFloor => below_floor_count += 1,
                GainStageStatus::HeadroomWarning => warning_count += 1,
                GainStageStatus::TruePeakExceeded => exceeded_count += 1,
                GainStageStatus::Clipped => clipped_count += 1,
            }
            let rms_lin = db_to_linear(ch.post_fader_rms_dbfs());
            let tp_lin = db_to_linear(ch.post_fader_true_peak_dbfs());
            power_sum += rms_lin * rms_lin;
            amp_sum += tp_lin;
            let margin = ch.headroom_to_ceiling_db(&self.config);
            if margin < min_headroom {
                min_headroom = margin;
            }
        }

        let uncorrelated_rms_sum_dbfs = if power_sum > 0.0 {
            10.0 * power_sum.log10()
        } else {
            DEFAULT_MIN_FADER_DB
        };
        let coherent_peak_sum_dbfs = if amp_sum > 0.0 {
            linear_to_db(amp_sum)
        } else {
            DEFAULT_MIN_FADER_DB
        };
        let min_headroom_to_ceiling_db = if min_headroom.is_finite() {
            min_headroom
        } else {
            0.0
        };

        BusCalibrationSummary {
            channel_count: self.channels.len(),
            locked_count,
            optimal_count,
            warning_count,
            exceeded_count,
            clipped_count,
            below_floor_count,
            uncorrelated_rms_sum_dbfs,
            coherent_peak_sum_dbfs,
            min_headroom_to_ceiling_db,
            fingerprint: self.compute_fingerprint(),
        }
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn verify_invariants(&self) -> Result<(), InputTrimSpecError> {
        self.config.validate()?;
        for (key, ch) in &self.channels {
            if key != &ch.channel_id {
                return Err(InputTrimSpecError::InvalidChannelId(key.clone()));
            }
            ch.validate(&self.config)?;
        }
        Ok(())
    }

    fn compute_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_update(hash, self.config.standard.label_zh().as_bytes());
        hash = fnv1a_update(hash, &self.config.reference_dbfs.to_bits().to_le_bytes());
        hash = fnv1a_update(
            hash,
            &self.config.true_peak_ceiling_dbfs.to_bits().to_le_bytes(),
        );
        for (id, ch) in &self.channels {
            hash = fnv1a_update(hash, id.as_bytes());
            hash = fnv1a_update(hash, &ch.trim.trim_db.to_bits().to_le_bytes());
            hash = fnv1a_update(hash, &ch.trim.pad.attenuation_db().to_bits().to_le_bytes());
            hash = fnv1a_update(hash, &[u8::from(ch.trim.polarity_inverted)]);
            hash = fnv1a_update(hash, &[u8::from(ch.trim.bypassed)]);
            hash = fnv1a_update(hash, &[u8::from(ch.locked)]);
            hash = fnv1a_update(hash, &ch.fader_db.to_bits().to_le_bytes());
        }
        hash
    }

    fn record_audit(&mut self, action: &str, channel_id: &str, detail: String) {
        if self.audit_log.len() >= self.max_audit_entries {
            self.audit_log.remove(0);
        }
        let seq = self.next_sequence;
        self.next_sequence += 1;
        self.audit_log.push(AuditEntry {
            sequence: seq,
            action: action.to_string(),
            channel_id: channel_id.to_string(),
            detail,
        });
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if linear <= 0.0 {
        DEFAULT_MIN_FADER_DB
    } else {
        20.0 * linear.log10()
    }
}

pub fn compute_recommended_trim(
    ch: &ChannelGainStage,
    cfg: &ReferenceLevelConfig,
) -> ChannelCalibrationAction {
    let pad_db = ch.trim.pad.attenuation_db();
    let desired_for_rms = cfg.reference_dbfs - ch.measured_rms_dbfs - pad_db;
    let max_for_peak = cfg.true_peak_ceiling_dbfs - ch.measured_true_peak_dbfs - pad_db;

    let mut target = desired_for_rms;
    let mut peak_limited = false;
    if target > max_for_peak {
        target = max_for_peak;
        peak_limited = true;
    }

    let raw_delta = target - ch.trim.trim_db;
    let mut step_limited = false;
    let clamped_delta = if raw_delta > cfg.max_auto_step_db {
        step_limited = true;
        cfg.max_auto_step_db
    } else if raw_delta < -cfg.max_auto_step_db {
        step_limited = true;
        -cfg.max_auto_step_db
    } else {
        raw_delta
    };

    let recommended = (ch.trim.trim_db + clamped_delta).clamp(cfg.min_trim_db, cfg.max_trim_db);
    let mut simulated = ch.clone();
    simulated.trim.trim_db = recommended;
    let resulting_status = simulated.evaluate_status(cfg);

    ChannelCalibrationAction {
        channel_id: ch.channel_id.clone(),
        previous_trim_db: ch.trim.trim_db,
        recommended_trim_db: recommended,
        delta_db: recommended - ch.trim.trim_db,
        peak_limited,
        step_limited,
        resulting_status,
    }
}

fn validate_channel_id(channel_id: &str) -> Result<(), InputTrimSpecError> {
    if channel_id.trim().is_empty()
        || !channel_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Err(InputTrimSpecError::InvalidChannelId(channel_id.to_string()));
    }
    Ok(())
}

fn ensure_finite(value: f64, field: &str) -> Result<(), InputTrimSpecError> {
    if !value.is_finite() {
        return Err(InputTrimSpecError::NonFiniteValue {
            field: field.to_string(),
        });
    }
    Ok(())
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
