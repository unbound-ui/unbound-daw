use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OutputPortPair {
    pub left: u16,
    pub right: u16,
}

impl OutputPortPair {
    pub fn new(left: u16, right: u16) -> Result<Self, CuePreviewError> {
        if left == right {
            return Err(CuePreviewError::InvalidPortPair {
                reason: "左右物理输出端口不能相同",
            });
        }
        Ok(Self { left, right })
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.left == other.left
            || self.left == other.right
            || self.right == other.left
            || self.right == other.right
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueRouteMode {
    CueOnly,
    MasterOnly,
    BlendMix,
    SplitMono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueSourceKind {
    TrackPreFader,
    TrackPostFader,
    ClipPreview,
    MetronomeClick,
    TalkbackMic,
    ReturnAux,
}

impl CueSourceKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TrackPreFader => "推子前音轨",
            Self::TrackPostFader => "推子后音轨",
            Self::ClipPreview => "片段预听",
            Self::MetronomeClick => "节拍器滴答",
            Self::TalkbackMic => "对讲话筒",
            Self::ReturnAux => "辅助返送",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloMutexPolicy {
    ExclusiveSingle,
    AdditiveMulti,
    GroupExclusive,
    SoloInPlaceLocked,
}

impl SoloMutexPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExclusiveSingle => "单通道独占互斥",
            Self::AdditiveMulti => "多通道叠加监听",
            Self::GroupExclusive => "同组互斥跨组叠加",
            Self::SoloInPlaceLocked => "主输出安全锁定互斥",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusRouteSpec {
    pub bus_id: u16,
    pub label: String,
    pub output_ports: OutputPortPair,
    pub route_mode: CueRouteMode,
    pub blend_ratio: f32,
    pub split_swap_lr: bool,
    pub isolate_from_master: bool,
    pub sample_rate_hz: u32,
}

impl BusRouteSpec {
    pub fn validate(&self, main_output_ports: OutputPortPair) -> Result<(), CuePreviewError> {
        if self.bus_id == 0 {
            return Err(CuePreviewError::InvalidBusId { bus_id: 0 });
        }
        if self.label.trim().is_empty() {
            return Err(CuePreviewError::EmptyLabel {
                target: "耳机母线名称",
            });
        }
        if self.output_ports.left == self.output_ports.right {
            return Err(CuePreviewError::InvalidPortPair {
                reason: "耳机母线左右输出端口不能相同",
            });
        }
        if self.isolate_from_master && self.output_ports.overlaps(main_output_ports) {
            return Err(CuePreviewError::PortConflictWithMaster {
                bus_id: self.bus_id,
                left: self.output_ports.left,
                right: self.output_ports.right,
            });
        }
        if !self.blend_ratio.is_finite() || !(0.0..=1.0).contains(&self.blend_ratio) {
            return Err(CuePreviewError::OutOfRange {
                field: "母线混听比例",
                value: self.blend_ratio,
                min: 0.0,
                max: 1.0,
            });
        }
        if !is_supported_sample_rate(self.sample_rate_hz) {
            return Err(CuePreviewError::UnsupportedSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorVolumeConfig {
    pub cue_level_db: f32,
    pub master_monitor_db: f32,
    pub dim_attenuation_db: f32,
    pub safety_ceiling_db: f32,
    pub dim_active: bool,
    pub mono_fold: bool,
    pub headphone_mute: bool,
    pub ramp_ms: f32,
}

impl Default for MonitorVolumeConfig {
    fn default() -> Self {
        Self {
            cue_level_db: -6.0,
            master_monitor_db: -12.0,
            dim_attenuation_db: -18.0,
            safety_ceiling_db: 0.0,
            dim_active: false,
            mono_fold: false,
            headphone_mute: false,
            ramp_ms: 8.0,
        }
    }
}

impl MonitorVolumeConfig {
    pub fn validate(&self) -> Result<(), CuePreviewError> {
        validate_finite_range("预听监听音量(dB)", self.cue_level_db, -60.0, 6.0)?;
        validate_finite_range("主混监听音量(dB)", self.master_monitor_db, -60.0, 6.0)?;
        validate_finite_range("衰减压低量(dB)", self.dim_attenuation_db, -40.0, -3.0)?;
        validate_finite_range("耳机安全上限(dB)", self.safety_ceiling_db, -24.0, 6.0)?;
        validate_finite_range("音量平滑斜坡(ms)", self.ramp_ms, 0.5, 200.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorGainFrame {
    pub cue_left: f32,
    pub cue_right: f32,
    pub master_left: f32,
    pub master_right: f32,
    pub ramp_samples: u32,
    pub limited_by_ceiling: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelCueState {
    pub channel_id: u32,
    pub label: String,
    pub source_kind: CueSourceKind,
    pub mutex_group: u16,
    pub cue_active: bool,
    pub solo_safe: bool,
    pub trim_db: f32,
    pub locked: bool,
}

impl ChannelCueState {
    pub fn validate(&self) -> Result<(), CuePreviewError> {
        if self.channel_id == 0 {
            return Err(CuePreviewError::InvalidChannelId { channel_id: 0 });
        }
        if self.label.trim().is_empty() {
            return Err(CuePreviewError::EmptyLabel {
                target: "通道名称"
            });
        }
        validate_finite_range("通道预听微调(dB)", self.trim_db, -24.0, 12.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MutexTransitionEvent {
    pub seq: u64,
    pub triggered_by_channel: u32,
    pub activated: bool,
    pub cleared_channels: Vec<u32>,
    pub policy: SoloMutexPolicy,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CuePreviewSummary {
    pub active_bus_id: u16,
    pub bus_count: usize,
    pub channel_count: usize,
    pub active_cue_count: usize,
    pub solo_safe_count: usize,
    pub locked_count: usize,
    pub solo_policy: SoloMutexPolicy,
    pub foh_solo_lock: bool,
    pub route_mode: CueRouteMode,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CuePreviewError {
    InvalidPortPair {
        reason: &'static str,
    },
    InvalidBusId {
        bus_id: u16,
    },
    DuplicateBusId {
        bus_id: u16,
    },
    BusNotFound {
        bus_id: u16,
    },
    InvalidChannelId {
        channel_id: u32,
    },
    DuplicateChannelId {
        channel_id: u32,
    },
    ChannelNotFound {
        channel_id: u32,
    },
    ChannelLocked {
        channel_id: u32,
    },
    EmptyLabel {
        target: &'static str,
    },
    PortConflictWithMaster {
        bus_id: u16,
        left: u16,
        right: u16,
    },
    OutOfRange {
        field: &'static str,
        value: f32,
        min: f32,
        max: f32,
    },
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    FohSoloLockViolation {
        policy: SoloMutexPolicy,
    },
}

impl fmt::Display for CuePreviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPortPair { reason } => write!(f, "物理输出端口对无效：{reason}"),
            Self::InvalidBusId { bus_id } => {
                write!(f, "耳机母线编号无效：{bus_id}（必须大于 0）")
            }
            Self::DuplicateBusId { bus_id } => write!(f, "耳机母线编号重复：{bus_id}"),
            Self::BusNotFound { bus_id } => write!(f, "未找到指定耳机母线：{bus_id}"),
            Self::InvalidChannelId { channel_id } => {
                write!(f, "通道编号无效：{channel_id}（必须大于 0）")
            }
            Self::DuplicateChannelId { channel_id } => write!(f, "通道编号重复：{channel_id}"),
            Self::ChannelNotFound { channel_id } => write!(f, "未找到指定通道：{channel_id}"),
            Self::ChannelLocked { channel_id } => {
                write!(f, "通道 {channel_id} 已锁定，禁止修改预听状态")
            }
            Self::EmptyLabel { target } => write!(f, "{target}不能为空"),
            Self::PortConflictWithMaster {
                bus_id,
                left,
                right,
            } => write!(
                f,
                "耳机母线 {bus_id} 的物理端口 ({left}, {right}) 与主输出重叠，存在串音泄露风险"
            ),
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "{field} 数值 {value} 超出允许范围 [{min}, {max}] 或为非有限数"
            ),
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(f, "不支持的采样率：{sample_rate_hz} Hz")
            }
            Self::FohSoloLockViolation { policy } => write!(
                f,
                "主输出安全锁已开启，禁止切换为可能导致漏音的互斥策略：{}",
                policy.label_zh()
            ),
        }
    }
}

impl std::error::Error for CuePreviewError {}

#[derive(Debug, Clone)]
pub struct CuePreviewEngine {
    main_output_ports: OutputPortPair,
    buses: BTreeMap<u16, BusRouteSpec>,
    channels: BTreeMap<u32, ChannelCueState>,
    active_bus_id: u16,
    solo_policy: SoloMutexPolicy,
    foh_solo_lock: bool,
    volume: MonitorVolumeConfig,
    audit_log: Vec<MutexTransitionEvent>,
    next_seq: u64,
}

impl CuePreviewEngine {
    pub fn new(
        main_output_ports: OutputPortPair,
        default_bus: BusRouteSpec,
        volume: MonitorVolumeConfig,
    ) -> Result<Self, CuePreviewError> {
        if main_output_ports.left == main_output_ports.right {
            return Err(CuePreviewError::InvalidPortPair {
                reason: "主输出左右端口不能相同",
            });
        }
        default_bus.validate(main_output_ports)?;
        volume.validate()?;
        let active_bus_id = default_bus.bus_id;
        let mut buses = BTreeMap::new();
        buses.insert(active_bus_id, default_bus);
        Ok(Self {
            main_output_ports,
            buses,
            channels: BTreeMap::new(),
            active_bus_id,
            solo_policy: SoloMutexPolicy::ExclusiveSingle,
            foh_solo_lock: true,
            volume,
            audit_log: Vec::new(),
            next_seq: 1,
        })
    }

    pub fn register_bus(&mut self, spec: BusRouteSpec) -> Result<(), CuePreviewError> {
        spec.validate(self.main_output_ports)?;
        if self.buses.contains_key(&spec.bus_id) {
            return Err(CuePreviewError::DuplicateBusId {
                bus_id: spec.bus_id,
            });
        }
        self.buses.insert(spec.bus_id, spec);
        Ok(())
    }

    pub fn select_active_bus(&mut self, bus_id: u16) -> Result<(), CuePreviewError> {
        if !self.buses.contains_key(&bus_id) {
            return Err(CuePreviewError::BusNotFound { bus_id });
        }
        self.active_bus_id = bus_id;
        Ok(())
    }

    pub fn active_bus(&self) -> Result<&BusRouteSpec, CuePreviewError> {
        self.buses
            .get(&self.active_bus_id)
            .ok_or(CuePreviewError::BusNotFound {
                bus_id: self.active_bus_id,
            })
    }

    pub fn register_channel(&mut self, state: ChannelCueState) -> Result<(), CuePreviewError> {
        state.validate()?;
        if self.channels.contains_key(&state.channel_id) {
            return Err(CuePreviewError::DuplicateChannelId {
                channel_id: state.channel_id,
            });
        }
        self.channels.insert(state.channel_id, state);
        Ok(())
    }

    pub fn set_solo_policy(&mut self, policy: SoloMutexPolicy) -> Result<(), CuePreviewError> {
        if self.foh_solo_lock && policy == SoloMutexPolicy::AdditiveMulti {
            return Err(CuePreviewError::FohSoloLockViolation { policy });
        }
        self.solo_policy = policy;
        Ok(())
    }

    pub fn set_foh_solo_lock(&mut self, enabled: bool) {
        self.foh_solo_lock = enabled;
        if enabled && self.solo_policy == SoloMutexPolicy::AdditiveMulti {
            self.solo_policy = SoloMutexPolicy::SoloInPlaceLocked;
        }
    }

    pub fn update_volume(&mut self, volume: MonitorVolumeConfig) -> Result<(), CuePreviewError> {
        volume.validate()?;
        self.volume = volume;
        Ok(())
    }

    pub fn set_channel_locked(
        &mut self,
        channel_id: u32,
        locked: bool,
    ) -> Result<(), CuePreviewError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(CuePreviewError::ChannelNotFound { channel_id })?;
        ch.locked = locked;
        Ok(())
    }

    pub fn set_channel_cue(
        &mut self,
        channel_id: u32,
        active: bool,
    ) -> Result<MutexTransitionEvent, CuePreviewError> {
        let target_group = {
            let ch = self
                .channels
                .get(&channel_id)
                .ok_or(CuePreviewError::ChannelNotFound { channel_id })?;
            if ch.locked {
                return Err(CuePreviewError::ChannelLocked { channel_id });
            }
            ch.mutex_group
        };

        let mut cleared_channels = Vec::new();
        if active {
            let mut to_clear = Vec::new();
            for (other_id, other) in &self.channels {
                if *other_id == channel_id || !other.cue_active || other.solo_safe || other.locked {
                    continue;
                }
                let should_clear = match self.solo_policy {
                    SoloMutexPolicy::ExclusiveSingle | SoloMutexPolicy::SoloInPlaceLocked => true,
                    SoloMutexPolicy::GroupExclusive => other.mutex_group == target_group,
                    SoloMutexPolicy::AdditiveMulti => false,
                };
                if should_clear {
                    to_clear.push(*other_id);
                }
            }
            for clear_id in to_clear {
                if let Some(ch) = self.channels.get_mut(&clear_id) {
                    ch.cue_active = false;
                    cleared_channels.push(clear_id);
                }
            }
        }

        if let Some(target) = self.channels.get_mut(&channel_id) {
            target.cue_active = active;
        }

        let summary = if active {
            format!(
                "已启用通道 {} 预听（策略：{}，互斥清除 {} 个通道）",
                channel_id,
                self.solo_policy.label_zh(),
                cleared_channels.len()
            )
        } else {
            format!("已关闭通道 {} 预听", channel_id)
        };

        let event = MutexTransitionEvent {
            seq: self.next_seq,
            triggered_by_channel: channel_id,
            activated: active,
            cleared_channels,
            policy: self.solo_policy,
            summary,
        };
        self.next_seq = self.next_seq.saturating_add(1);
        self.audit_log.push(event.clone());
        Ok(event)
    }

    pub fn clear_all_cues(&mut self, include_solo_safe: bool) -> Vec<u32> {
        let mut cleared = Vec::new();
        for (id, ch) in &mut self.channels {
            if !ch.cue_active || ch.locked {
                continue;
            }
            if ch.solo_safe && !include_solo_safe {
                continue;
            }
            ch.cue_active = false;
            cleared.push(*id);
        }
        cleared
    }

    pub fn active_cue_channels(&self) -> BTreeSet<u32> {
        self.channels
            .iter()
            .filter_map(|(id, ch)| if ch.cue_active { Some(*id) } else { None })
            .collect()
    }

    pub fn evaluate_active_bus_gains(&self) -> Result<MonitorGainFrame, CuePreviewError> {
        let bus = self.active_bus()?;
        evaluate_monitor_gains(bus, &self.volume)
    }

    pub fn audit_log(&self) -> &[MutexTransitionEvent] {
        &self.audit_log
    }

    pub fn summary(&self) -> CuePreviewSummary {
        let route_mode = self
            .buses
            .get(&self.active_bus_id)
            .map(|b| b.route_mode)
            .unwrap_or(CueRouteMode::CueOnly);
        let active_cue_count = self.channels.values().filter(|c| c.cue_active).count();
        let solo_safe_count = self.channels.values().filter(|c| c.solo_safe).count();
        let locked_count = self.channels.values().filter(|c| c.locked).count();
        let fingerprint = self.state_fingerprint();
        CuePreviewSummary {
            active_bus_id: self.active_bus_id,
            bus_count: self.buses.len(),
            channel_count: self.channels.len(),
            active_cue_count,
            solo_safe_count,
            locked_count,
            solo_policy: self.solo_policy,
            foh_solo_lock: self.foh_solo_lock,
            route_mode,
            fingerprint,
        }
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        fn mix_u64(h: &mut u64, v: u64) {
            for b in v.to_le_bytes() {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x100000001b3);
            }
        }
        mix_u64(&mut h, u64::from(self.active_bus_id));
        mix_u64(&mut h, self.buses.len() as u64);
        for (id, bus) in &self.buses {
            mix_u64(&mut h, u64::from(*id));
            mix_u64(&mut h, u64::from(bus.output_ports.left));
            mix_u64(&mut h, u64::from(bus.output_ports.right));
            mix_u64(&mut h, bus.blend_ratio.to_bits() as u64);
        }
        for (id, ch) in &self.channels {
            mix_u64(&mut h, u64::from(*id));
            mix_u64(&mut h, u64::from(ch.mutex_group));
            mix_u64(&mut h, u64::from(ch.cue_active));
            mix_u64(&mut h, u64::from(ch.solo_safe));
            mix_u64(&mut h, u64::from(ch.locked));
        }
        mix_u64(&mut h, self.audit_log.len() as u64);
        h
    }
}

pub fn db_to_linear(db: f32) -> Result<f32, CuePreviewError> {
    if !db.is_finite() {
        return Err(CuePreviewError::OutOfRange {
            field: "分贝增益",
            value: db,
            min: -60.0,
            max: 12.0,
        });
    }
    if db <= -120.0 {
        return Ok(0.0);
    }
    Ok(10.0_f32.powf(db / 20.0))
}

pub fn plan_volume_ramp_samples(sample_rate_hz: u32, ramp_ms: f32) -> Result<u32, CuePreviewError> {
    if !is_supported_sample_rate(sample_rate_hz) {
        return Err(CuePreviewError::UnsupportedSampleRate { sample_rate_hz });
    }
    validate_finite_range("音量平滑斜坡(ms)", ramp_ms, 0.5, 200.0)?;
    let samples = ((sample_rate_hz as f64) * (ramp_ms as f64) / 1000.0).round();
    Ok(samples.max(1.0) as u32)
}

pub fn evaluate_monitor_gains(
    bus: &BusRouteSpec,
    volume: &MonitorVolumeConfig,
) -> Result<MonitorGainFrame, CuePreviewError> {
    volume.validate()?;
    let ramp_samples = plan_volume_ramp_samples(bus.sample_rate_hz, volume.ramp_ms)?;
    if volume.headphone_mute {
        return Ok(MonitorGainFrame {
            cue_left: 0.0,
            cue_right: 0.0,
            master_left: 0.0,
            master_right: 0.0,
            ramp_samples,
            limited_by_ceiling: false,
        });
    }

    let dim = if volume.dim_active {
        volume.dim_attenuation_db
    } else {
        0.0
    };
    let mut cue_db = volume.cue_level_db + dim;
    let mut master_db = volume.master_monitor_db + dim;
    let mut limited_by_ceiling = false;

    if cue_db > volume.safety_ceiling_db {
        cue_db = volume.safety_ceiling_db;
        limited_by_ceiling = true;
    }
    if master_db > volume.safety_ceiling_db {
        master_db = volume.safety_ceiling_db;
        limited_by_ceiling = true;
    }

    let cue_lin = db_to_linear(cue_db)?;
    let master_lin = db_to_linear(master_db)?;
    let half_pi = core::f32::consts::FRAC_PI_2;
    let ratio = bus.blend_ratio.clamp(0.0, 1.0);

    let (mut cl, mut cr, mut ml, mut mr) = match bus.route_mode {
        CueRouteMode::CueOnly => (cue_lin, cue_lin, 0.0, 0.0),
        CueRouteMode::MasterOnly => (0.0, 0.0, master_lin, master_lin),
        CueRouteMode::BlendMix => {
            let cue_w = (ratio * half_pi).sin();
            let master_w = (ratio * half_pi).cos();
            (
                cue_lin * cue_w,
                cue_lin * cue_w,
                master_lin * master_w,
                master_lin * master_w,
            )
        }
        CueRouteMode::SplitMono => {
            if bus.split_swap_lr {
                (0.0, cue_lin, master_lin, 0.0)
            } else {
                (cue_lin, 0.0, 0.0, master_lin)
            }
        }
    };

    if volume.mono_fold && bus.route_mode != CueRouteMode::SplitMono {
        let c_avg = (cl + cr) * 0.5;
        let m_avg = (ml + mr) * 0.5;
        cl = c_avg;
        cr = c_avg;
        ml = m_avg;
        mr = m_avg;
    }

    Ok(MonitorGainFrame {
        cue_left: cl,
        cue_right: cr,
        master_left: ml,
        master_right: mr,
        ramp_samples,
        limited_by_ceiling,
    })
}

fn validate_finite_range(
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), CuePreviewError> {
    if !value.is_finite() || value < min || value > max {
        return Err(CuePreviewError::OutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn is_supported_sample_rate(sample_rate_hz: u32) -> bool {
    matches!(sample_rate_hz, 44_100 | 48_000 | 88_200 | 96_000 | 192_000)
}

#[cfg(test)]
mod tests;
