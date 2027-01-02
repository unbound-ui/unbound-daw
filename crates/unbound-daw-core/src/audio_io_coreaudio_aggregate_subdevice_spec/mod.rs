use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

const KEY_AGGREGATE_DEVICE_NAME: &str = "name";
const KEY_AGGREGATE_DEVICE_UID: &str = "uid";
const KEY_AGGREGATE_MASTER_SUBDEVICE: &str = "master";
const KEY_AGGREGATE_SUBDEVICE_LIST: &str = "subdevices";
const KEY_SUBDEVICE_UID: &str = "uid";
const KEY_SUBDEVICE_DRIFT_COMPENSATION: &str = "drift";
const KEY_SUBDEVICE_DRIFT_QUALITY: &str = "drift_quality";
const KEY_SUBDEVICE_INPUT_CHANNELS: &str = "channels-in";
const KEY_SUBDEVICE_OUTPUT_CHANNELS: &str = "channels-out";

const MAX_DRIFT_COMPENSATION_PPM: u32 = 5_000;
const MIN_SUBDEVICES_FOR_AGGREGATE: usize = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AggregateDeviceError {
    EmptyAggregateIdentity,
    EmptySubDeviceList,
    InvalidSubDeviceUid(String),
    DuplicateSubDeviceUid(String),
    NestedAggregateForbidden(String),
    ZeroChannelSubDevice(String),
    InvalidNominalSampleRate {
        uid: String,
        sample_rate_hz: u32,
    },
    EmptySupportedRates(String),
    MasterClockNotFound(String),
    MasterClockDriftForbidden(String),
    NoCommonSampleRate,
    DriftExceedsThreshold {
        uid: String,
        drift_ppm: u32,
        limit_ppm: u32,
    },
    InvalidDriftQualityRaw(u32),
    InvariantViolation(String),
}

impl AggregateDeviceError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyAggregateIdentity => "聚合设备标识或名称不能为空".to_string(),
            Self::EmptySubDeviceList => "聚合设备子设备列表不能为空".to_string(),
            Self::InvalidSubDeviceUid(uid) => {
                format!("子设备标识无效：{uid}")
            }
            Self::DuplicateSubDeviceUid(uid) => {
                format!("子设备标识重复：{uid}")
            }
            Self::NestedAggregateForbidden(uid) => {
                format!("不允许嵌套聚合设备作为子设备：{uid}")
            }
            Self::ZeroChannelSubDevice(uid) => {
                format!("子设备输入与输出声道数不能同时为零：{uid}")
            }
            Self::InvalidNominalSampleRate {
                uid,
                sample_rate_hz,
            } => {
                format!("子设备 {uid} 的标称采样率无效：{sample_rate_hz} Hz")
            }
            Self::EmptySupportedRates(uid) => {
                format!("子设备 {uid} 的支持采样率集合不能为空")
            }
            Self::MasterClockNotFound(uid) => {
                format!("指定的主时钟源子设备不存在：{uid}")
            }
            Self::MasterClockDriftForbidden(uid) => {
                format!("主时钟源子设备 {uid} 严禁启用漂移校正")
            }
            Self::NoCommonSampleRate => "所有子设备之间不存在公共采样率".to_string(),
            Self::DriftExceedsThreshold {
                uid,
                drift_ppm,
                limit_ppm,
            } => {
                format!("子设备 {uid} 的时钟漂移 {drift_ppm} ppm 超出上限 {limit_ppm} ppm")
            }
            Self::InvalidDriftQualityRaw(raw) => {
                format!("无效的漂移校正质量编码：{raw}")
            }
            Self::InvariantViolation(detail) => {
                format!("聚合设备拓扑不变量校验失败：{detail}")
            }
        }
    }
}

impl fmt::Display for AggregateDeviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for AggregateDeviceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SubDeviceTransport {
    BuiltIn,
    Pci,
    Thunderbolt,
    Usb,
    FireWire,
    Bluetooth,
    Virtual,
    NetworkAvb,
    Aggregate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockStabilityTier {
    WordClockOrPtp,
    HardwareCrystal,
    SoftwareSynced,
    WirelessPacketized,
}

impl ClockStabilityTier {
    pub fn rank(self) -> u8 {
        match self {
            Self::WordClockOrPtp => 4,
            Self::HardwareCrystal => 3,
            Self::SoftwareSynced => 2,
            Self::WirelessPacketized => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriftCompensationQuality {
    Minimum,
    Low,
    Medium,
    High,
    Maximum,
}

impl DriftCompensationQuality {
    pub fn raw_code(self) -> u32 {
        match self {
            Self::Minimum => 0,
            Self::Low => 32,
            Self::Medium => 64,
            Self::High => 96,
            Self::Maximum => 127,
        }
    }

    pub fn from_raw_code(raw: u32) -> Result<Self, AggregateDeviceError> {
        match raw {
            0 => Ok(Self::Minimum),
            32 => Ok(Self::Low),
            64 => Ok(Self::Medium),
            96 => Ok(Self::High),
            127 => Ok(Self::Maximum),
            other => Err(AggregateDeviceError::InvalidDriftQualityRaw(other)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubDeviceClockState {
    pub measured_drift_ppm: u32,
    pub is_online: bool,
    pub has_external_clock_lock: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubDeviceSpec {
    pub uid: String,
    pub display_name: String,
    pub transport: SubDeviceTransport,
    pub input_channels: u16,
    pub output_channels: u16,
    pub nominal_sample_rate_hz: u32,
    pub supported_sample_rates_hz: BTreeSet<u32>,
    pub safety_offset_frames: u32,
    pub stability_tier: ClockStabilityTier,
    pub clock_state: SubDeviceClockState,
    pub requested_drift_compensation: Option<bool>,
    pub requested_drift_quality: Option<DriftCompensationQuality>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MasterClockPolicy {
    ExplicitUid(String),
    AutoBestStability,
    PreferInputDevice,
    PreferOutputDevice,
    PreferLowestLatency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRateNegotiationPolicy {
    RequireCommonHighest,
    PreferTargetRate(u32),
    LockToMasterNominal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregateDevicePolicy {
    pub aggregate_uid: String,
    pub aggregate_name: String,
    pub is_private: bool,
    pub is_stacked: bool,
    pub strict_drift_override: bool,
    pub max_drift_ppm: u32,
    pub default_drift_quality: DriftCompensationQuality,
    pub master_clock_policy: MasterClockPolicy,
    pub sample_rate_policy: SampleRateNegotiationPolicy,
}

impl Default for AggregateDevicePolicy {
    fn default() -> Self {
        Self {
            aggregate_uid: "com.unbound.daw.aggregate.default".to_string(),
            aggregate_name: "Unbound 聚合音频设备".to_string(),
            is_private: true,
            is_stacked: false,
            strict_drift_override: true,
            max_drift_ppm: MAX_DRIFT_COMPENSATION_PPM,
            default_drift_quality: DriftCompensationQuality::High,
            master_clock_policy: MasterClockPolicy::AutoBestStability,
            sample_rate_policy: SampleRateNegotiationPolicy::RequireCommonHighest,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubDeviceTopologyNode {
    pub uid: String,
    pub display_name: String,
    pub transport: SubDeviceTransport,
    pub is_master_clock: bool,
    pub drift_compensation_enabled: bool,
    pub drift_quality: DriftCompensationQuality,
    pub input_channels: u16,
    pub output_channels: u16,
    pub safety_offset_frames: u32,
    pub measured_drift_ppm: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreAudioDictionaryKeys {
    pub aggregate_name_key: String,
    pub aggregate_uid_key: String,
    pub master_subdevice_key: String,
    pub subdevice_list_key: String,
    pub subdevice_uid_key: String,
    pub drift_compensation_key: String,
    pub drift_quality_key: String,
    pub input_channels_key: String,
    pub output_channels_key: String,
}

impl Default for CoreAudioDictionaryKeys {
    fn default() -> Self {
        Self {
            aggregate_name_key: KEY_AGGREGATE_DEVICE_NAME.to_string(),
            aggregate_uid_key: KEY_AGGREGATE_DEVICE_UID.to_string(),
            master_subdevice_key: KEY_AGGREGATE_MASTER_SUBDEVICE.to_string(),
            subdevice_list_key: KEY_AGGREGATE_SUBDEVICE_LIST.to_string(),
            subdevice_uid_key: KEY_SUBDEVICE_UID.to_string(),
            drift_compensation_key: KEY_SUBDEVICE_DRIFT_COMPENSATION.to_string(),
            drift_quality_key: KEY_SUBDEVICE_DRIFT_QUALITY.to_string(),
            input_channels_key: KEY_SUBDEVICE_INPUT_CHANNELS.to_string(),
            output_channels_key: KEY_SUBDEVICE_OUTPUT_CHANNELS.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregateTopologyPlan {
    pub aggregate_uid: String,
    pub aggregate_name: String,
    pub master_clock_uid: String,
    pub common_sample_rate_hz: u32,
    pub total_input_channels: u32,
    pub total_output_channels: u32,
    pub is_private: bool,
    pub is_stacked: bool,
    pub nodes: BTreeMap<String, SubDeviceTopologyNode>,
    pub dictionary_keys: CoreAudioDictionaryKeys,
    pub warnings_zh: Vec<String>,
    pub fingerprint_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockFailoverResult {
    pub previous_master_uid: String,
    pub new_master_uid: String,
    pub updated_plan: AggregateTopologyPlan,
    pub reason_zh: String,
}

pub fn validate_subdevice(spec: &SubDeviceSpec) -> Result<(), AggregateDeviceError> {
    if spec.uid.trim().is_empty() {
        return Err(AggregateDeviceError::InvalidSubDeviceUid(spec.uid.clone()));
    }
    if spec.transport == SubDeviceTransport::Aggregate {
        return Err(AggregateDeviceError::NestedAggregateForbidden(
            spec.uid.clone(),
        ));
    }
    if spec.input_channels == 0 && spec.output_channels == 0 {
        return Err(AggregateDeviceError::ZeroChannelSubDevice(spec.uid.clone()));
    }
    if spec.nominal_sample_rate_hz == 0 {
        return Err(AggregateDeviceError::InvalidNominalSampleRate {
            uid: spec.uid.clone(),
            sample_rate_hz: spec.nominal_sample_rate_hz,
        });
    }
    if spec.supported_sample_rates_hz.is_empty() {
        return Err(AggregateDeviceError::EmptySupportedRates(spec.uid.clone()));
    }
    if !spec
        .supported_sample_rates_hz
        .contains(&spec.nominal_sample_rate_hz)
    {
        return Err(AggregateDeviceError::InvalidNominalSampleRate {
            uid: spec.uid.clone(),
            sample_rate_hz: spec.nominal_sample_rate_hz,
        });
    }
    Ok(())
}

pub fn select_master_clock_uid(
    subdevices: &[SubDeviceSpec],
    policy: &MasterClockPolicy,
) -> Result<String, AggregateDeviceError> {
    if subdevices.is_empty() {
        return Err(AggregateDeviceError::EmptySubDeviceList);
    }

    match policy {
        MasterClockPolicy::ExplicitUid(target_uid) => {
            if let Some(found) = subdevices.iter().find(|s| s.uid == *target_uid) {
                Ok(found.uid.clone())
            } else {
                Err(AggregateDeviceError::MasterClockNotFound(
                    target_uid.clone(),
                ))
            }
        }
        MasterClockPolicy::AutoBestStability => {
            let mut best = &subdevices[0];
            for candidate in subdevices.iter().skip(1) {
                if candidate_score_stability(candidate) > candidate_score_stability(best) {
                    best = candidate;
                }
            }
            Ok(best.uid.clone())
        }
        MasterClockPolicy::PreferInputDevice => {
            let mut best = &subdevices[0];
            for candidate in subdevices.iter().skip(1) {
                if candidate_score_input(candidate) > candidate_score_input(best) {
                    best = candidate;
                }
            }
            Ok(best.uid.clone())
        }
        MasterClockPolicy::PreferOutputDevice => {
            let mut best = &subdevices[0];
            for candidate in subdevices.iter().skip(1) {
                if candidate_score_output(candidate) > candidate_score_output(best) {
                    best = candidate;
                }
            }
            Ok(best.uid.clone())
        }
        MasterClockPolicy::PreferLowestLatency => {
            let mut best = &subdevices[0];
            for candidate in subdevices.iter().skip(1) {
                if candidate_score_latency(candidate) > candidate_score_latency(best) {
                    best = candidate;
                }
            }
            Ok(best.uid.clone())
        }
    }
}

pub fn negotiate_common_sample_rate(
    subdevices: &[SubDeviceSpec],
    master_uid: &str,
    policy: SampleRateNegotiationPolicy,
) -> Result<u32, AggregateDeviceError> {
    if subdevices.is_empty() {
        return Err(AggregateDeviceError::EmptySubDeviceList);
    }

    let mut common = subdevices[0].supported_sample_rates_hz.clone();
    for spec in subdevices.iter().skip(1) {
        common = common
            .intersection(&spec.supported_sample_rates_hz)
            .copied()
            .collect();
    }

    if common.is_empty() {
        return Err(AggregateDeviceError::NoCommonSampleRate);
    }

    match policy {
        SampleRateNegotiationPolicy::RequireCommonHighest => match common.iter().next_back() {
            Some(rate) => Ok(*rate),
            None => Err(AggregateDeviceError::NoCommonSampleRate),
        },
        SampleRateNegotiationPolicy::PreferTargetRate(target) => {
            if common.contains(&target) {
                Ok(target)
            } else {
                match common.iter().next_back() {
                    Some(rate) => Ok(*rate),
                    None => Err(AggregateDeviceError::NoCommonSampleRate),
                }
            }
        }
        SampleRateNegotiationPolicy::LockToMasterNominal => {
            let master = subdevices.iter().find(|s| s.uid == master_uid);
            match master {
                Some(spec) => {
                    if common.contains(&spec.nominal_sample_rate_hz) {
                        Ok(spec.nominal_sample_rate_hz)
                    } else {
                        Err(AggregateDeviceError::NoCommonSampleRate)
                    }
                }
                None => Err(AggregateDeviceError::MasterClockNotFound(
                    master_uid.to_string(),
                )),
            }
        }
    }
}

pub fn plan_aggregate_topology(
    subdevices: &[SubDeviceSpec],
    policy: &AggregateDevicePolicy,
) -> Result<AggregateTopologyPlan, AggregateDeviceError> {
    if policy.aggregate_uid.trim().is_empty() || policy.aggregate_name.trim().is_empty() {
        return Err(AggregateDeviceError::EmptyAggregateIdentity);
    }
    if subdevices.len() < MIN_SUBDEVICES_FOR_AGGREGATE {
        return Err(AggregateDeviceError::EmptySubDeviceList);
    }

    let mut seen_uids = BTreeSet::new();
    for spec in subdevices {
        validate_subdevice(spec)?;
        if !seen_uids.insert(spec.uid.clone()) {
            return Err(AggregateDeviceError::DuplicateSubDeviceUid(
                spec.uid.clone(),
            ));
        }
    }

    let master_clock_uid = select_master_clock_uid(subdevices, &policy.master_clock_policy)?;
    let common_sample_rate_hz =
        negotiate_common_sample_rate(subdevices, &master_clock_uid, policy.sample_rate_policy)?;

    let mut nodes = BTreeMap::new();
    let mut warnings_zh = Vec::new();
    let mut total_input_channels: u32 = 0;
    let mut total_output_channels: u32 = 0;

    for spec in subdevices {
        let is_master_clock = spec.uid == master_clock_uid;
        if !is_master_clock && spec.clock_state.measured_drift_ppm > policy.max_drift_ppm {
            return Err(AggregateDeviceError::DriftExceedsThreshold {
                uid: spec.uid.clone(),
                drift_ppm: spec.clock_state.measured_drift_ppm,
                limit_ppm: policy.max_drift_ppm,
            });
        }

        let drift_compensation_enabled = if is_master_clock {
            if spec.requested_drift_compensation == Some(true) {
                if policy.strict_drift_override {
                    return Err(AggregateDeviceError::MasterClockDriftForbidden(
                        spec.uid.clone(),
                    ));
                }
                warnings_zh.push(format!(
                    "主时钟源子设备 {} 请求启用漂移校正，已按规范强制关闭",
                    spec.uid
                ));
            }
            false
        } else {
            match spec.requested_drift_compensation {
                Some(flag) => flag,
                None => true,
            }
        };

        let drift_quality = match spec.requested_drift_quality {
            Some(q) => q,
            None => policy.default_drift_quality,
        };

        if !is_master_clock && !drift_compensation_enabled {
            warnings_zh.push(format!(
                "从属子设备 {} 已显式关闭漂移校正，可能存在时钟漂移风险",
                spec.uid
            ));
        }
        if !spec.clock_state.is_online {
            warnings_zh.push(format!("子设备 {} 当前处于离线状态", spec.uid));
        }

        total_input_channels = total_input_channels.saturating_add(u32::from(spec.input_channels));
        total_output_channels =
            total_output_channels.saturating_add(u32::from(spec.output_channels));

        nodes.insert(
            spec.uid.clone(),
            SubDeviceTopologyNode {
                uid: spec.uid.clone(),
                display_name: spec.display_name.clone(),
                transport: spec.transport,
                is_master_clock,
                drift_compensation_enabled,
                drift_quality,
                input_channels: spec.input_channels,
                output_channels: spec.output_channels,
                safety_offset_frames: spec.safety_offset_frames,
                measured_drift_ppm: spec.clock_state.measured_drift_ppm,
            },
        );
    }

    let fingerprint_hex = compute_topology_fingerprint(
        &policy.aggregate_uid,
        &master_clock_uid,
        common_sample_rate_hz,
        &nodes,
    );

    let plan = AggregateTopologyPlan {
        aggregate_uid: policy.aggregate_uid.clone(),
        aggregate_name: policy.aggregate_name.clone(),
        master_clock_uid,
        common_sample_rate_hz,
        total_input_channels,
        total_output_channels,
        is_private: policy.is_private,
        is_stacked: policy.is_stacked,
        nodes,
        dictionary_keys: CoreAudioDictionaryKeys::default(),
        warnings_zh,
        fingerprint_hex,
    };

    verify_topology_invariants(&plan)?;
    Ok(plan)
}

pub fn failover_master_clock(
    subdevices: &[SubDeviceSpec],
    policy: &AggregateDevicePolicy,
    failed_master_uid: &str,
) -> Result<ClockFailoverResult, AggregateDeviceError> {
    let remaining: Vec<SubDeviceSpec> = subdevices
        .iter()
        .filter(|s| s.uid != failed_master_uid && s.clock_state.is_online)
        .cloned()
        .collect();

    if remaining.is_empty() {
        return Err(AggregateDeviceError::MasterClockNotFound(
            failed_master_uid.to_string(),
        ));
    }

    let mut next_policy = policy.clone();
    if let MasterClockPolicy::ExplicitUid(ref uid) = next_policy.master_clock_policy
        && uid == failed_master_uid
    {
        next_policy.master_clock_policy = MasterClockPolicy::AutoBestStability;
    }

    let mut sanitized = remaining;
    for spec in &mut sanitized {
        if spec.requested_drift_compensation == Some(true) {
            spec.requested_drift_compensation = None;
        }
    }

    let updated_plan = plan_aggregate_topology(&sanitized, &next_policy)?;
    let new_master_uid = updated_plan.master_clock_uid.clone();
    let reason_zh =
        format!("原主时钟源 {failed_master_uid} 失效，已切换至在线最优子设备 {new_master_uid}");

    Ok(ClockFailoverResult {
        previous_master_uid: failed_master_uid.to_string(),
        new_master_uid,
        updated_plan,
        reason_zh,
    })
}

pub fn verify_topology_invariants(
    plan: &AggregateTopologyPlan,
) -> Result<(), AggregateDeviceError> {
    if plan.nodes.is_empty() {
        return Err(AggregateDeviceError::InvariantViolation(
            "拓扑节点集合为空".to_string(),
        ));
    }

    let mut master_count: usize = 0;
    let mut sum_in: u32 = 0;
    let mut sum_out: u32 = 0;

    for (key, node) in &plan.nodes {
        if key != &node.uid {
            return Err(AggregateDeviceError::InvariantViolation(format!(
                "节点键 {key} 与子设备标识 {} 不一致",
                node.uid
            )));
        }
        if node.is_master_clock {
            master_count = master_count.saturating_add(1);
            if node.uid != plan.master_clock_uid {
                return Err(AggregateDeviceError::InvariantViolation(format!(
                    "主时钟标记节点 {} 与规划主时钟 {} 不一致",
                    node.uid, plan.master_clock_uid
                )));
            }
            if node.drift_compensation_enabled {
                return Err(AggregateDeviceError::InvariantViolation(format!(
                    "主时钟节点 {} 不可启用漂移校正",
                    node.uid
                )));
            }
        }
        sum_in = sum_in.saturating_add(u32::from(node.input_channels));
        sum_out = sum_out.saturating_add(u32::from(node.output_channels));
    }

    if master_count != 1 {
        return Err(AggregateDeviceError::InvariantViolation(format!(
            "主时钟源数量必须为 1，实际为 {master_count}"
        )));
    }
    if sum_in != plan.total_input_channels || sum_out != plan.total_output_channels {
        return Err(AggregateDeviceError::InvariantViolation(
            "聚合设备总声道数统计不一致".to_string(),
        ));
    }
    Ok(())
}

pub fn format_topology_summary_zh(plan: &AggregateTopologyPlan) -> String {
    let drift_enabled_count = plan
        .nodes
        .values()
        .filter(|n| n.drift_compensation_enabled)
        .count();
    format!(
        "聚合设备={} 主时钟={} 采样率={}Hz 子设备数={} 漂移校正开启={} 输入声道={} 输出声道={} 指纹={}",
        plan.aggregate_name,
        plan.master_clock_uid,
        plan.common_sample_rate_hz,
        plan.nodes.len(),
        drift_enabled_count,
        plan.total_input_channels,
        plan.total_output_channels,
        plan.fingerprint_hex
    )
}

fn candidate_score_stability(spec: &SubDeviceSpec) -> (u8, u8, u8, u32, String) {
    let online_bit = u8::from(spec.clock_state.is_online);
    let ext_lock_bit = u8::from(spec.clock_state.has_external_clock_lock);
    let tier = spec.stability_tier.rank();
    let inv_drift = u32::MAX.saturating_sub(spec.clock_state.measured_drift_ppm);
    (online_bit, ext_lock_bit, tier, inv_drift, spec.uid.clone())
}

fn candidate_score_input(spec: &SubDeviceSpec) -> (u8, u8, u8, u32, String) {
    let has_in = u8::from(spec.input_channels > 0);
    let online_bit = u8::from(spec.clock_state.is_online);
    let tier = spec.stability_tier.rank();
    let inv_drift = u32::MAX.saturating_sub(spec.clock_state.measured_drift_ppm);
    (has_in, online_bit, tier, inv_drift, spec.uid.clone())
}

fn candidate_score_output(spec: &SubDeviceSpec) -> (u8, u8, u8, u32, String) {
    let has_out = u8::from(spec.output_channels > 0);
    let online_bit = u8::from(spec.clock_state.is_online);
    let tier = spec.stability_tier.rank();
    let inv_drift = u32::MAX.saturating_sub(spec.clock_state.measured_drift_ppm);
    (has_out, online_bit, tier, inv_drift, spec.uid.clone())
}

fn candidate_score_latency(spec: &SubDeviceSpec) -> (u8, u32, u8, u32, String) {
    let online_bit = u8::from(spec.clock_state.is_online);
    let inv_offset = u32::MAX.saturating_sub(spec.safety_offset_frames);
    let tier = spec.stability_tier.rank();
    let inv_drift = u32::MAX.saturating_sub(spec.clock_state.measured_drift_ppm);
    (online_bit, inv_offset, tier, inv_drift, spec.uid.clone())
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_topology_fingerprint(
    aggregate_uid: &str,
    master_clock_uid: &str,
    common_sample_rate_hz: u32,
    nodes: &BTreeMap<String, SubDeviceTopologyNode>,
) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, aggregate_uid.as_bytes());
    hash = fnv1a_update(hash, &[0]);
    hash = fnv1a_update(hash, master_clock_uid.as_bytes());
    hash = fnv1a_update(hash, &common_sample_rate_hz.to_le_bytes());

    for (uid, node) in nodes {
        hash = fnv1a_update(hash, uid.as_bytes());
        hash = fnv1a_update(hash, &[u8::from(node.is_master_clock)]);
        hash = fnv1a_update(hash, &[u8::from(node.drift_compensation_enabled)]);
        hash = fnv1a_update(hash, &node.drift_quality.raw_code().to_le_bytes());
        hash = fnv1a_update(hash, &node.input_channels.to_le_bytes());
        hash = fnv1a_update(hash, &node.output_channels.to_le_bytes());
    }

    format!("{hash:016x}")
}

#[cfg(test)]
mod tests;
