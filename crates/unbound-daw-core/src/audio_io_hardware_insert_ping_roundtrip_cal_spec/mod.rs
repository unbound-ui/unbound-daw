use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const EPSILON_ENERGY: f64 = 1.0e-18;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_PROBE_AVERAGE_COUNT: u8 = 16;
const MIN_MLS_ORDER: u8 = 5;
const MAX_MLS_ORDER: u8 = 12;
const MIN_AMPLITUDE_DBFS: f64 = -36.0;
const MAX_AMPLITUDE_DBFS: f64 = -0.5;
const MAX_SAFE_TRIM_DB: f64 = 24.0;
const MAX_ALLOWED_PDC_SAMPLES: u32 = 192_000;
const SIDELOBE_GUARD_RADIUS: usize = 4;

pub type CalResult<T> = Result<T, HardwareInsertCalError>;

#[derive(Debug, Clone, PartialEq)]
pub enum HardwareInsertCalError {
    InvalidSampleRate(u32),
    InvalidPortPair(String, String),
    PortConflict(String, u16, String),
    InsertNotFound(String),
    InvalidProbeConfig(String),
    SignalLengthMismatch(usize, usize),
    ChannelCountMismatch(usize, usize),
    SignalContainsNonFinite(usize, usize),
    ReturnSignalTooWeak(usize, f64, f64),
    ReturnSignalClipped(usize, usize, f64),
    CorrelationConfidenceTooLow(usize, f64, f64),
    SnrTooLow(usize, f64, f64),
    StereoSkewExceeded(f64, f64),
    StereoPolarityMismatch(PolarityVerdict, PolarityVerdict),
    GainMismatchOutOfRange(usize, f64, f64),
    PdcCompensationOverflow(String, u64, u32),
    InvalidPolicyParameter(String),
    CalibrationSessionNotReady(String, CalibrationPhase),
    CalibrationProfileNotFound(String),
    RollbackUnavailable(String),
}

impl fmt::Display for HardwareInsertCalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => write!(
                f,
                "采样率非法：{} Hz，允许范围 {} 至 {} Hz",
                sr, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidPortPair(id, d) => write!(f, "硬件插入「{}」端口配置无效：{}", id, d),
            Self::PortConflict(dev, port, owner) => {
                write!(
                    f,
                    "物理端口冲突：设备「{}」端口 #{} 已被「{}」占用",
                    dev, port, owner
                )
            }
            Self::InsertNotFound(id) => write!(f, "未找到硬件插入节点「{}」", id),
            Self::InvalidProbeConfig(d) => write!(f, "脉冲探测配置无效：{}", d),
            Self::SignalLengthMismatch(req, act) => {
                write!(
                    f,
                    "采集信号长度不足：至少需要 {} 采样点，实际 {} 采样点",
                    req, act
                )
            }
            Self::ChannelCountMismatch(req, act) => {
                write!(f, "通道数不匹配：拓扑需要 {} 路，实际传入 {} 路", req, act)
            }
            Self::SignalContainsNonFinite(ch, idx) => {
                write!(
                    f,
                    "通道 #{} 第 {} 个采样点包含非有限值（NaN 或无穷大）",
                    ch, idx
                )
            }
            Self::ReturnSignalTooWeak(ch, db, floor) => {
                write!(
                    f,
                    "通道 #{} 返回信号过弱：实测 {:.2} dBFS，低于门限 {:.2} dBFS",
                    ch, db, floor
                )
            }
            Self::ReturnSignalClipped(ch, cnt, peak) => {
                write!(
                    f,
                    "通道 #{} 返回信号削波过载：{} 点超限，峰值 {:.2} dBFS",
                    ch, cnt, peak
                )
            }
            Self::CorrelationConfidenceTooLow(ch, val, min) => {
                write!(
                    f,
                    "通道 #{} 互相关置信度不足：实测 {:.4}，低于门限 {:.4}",
                    ch, val, min
                )
            }
            Self::SnrTooLow(ch, snr, min) => {
                write!(
                    f,
                    "通道 #{} 回环信噪比过低：实测 {:.2} dB，低于门限 {:.2} dB",
                    ch, snr, min
                )
            }
            Self::StereoSkewExceeded(skew, max) => {
                write!(
                    f,
                    "立体声左右延迟偏差过大：实测 {:.3} 采样点，上限 {:.3} 采样点",
                    skew, max
                )
            }
            Self::StereoPolarityMismatch(l, r) => {
                write!(
                    f,
                    "立体声左右极性不一致：左「{}」，右「{}」",
                    l.label_zh(),
                    r.label_zh()
                )
            }
            Self::GainMismatchOutOfRange(ch, g, max) => {
                write!(
                    f,
                    "通道 #{} 回路增益偏差 {:.2} dB 超出安全微调范围 ±{:.2} dB",
                    ch, g, max
                )
            }
            Self::PdcCompensationOverflow(id, val, max) => {
                write!(
                    f,
                    "硬件插入「{}」PDC 补偿 {} 采样点超出上限 {} 采样点",
                    id, val, max
                )
            }
            Self::InvalidPolicyParameter(d) => write!(f, "校准策略参数非法：{}", d),
            Self::CalibrationSessionNotReady(id, ph) => {
                write!(
                    f,
                    "硬件插入「{}」当前状态为「{}」，无法写入 PDC",
                    id,
                    ph.label_zh()
                )
            }
            Self::CalibrationProfileNotFound(id) => {
                write!(f, "未找到硬件插入「{}」的已提交 PDC 校准记录", id)
            }
            Self::RollbackUnavailable(id) => write!(f, "硬件插入「{}」无历史 PDC 版本可回滚", id),
        }
    }
}

impl Error for HardwareInsertCalError {}

fn fnv1a_bytes(state: u64, bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(state, |h, b| (h ^ u64::from(*b)).wrapping_mul(FNV1A_PRIME))
}

fn fnv1a_f64(state: u64, value: f64) -> u64 {
    let norm = if value == 0.0 { 0.0 } else { value };
    fnv1a_bytes(state, &norm.to_bits().to_le_bytes())
}

fn fnv1a_str(state: u64, text: &str) -> u64 {
    let h = fnv1a_bytes(state, &(text.len() as u64).to_le_bytes());
    fnv1a_bytes(h, text.as_bytes())
}

pub fn linear_to_dbfs(linear: f64) -> f64 {
    let mag = linear.abs();
    if mag <= 1.0e-12 {
        -240.0
    } else {
        20.0 * mag.log10()
    }
}

pub fn dbfs_to_linear(dbfs: f64) -> f64 {
    if !dbfs.is_finite() {
        0.0
    } else {
        10.0_f64.powf(dbfs / 20.0)
    }
}

pub fn samples_to_ms(samples: f64, sr: u32) -> f64 {
    if sr == 0 {
        0.0
    } else {
        samples * 1000.0 / f64::from(sr)
    }
}

pub fn samples_to_us(samples: f64, sr: u32) -> f64 {
    if sr == 0 {
        0.0
    } else {
        samples * 1_000_000.0 / f64::from(sr)
    }
}

fn validate_sr(sr: u32) -> CalResult<()> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
        return Err(HardwareInsertCalError::InvalidSampleRate(sr));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelTopology {
    Mono,
    Stereo,
    DualMono,
    MidSide,
}

impl ChannelTopology {
    pub fn channel_count(self) -> usize {
        if self == Self::Mono { 1 } else { 2 }
    }

    pub fn is_stereo_pair(self) -> bool {
        matches!(self, Self::Stereo | Self::MidSide)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声联动",
            Self::DualMono => "双单声道独立",
            Self::MidSide => "中侧声道（M/S）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhysicalPortKind {
    AnalogBalancedLine,
    AnalogUnbalanced,
    AesEbuDigital,
    SpdifCoaxial,
    AdatOptical,
    DanteNetwork,
}

impl PhysicalPortKind {
    pub fn is_digital(self) -> bool {
        !matches!(self, Self::AnalogBalancedLine | Self::AnalogUnbalanced)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AnalogBalancedLine => "模拟平衡线路",
            Self::AnalogUnbalanced => "模拟非平衡线路",
            Self::AesEbuDigital => "AES/EBU 数字接口",
            Self::SpdifCoaxial => "S/PDIF 同轴接口",
            Self::AdatOptical => "ADAT 光纤接口",
            Self::DanteNetwork => "Dante 网络接口",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NominalOperatingLevel {
    Plus4Dbu,
    Minus10Dbv,
    Plus18DbuEbu,
    Plus24DbuMastering,
    DigitalZeroDbfs,
}

impl NominalOperatingLevel {
    pub fn headroom_db(self) -> f64 {
        match self {
            Self::Plus4Dbu | Self::Plus18DbuEbu => 18.0,
            Self::Minus10Dbv => 12.0,
            Self::Plus24DbuMastering => 20.0,
            Self::DigitalZeroDbfs => 0.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Plus4Dbu => "+4 dBu 专业线路",
            Self::Minus10Dbv => "-10 dBV 消费级",
            Self::Plus18DbuEbu => "+18 dBu EBU 广播",
            Self::Plus24DbuMastering => "+24 dBu 母带级",
            Self::DigitalZeroDbfs => "0 dBFS 数字直通",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwarePortEndpoint {
    pub device_id: String,
    pub port_index: u16,
    pub port_name: String,
    pub kind: PhysicalPortKind,
    pub nominal_level: NominalOperatingLevel,
    pub fixed_converter_latency_samples: u32,
}

impl HardwarePortEndpoint {
    pub fn validate(&self, insert_id: &str, role_zh: &str) -> CalResult<()> {
        if self.device_id.trim().is_empty() || self.port_name.trim().is_empty() {
            return Err(HardwareInsertCalError::InvalidPortPair(
                insert_id.to_string(),
                format!("{}端口设备标识或名称不能为空", role_zh),
            ));
        }
        if self.kind.is_digital() != (self.nominal_level == NominalOperatingLevel::DigitalZeroDbfs)
        {
            return Err(HardwareInsertCalError::InvalidPortPair(
                insert_id.to_string(),
                format!(
                    "{}端口「{}」与标称电平「{}」不兼容",
                    role_zh,
                    self.kind.label_zh(),
                    self.nominal_level.label_zh()
                ),
            ));
        }
        Ok(())
    }

    pub fn unique_key(&self) -> (String, u16) {
        (self.device_id.clone(), self.port_index)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareInsertPortPair {
    pub insert_id: String,
    pub display_name: String,
    pub topology: ChannelTopology,
    pub send_ports: Vec<HardwarePortEndpoint>,
    pub return_ports: Vec<HardwarePortEndpoint>,
    pub nominal_headroom_db: f64,
    pub hardware_bypass_supported: bool,
}

impl HardwareInsertPortPair {
    pub fn validate(&self) -> CalResult<()> {
        if self.insert_id.trim().is_empty() || self.display_name.trim().is_empty() {
            return Err(HardwareInsertCalError::InvalidPortPair(
                self.insert_id.clone(),
                "硬件插入标识与显示名称不能为空".to_string(),
            ));
        }
        let ch = self.topology.channel_count();
        if self.send_ports.len() != ch || self.return_ports.len() != ch {
            return Err(HardwareInsertCalError::InvalidPortPair(
                self.insert_id.clone(),
                format!(
                    "拓扑「{}」要求收发各 {} 路端口",
                    self.topology.label_zh(),
                    ch
                ),
            ));
        }
        if !self.nominal_headroom_db.is_finite()
            || !(0.0..=30.0).contains(&self.nominal_headroom_db)
        {
            return Err(HardwareInsertCalError::InvalidPortPair(
                self.insert_id.clone(),
                "标称动态余量须位于 0.0 至 30.0 dB".to_string(),
            ));
        }
        let mut seen_send = BTreeSet::new();
        let mut seen_ret = BTreeSet::new();
        for idx in 0..ch {
            let s = &self.send_ports[idx];
            let r = &self.return_ports[idx];
            s.validate(&self.insert_id, "发送")?;
            r.validate(&self.insert_id, "返回")?;
            if !seen_send.insert(s.unique_key()) || !seen_ret.insert(r.unique_key()) {
                return Err(HardwareInsertCalError::InvalidPortPair(
                    self.insert_id.clone(),
                    "发送或返回端口存在重复绑定".to_string(),
                ));
            }
            if s.kind.is_digital() != r.kind.is_digital() {
                return Err(HardwareInsertCalError::InvalidPortPair(
                    self.insert_id.clone(),
                    format!("通道 #{} 发送与返回模拟/数字域混配", idx),
                ));
            }
        }
        Ok(())
    }

    pub fn channel_count(&self) -> usize {
        self.topology.channel_count()
    }

    pub fn nominal_converter_roundtrip_samples(&self) -> u32 {
        self.send_ports
            .iter()
            .zip(self.return_ports.iter())
            .map(|(s, r)| {
                s.fixed_converter_latency_samples
                    .saturating_add(r.fixed_converter_latency_samples)
            })
            .max()
            .map_or(0, |v| v)
    }

    pub fn pair_fingerprint(&self) -> u64 {
        let mut h = fnv1a_str(FNV1A_OFFSET_BASIS, &self.insert_id);
        h = fnv1a_str(h, &self.display_name);
        h = fnv1a_bytes(
            h,
            &[
                self.topology as u8,
                u8::from(self.hardware_bypass_supported),
            ],
        );
        h = fnv1a_f64(h, self.nominal_headroom_db);
        for ep in self.send_ports.iter().chain(self.return_ports.iter()) {
            h = fnv1a_str(h, &ep.device_id);
            h = fnv1a_bytes(h, &ep.port_index.to_le_bytes());
            h = fnv1a_bytes(h, &[ep.kind as u8, ep.nominal_level as u8]);
            h = fnv1a_bytes(h, &ep.fixed_converter_latency_samples.to_le_bytes());
        }
        h
    }
}

#[derive(Debug, Clone, Default)]
pub struct PortRoutingRegistry {
    pairs: BTreeMap<String, HardwareInsertPortPair>,
    send_owners: BTreeMap<(String, u16), String>,
    return_owners: BTreeMap<(String, u16), String>,
}

impl PortRoutingRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, pair: HardwareInsertPortPair) -> CalResult<u64> {
        pair.validate()?;
        if self.pairs.contains_key(&pair.insert_id) {
            return Err(HardwareInsertCalError::InvalidPortPair(
                pair.insert_id,
                "硬件插入标识已存在，禁止重复注册".to_string(),
            ));
        }
        for ep in &pair.send_ports {
            if let Some(owner) = self.send_owners.get(&ep.unique_key()) {
                return Err(HardwareInsertCalError::PortConflict(
                    ep.device_id.clone(),
                    ep.port_index,
                    owner.clone(),
                ));
            }
        }
        for ep in &pair.return_ports {
            if let Some(owner) = self.return_owners.get(&ep.unique_key()) {
                return Err(HardwareInsertCalError::PortConflict(
                    ep.device_id.clone(),
                    ep.port_index,
                    owner.clone(),
                ));
            }
        }
        let fp = pair.pair_fingerprint();
        for ep in &pair.send_ports {
            self.send_owners
                .insert(ep.unique_key(), pair.insert_id.clone());
        }
        for ep in &pair.return_ports {
            self.return_owners
                .insert(ep.unique_key(), pair.insert_id.clone());
        }
        self.pairs.insert(pair.insert_id.clone(), pair);
        Ok(fp)
    }

    pub fn unregister(&mut self, insert_id: &str) -> CalResult<HardwareInsertPortPair> {
        let removed = self
            .pairs
            .remove(insert_id)
            .ok_or_else(|| HardwareInsertCalError::InsertNotFound(insert_id.to_string()))?;
        for ep in &removed.send_ports {
            self.send_owners.remove(&ep.unique_key());
        }
        for ep in &removed.return_ports {
            self.return_owners.remove(&ep.unique_key());
        }
        Ok(removed)
    }

    pub fn get(&self, insert_id: &str) -> Option<&HardwareInsertPortPair> {
        self.pairs.get(insert_id)
    }

    pub fn list_ids(&self) -> Vec<String> {
        self.pairs.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.pairs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProbeSignalKind {
    DiracImpulse,
    BandLimitedSincPulse {
        half_width_samples: usize,
    },
    MaxLengthSequence {
        order: u8,
    },
    LogSineSweep {
        length_samples: usize,
        start_hz: f64,
        end_hz: f64,
    },
}

impl ProbeSignalKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DiracImpulse => "单位狄拉克脉冲",
            Self::BandLimitedSincPulse { .. } => "带限 Sinc 脉冲",
            Self::MaxLengthSequence { .. } => "最大长度伪随机序列（MLS）",
            Self::LogSineSweep { .. } => "对数正弦扫频信号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubSampleInterpolationMode {
    NoneIntegerOnly,
    ParabolicThreePoint,
    CosinePeakFit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProbeConfig {
    pub sample_rate_hz: u32,
    pub kind: ProbeSignalKind,
    pub amplitude_dbfs: f64,
    pub pre_silence_samples: usize,
    pub post_tail_samples: usize,
    pub search_min_samples: usize,
    pub search_max_samples: usize,
    pub repeat_averaging_count: u8,
    pub min_snr_db: f64,
    pub min_correlation_confidence: f64,
    pub clip_threshold_dbfs: f64,
    pub min_return_level_dbfs: f64,
    pub sub_sample_mode: SubSampleInterpolationMode,
}

impl ProbeConfig {
    pub fn default_mls(sample_rate_hz: u32) -> Self {
        Self {
            sample_rate_hz,
            kind: ProbeSignalKind::MaxLengthSequence { order: 8 },
            amplitude_dbfs: -6.0,
            pre_silence_samples: 32,
            post_tail_samples: 256,
            search_min_samples: 0,
            search_max_samples: 4_096,
            repeat_averaging_count: 1,
            min_snr_db: 12.0,
            min_correlation_confidence: 0.65,
            clip_threshold_dbfs: -0.2,
            min_return_level_dbfs: -60.0,
            sub_sample_mode: SubSampleInterpolationMode::ParabolicThreePoint,
        }
    }

    pub fn default_dirac(sample_rate_hz: u32) -> Self {
        Self {
            sample_rate_hz,
            kind: ProbeSignalKind::DiracImpulse,
            amplitude_dbfs: -3.0,
            pre_silence_samples: 32,
            post_tail_samples: 128,
            search_min_samples: 0,
            search_max_samples: 4_096,
            repeat_averaging_count: 1,
            min_snr_db: 15.0,
            min_correlation_confidence: 0.70,
            clip_threshold_dbfs: -0.2,
            min_return_level_dbfs: -60.0,
            sub_sample_mode: SubSampleInterpolationMode::ParabolicThreePoint,
        }
    }

    pub fn validate(&self) -> CalResult<()> {
        validate_sr(self.sample_rate_hz)?;
        if !self.amplitude_dbfs.is_finite()
            || !(MIN_AMPLITUDE_DBFS..=MAX_AMPLITUDE_DBFS).contains(&self.amplitude_dbfs)
        {
            return Err(HardwareInsertCalError::InvalidProbeConfig(
                "探测幅度超出安全范围 [-36.0, -0.5] dBFS".to_string(),
            ));
        }
        if self.search_max_samples < self.search_min_samples
            || self.search_max_samples > MAX_ALLOWED_PDC_SAMPLES as usize
            || self.repeat_averaging_count == 0
            || self.repeat_averaging_count > MAX_PROBE_AVERAGE_COUNT
        {
            return Err(HardwareInsertCalError::InvalidProbeConfig(
                "搜索窗口边界或同步平均次数非法".to_string(),
            ));
        }
        if !self.min_snr_db.is_finite()
            || !(3.0..=96.0).contains(&self.min_snr_db)
            || !self.min_correlation_confidence.is_finite()
            || self.min_correlation_confidence <= 0.1
            || self.min_correlation_confidence > 0.999
            || !self.clip_threshold_dbfs.is_finite()
            || !(-6.0..=0.0).contains(&self.clip_threshold_dbfs)
            || !self.min_return_level_dbfs.is_finite()
            || self.min_return_level_dbfs >= self.clip_threshold_dbfs
            || self.min_return_level_dbfs < -120.0
        {
            return Err(HardwareInsertCalError::InvalidProbeConfig(
                "信噪比、相关置信度或电平门限配置非法".to_string(),
            ));
        }
        match self.kind {
            ProbeSignalKind::DiracImpulse => {}
            ProbeSignalKind::BandLimitedSincPulse { half_width_samples } => {
                if !(4..=256).contains(&half_width_samples) {
                    return Err(HardwareInsertCalError::InvalidProbeConfig(
                        "Sinc 脉冲半宽须位于 4 至 256 采样点".to_string(),
                    ));
                }
            }
            ProbeSignalKind::MaxLengthSequence { order } => {
                if !(MIN_MLS_ORDER..=MAX_MLS_ORDER).contains(&order) {
                    return Err(HardwareInsertCalError::InvalidProbeConfig(
                        "MLS 阶数须位于 5 至 12 之间".to_string(),
                    ));
                }
            }
            ProbeSignalKind::LogSineSweep {
                length_samples,
                start_hz,
                end_hz,
            } => {
                let nyq = f64::from(self.sample_rate_hz) * 0.5;
                if !(64..=65_536).contains(&length_samples)
                    || !start_hz.is_finite()
                    || !end_hz.is_finite()
                    || start_hz < 10.0
                    || end_hz <= start_hz
                    || end_hz >= nyq
                {
                    return Err(HardwareInsertCalError::InvalidProbeConfig(
                        "对数扫频长度或起止频率非法".to_string(),
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn probe_core_length(&self) -> usize {
        match self.kind {
            ProbeSignalKind::DiracImpulse => 1,
            ProbeSignalKind::BandLimitedSincPulse { half_width_samples } => {
                half_width_samples * 2 + 1
            }
            ProbeSignalKind::MaxLengthSequence { order } => {
                if order == 0 || order > 20 {
                    0
                } else {
                    (1_usize << usize::from(order)) - 1
                }
            }
            ProbeSignalKind::LogSineSweep { length_samples, .. } => length_samples,
        }
    }

    pub fn total_stimulus_length(&self) -> usize {
        self.pre_silence_samples
            .saturating_add(self.probe_core_length())
            .saturating_add(self.post_tail_samples)
    }

    pub fn build_stimulus(&self) -> CalResult<ProbeStimulus> {
        self.validate()?;
        let amp = dbfs_to_linear(self.amplitude_dbfs);
        let core_len = self.probe_core_length();
        let mut samples = vec![0.0_f64; self.total_stimulus_length()];
        let offset = self.pre_silence_samples;
        let peak_reference_index = match self.kind {
            ProbeSignalKind::DiracImpulse => {
                samples[offset] = amp;
                offset
            }
            ProbeSignalKind::BandLimitedSincPulse { half_width_samples } => {
                let wf = half_width_samples as f64;
                for i in 0..core_len {
                    let x = (i as f64) - wf;
                    let sinc = if x.abs() < 1.0e-12 {
                        1.0
                    } else {
                        let arg = core::f64::consts::PI * 0.85 * x;
                        arg.sin() / arg
                    };
                    let win = 0.5 * (1.0 + (core::f64::consts::PI * x / wf).cos());
                    samples[offset + i] = amp * sinc * win;
                }
                offset + half_width_samples
            }
            ProbeSignalKind::MaxLengthSequence { order } => {
                let taps = mls_primitive_taps(order);
                let mask = (1_u32 << u32::from(order)) - 1;
                let mut lfsr = mask;
                for i in 0..core_len {
                    samples[offset + i] = if (lfsr & 1) == 1 { amp } else { -amp };
                    let fb = taps
                        .iter()
                        .fold(0_u32, |acc, t| acc ^ ((lfsr >> u32::from(*t)) & 1));
                    lfsr = ((lfsr >> 1) | (fb << u32::from(order - 1))) & mask;
                }
                offset
            }
            ProbeSignalKind::LogSineSweep {
                length_samples,
                start_hz,
                end_hz,
            } => {
                let sr = f64::from(self.sample_rate_hz);
                let dur = (length_samples as f64) / sr;
                let ln_r = (end_hz / start_hz).ln();
                let k = 2.0 * core::f64::consts::PI * start_hz * dur / ln_r;
                let fade = (length_samples / 16).clamp(4, 64);
                for i in 0..length_samples {
                    let phase = k * (((i as f64) / sr * ln_r / dur).exp() - 1.0);
                    let env = if i < fade {
                        0.5 * (1.0 - (core::f64::consts::PI * (i as f64) / (fade as f64)).cos())
                    } else if i + fade >= length_samples {
                        let rem = length_samples.saturating_sub(1 + i) as f64;
                        0.5 * (1.0 - (core::f64::consts::PI * rem / (fade as f64)).cos())
                    } else {
                        1.0
                    };
                    samples[offset + i] = amp * env * phase.sin();
                }
                offset
            }
        };
        let mut energy = 0.0_f64;
        let mut peak = 0.0_f64;
        let mut hash = FNV1A_OFFSET_BASIS;
        for s in &samples {
            energy += s * s;
            peak = peak.max(s.abs());
            hash = fnv1a_f64(hash, *s);
        }
        let rms = if core_len > 0 {
            (energy / (core_len as f64)).sqrt()
        } else {
            0.0
        };
        Ok(ProbeStimulus {
            samples,
            core_start_index: offset,
            core_length: core_len,
            peak_reference_index,
            rms_dbfs: linear_to_dbfs(rms),
            peak_dbfs: linear_to_dbfs(peak),
            energy,
            stimulus_hash: hash,
        })
    }
}

fn mls_primitive_taps(order: u8) -> &'static [u8] {
    match order {
        5 | 11 => &[0, 2],
        6 | 7 => &[0, 1],
        9 => &[0, 4],
        10 => &[0, 3],
        12 => &[0, 1, 4, 6],
        _ => &[0, 2, 3, 4],
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProbeStimulus {
    pub samples: Vec<f64>,
    pub core_start_index: usize,
    pub core_length: usize,
    pub peak_reference_index: usize,
    pub rms_dbfs: f64,
    pub peak_dbfs: f64,
    pub energy: f64,
    pub stimulus_hash: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelCorrelationResult {
    pub channel_index: usize,
    pub integer_lag_samples: usize,
    pub fractional_offset_samples: f64,
    pub total_roundtrip_samples: f64,
    pub roundtrip_ms: f64,
    pub signed_peak_correlation: f64,
    pub abs_peak_correlation: f64,
    pub opposite_sign_peak_correlation: f64,
    pub sidelobe_peak_ratio: f64,
    pub estimated_snr_db: f64,
    pub return_peak_dbfs: f64,
    pub return_rms_dbfs: f64,
    pub clipped_sample_count: usize,
    pub dc_offset: f64,
}

pub struct CrossCorrelationAnalyzer;

impl CrossCorrelationAnalyzer {
    pub fn average_captures(captures: &[Vec<f64>]) -> CalResult<Vec<f64>> {
        if captures.is_empty() || captures[0].is_empty() {
            return Err(HardwareInsertCalError::SignalLengthMismatch(1, 0));
        }
        let len = captures[0].len();
        let mut out = vec![0.0_f64; len];
        let inv_n = 1.0 / (captures.len() as f64);
        for (c_idx, cap) in captures.iter().enumerate() {
            if cap.len() != len {
                return Err(HardwareInsertCalError::SignalLengthMismatch(len, cap.len()));
            }
            for (s_idx, val) in cap.iter().enumerate() {
                if !val.is_finite() {
                    return Err(HardwareInsertCalError::SignalContainsNonFinite(
                        c_idx, s_idx,
                    ));
                }
                out[s_idx] += *val * inv_n;
            }
        }
        Ok(out)
    }

    pub fn analyze_channel(
        channel_index: usize,
        config: &ProbeConfig,
        stimulus: &ProbeStimulus,
        captured: &[f64],
    ) -> CalResult<ChannelCorrelationResult> {
        config.validate()?;
        let core_start = stimulus.core_start_index;
        let core_len = stimulus.core_length;
        if core_len == 0 || core_start + core_len > stimulus.samples.len() {
            return Err(HardwareInsertCalError::InvalidProbeConfig(
                "探测激励波形核心区间无效".to_string(),
            ));
        }
        let min_req = core_start
            .saturating_add(core_len)
            .saturating_add(config.search_min_samples);
        if captured.len() < min_req {
            return Err(HardwareInsertCalError::SignalLengthMismatch(
                min_req,
                captured.len(),
            ));
        }

        let clip_lin = dbfs_to_linear(config.clip_threshold_dbfs);
        let (mut dc_sum, mut peak_abs, mut clipped) = (0.0_f64, 0.0_f64, 0_usize);
        for (idx, sample) in captured.iter().enumerate() {
            if !sample.is_finite() {
                return Err(HardwareInsertCalError::SignalContainsNonFinite(
                    channel_index,
                    idx,
                ));
            }
            dc_sum += *sample;
            let mag = sample.abs();
            peak_abs = peak_abs.max(mag);
            if mag >= clip_lin {
                clipped += 1;
            }
        }
        let dc_offset = dc_sum / (captured.len() as f64);
        let peak_dbfs = linear_to_dbfs(peak_abs);
        if clipped > 0 {
            return Err(HardwareInsertCalError::ReturnSignalClipped(
                channel_index,
                clipped,
                peak_dbfs,
            ));
        }
        if peak_dbfs < config.min_return_level_dbfs {
            return Err(HardwareInsertCalError::ReturnSignalTooWeak(
                channel_index,
                peak_dbfs,
                config.min_return_level_dbfs,
            ));
        }

        let ref_slice = &stimulus.samples[core_start..core_start + core_len];
        let ref_mean = if core_len > 1 {
            ref_slice.iter().copied().sum::<f64>() / (core_len as f64)
        } else {
            0.0
        };
        let ref_centered: Vec<f64> = ref_slice.iter().map(|v| *v - ref_mean).collect();
        let ref_energy: f64 = ref_centered.iter().map(|c| c * c).sum();
        if ref_energy <= EPSILON_ENERGY {
            return Err(HardwareInsertCalError::InvalidProbeConfig(
                "探测激励信号有效能量为零".to_string(),
            ));
        }

        let max_avail = captured.len().saturating_sub(core_start + core_len);
        let eff_max = config.search_max_samples.min(max_avail);
        let cleaned: Vec<f64> = captured
            .iter()
            .map(|s| if core_len > 1 { *s - dc_offset } else { *s })
            .collect();

        let lag_count = eff_max - config.search_min_samples + 1;
        let mut corr_vals = Vec::with_capacity(lag_count);
        let (mut best_idx, mut best_abs, mut best_signed) = (0_usize, -1.0_f64, 0.0_f64);
        let (mut max_pos, mut min_neg) = (0.0_f64, 0.0_f64);

        for oi in 0..lag_count {
            let lag = config.search_min_samples + oi;
            let win = &cleaned[core_start + lag..core_start + lag + core_len];
            let (mut dot, mut win_e) = (0.0_f64, 0.0_f64);
            for (r, y) in ref_centered.iter().zip(win.iter()) {
                dot += r * y;
                win_e += y * y;
            }
            let corr = if win_e <= EPSILON_ENERGY {
                0.0
            } else {
                (dot / (ref_energy * win_e).sqrt()).clamp(-1.0, 1.0)
            };
            max_pos = max_pos.max(corr);
            min_neg = min_neg.min(corr);
            if corr.abs() > best_abs {
                best_abs = corr.abs();
                best_signed = corr;
                best_idx = oi;
            }
            corr_vals.push(corr);
        }

        if best_abs < config.min_correlation_confidence {
            return Err(HardwareInsertCalError::CorrelationConfidenceTooLow(
                channel_index,
                best_abs,
                config.min_correlation_confidence,
            ));
        }

        let (mut max_side, mut noise_sq, mut noise_cnt) = (0.0_f64, 0.0_f64, 0_usize);
        for (i, val) in corr_vals.iter().enumerate() {
            if i.abs_diff(best_idx) > SIDELOBE_GUARD_RADIUS {
                let a = val.abs();
                max_side = max_side.max(a);
                noise_sq += a * a;
                noise_cnt += 1;
            }
        }
        let sidelobe_peak_ratio = if best_abs > EPSILON_ENERGY {
            max_side / best_abs
        } else {
            1.0
        };
        let estimated_snr_db = if noise_cnt > 0 {
            let rms = (noise_sq / (noise_cnt as f64)).sqrt();
            if rms <= 1.0e-9 {
                96.0
            } else {
                (20.0 * (best_abs / rms).log10()).clamp(-20.0, 96.0)
            }
        } else {
            60.0
        };
        if estimated_snr_db < config.min_snr_db {
            return Err(HardwareInsertCalError::SnrTooLow(
                channel_index,
                estimated_snr_db,
                config.min_snr_db,
            ));
        }

        let best_lag = config.search_min_samples + best_idx;
        let frac = compute_sub_sample_offset(config.sub_sample_mode, &corr_vals, best_idx);
        let total_rt = (best_lag as f64 + frac).max(0.0);
        let aligned = &cleaned[core_start + best_lag..core_start + best_lag + core_len];
        let ret_rms_dbfs =
            linear_to_dbfs((aligned.iter().map(|v| v * v).sum::<f64>() / (core_len as f64)).sqrt());
        let opp_peak = if best_signed >= 0.0 {
            min_neg.abs()
        } else {
            max_pos.abs()
        };

        Ok(ChannelCorrelationResult {
            channel_index,
            integer_lag_samples: best_lag,
            fractional_offset_samples: frac,
            total_roundtrip_samples: total_rt,
            roundtrip_ms: samples_to_ms(total_rt, config.sample_rate_hz),
            signed_peak_correlation: best_signed,
            abs_peak_correlation: best_abs,
            opposite_sign_peak_correlation: opp_peak,
            sidelobe_peak_ratio,
            estimated_snr_db,
            return_peak_dbfs: peak_dbfs,
            return_rms_dbfs: ret_rms_dbfs,
            clipped_sample_count: clipped,
            dc_offset,
        })
    }
}

fn compute_sub_sample_offset(
    mode: SubSampleInterpolationMode,
    corr_values: &[f64],
    peak_idx: usize,
) -> f64 {
    if mode == SubSampleInterpolationMode::NoneIntegerOnly
        || peak_idx == 0
        || peak_idx + 1 >= corr_values.len()
    {
        return 0.0;
    }
    let y_m1 = corr_values[peak_idx - 1].abs();
    let y_0 = corr_values[peak_idx].abs();
    let y_p1 = corr_values[peak_idx + 1].abs();
    match mode {
        SubSampleInterpolationMode::NoneIntegerOnly => 0.0,
        SubSampleInterpolationMode::ParabolicThreePoint => {
            let denom = y_m1 - 2.0 * y_0 + y_p1;
            if denom.abs() <= 1.0e-12 {
                0.0
            } else {
                (0.5 * (y_m1 - y_p1) / denom).clamp(-0.5, 0.5)
            }
        }
        SubSampleInterpolationMode::CosinePeakFit => {
            let ratio = ((y_m1 + y_p1) / (2.0 * y_0.max(1.0e-12))).clamp(-1.0, 1.0);
            let omega = ratio.acos();
            let den = 2.0 * y_0 * omega.sin();
            if omega.abs() <= 1.0e-9 || den.abs() <= 1.0e-12 {
                0.0
            } else {
                (((y_p1 - y_m1) / den).atan() / omega).clamp(-0.5, 0.5)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolarityVerdict {
    NormalInPhase,
    Inverted180Deg,
    AmbiguousLowConfidence,
}

impl PolarityVerdict {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NormalInPhase => "同相正常（0°）",
            Self::Inverted180Deg => "极性反转（180°）",
            Self::AmbiguousLowConfidence => "相位置信度不足",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPhaseReport {
    pub channel_index: usize,
    pub verdict: PolarityVerdict,
    pub signed_correlation: f64,
    pub polarity_margin: f64,
    pub recommended_invert_switch: bool,
    pub estimated_phase_shift_deg: f64,
    pub note_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StereoPhaseCoherenceReport {
    pub inter_channel_skew_samples: f64,
    pub inter_channel_skew_us: f64,
    pub polarity_matched: bool,
    pub inter_channel_correlation: f64,
    pub within_skew_tolerance: bool,
    pub diagnostic_zh: String,
}

pub struct PhaseDetector;

impl PhaseDetector {
    pub fn evaluate_channel(
        corr: &ChannelCorrelationResult,
        min_polarity_margin: f64,
    ) -> ChannelPhaseReport {
        let margin = if corr.opposite_sign_peak_correlation <= 1.0e-9 {
            100.0
        } else {
            corr.abs_peak_correlation / corr.opposite_sign_peak_correlation
        };
        let verdict = if margin < min_polarity_margin {
            PolarityVerdict::AmbiguousLowConfidence
        } else if corr.signed_peak_correlation >= 0.0 {
            PolarityVerdict::NormalInPhase
        } else {
            PolarityVerdict::Inverted180Deg
        };
        let note_zh = match verdict {
            PolarityVerdict::NormalInPhase => format!(
                "通道 #{} 同相正常（相关 {:+.4}，峰比 {:.2}）",
                corr.channel_index, corr.signed_peak_correlation, margin
            ),
            PolarityVerdict::Inverted180Deg => format!(
                "通道 #{} 检测到 180° 极性反转（相关 {:+.4}，建议开启返回反相）",
                corr.channel_index, corr.signed_peak_correlation
            ),
            PolarityVerdict::AmbiguousLowConfidence => format!(
                "通道 #{} 正反峰比 {:.2} 低于门限 {:.2}，请排查外部全通相移",
                corr.channel_index, margin, min_polarity_margin
            ),
        };
        ChannelPhaseReport {
            channel_index: corr.channel_index,
            verdict,
            signed_correlation: corr.signed_peak_correlation,
            polarity_margin: margin,
            recommended_invert_switch: verdict == PolarityVerdict::Inverted180Deg,
            estimated_phase_shift_deg: match verdict {
                PolarityVerdict::NormalInPhase => 0.0,
                PolarityVerdict::Inverted180Deg => 180.0,
                PolarityVerdict::AmbiguousLowConfidence => 90.0,
            },
            note_zh,
        }
    }

    pub fn evaluate_stereo_coherence(
        left_corr: &ChannelCorrelationResult,
        right_corr: &ChannelCorrelationResult,
        left_phase: &ChannelPhaseReport,
        right_phase: &ChannelPhaseReport,
        left_cap: &[f64],
        right_cap: &[f64],
        sample_rate_hz: u32,
        max_skew_samples: f64,
    ) -> StereoPhaseCoherenceReport {
        let skew = (left_corr.total_roundtrip_samples - right_corr.total_roundtrip_samples).abs();
        let skew_us = samples_to_us(skew, sample_rate_hz);
        let polarity_matched = left_phase.verdict == right_phase.verdict
            && left_phase.verdict != PolarityVerdict::AmbiguousLowConfidence;
        let within_tol = skew <= max_skew_samples;
        let n = left_cap.len().min(right_cap.len());
        let (mut dot, mut el, mut er) = (0.0_f64, 0.0_f64, 0.0_f64);
        for i in 0..n {
            let l = left_cap[i] - left_corr.dc_offset;
            let r = right_cap[i] - right_corr.dc_offset;
            dot += l * r;
            el += l * l;
            er += r * r;
        }
        let inter_corr = if el <= EPSILON_ENERGY || er <= EPSILON_ENERGY {
            0.0
        } else {
            (dot / (el * er).sqrt()).clamp(-1.0, 1.0)
        };
        let diagnostic_zh = if !polarity_matched {
            format!(
                "立体声左右极性不匹配（左：{}，右：{}）",
                left_phase.verdict.label_zh(),
                right_phase.verdict.label_zh()
            )
        } else if !within_tol {
            format!(
                "立体声左右延迟偏差 {:.3} 采样点超限（上限 {:.3}）",
                skew, max_skew_samples
            )
        } else {
            format!(
                "立体声相位一致通过：偏差 {:.3} 采样点（{:.1} 微秒），相关 {:+.4}",
                skew, skew_us, inter_corr
            )
        };
        StereoPhaseCoherenceReport {
            inter_channel_skew_samples: skew,
            inter_channel_skew_us: skew_us,
            polarity_matched,
            inter_channel_correlation: inter_corr,
            within_skew_tolerance: within_tol,
            diagnostic_zh,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainStagingPolicy {
    pub unity_tolerance_db: f64,
    pub max_auto_trim_db: f64,
    pub headroom_warning_dbfs: f64,
    pub noise_floor_warning_dbfs: f64,
    pub max_channel_imbalance_db: f64,
    pub link_stereo_trim: bool,
}

impl Default for GainStagingPolicy {
    fn default() -> Self {
        Self {
            unity_tolerance_db: 0.25,
            max_auto_trim_db: 18.0,
            headroom_warning_dbfs: -3.0,
            noise_floor_warning_dbfs: -48.0,
            max_channel_imbalance_db: 1.5,
            link_stereo_trim: true,
        }
    }
}

impl GainStagingPolicy {
    pub fn validate(&self) -> CalResult<()> {
        if !self.unity_tolerance_db.is_finite()
            || self.unity_tolerance_db <= 0.0
            || self.unity_tolerance_db > 6.0
            || !self.max_auto_trim_db.is_finite()
            || self.max_auto_trim_db <= 0.0
            || self.max_auto_trim_db > MAX_SAFE_TRIM_DB
            || !self.headroom_warning_dbfs.is_finite()
            || !(-24.0..=0.0).contains(&self.headroom_warning_dbfs)
            || !self.noise_floor_warning_dbfs.is_finite()
            || self.noise_floor_warning_dbfs >= self.headroom_warning_dbfs
            || self.noise_floor_warning_dbfs < -110.0
            || !self.max_channel_imbalance_db.is_finite()
            || self.max_channel_imbalance_db <= 0.0
            || self.max_channel_imbalance_db > 12.0
        {
            return Err(HardwareInsertCalError::InvalidPolicyParameter(
                "增益级匹配策略参数超出合法区间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GainStagingStatus {
    UnityMatched,
    TrimRequired,
    HeadroomRisk,
    NoiseFloorRisk,
    OutOfSafeRange,
}

impl GainStagingStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UnityMatched => "单位增益匹配良好",
            Self::TrimRequired => "需自动微调返回增益",
            Self::HeadroomRisk => "返回动态余量偏紧预警",
            Self::NoiseFloorRisk => "返回电平偏低存在底噪风险",
            Self::OutOfSafeRange => "增益偏差超出安全范围",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelGainReport {
    pub channel_index: usize,
    pub send_rms_dbfs: f64,
    pub return_rms_dbfs: f64,
    pub measured_loop_gain_db: f64,
    pub recommended_return_trim_db: f64,
    pub recommended_linear_multiplier: f64,
    pub headroom_margin_db: f64,
    pub status: GainStagingStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainStagingEvaluation {
    pub channels: Vec<ChannelGainReport>,
    pub stereo_imbalance_db: f64,
    pub imbalance_exceeded: bool,
    pub linked_trim_db: Option<f64>,
    pub overall_status: GainStagingStatus,
    pub advice_zh: String,
}

pub struct GainStagingAnalyzer;

impl GainStagingAnalyzer {
    pub fn evaluate(
        stimulus: &ProbeStimulus,
        correlations: &[ChannelCorrelationResult],
        topology: ChannelTopology,
        policy: &GainStagingPolicy,
    ) -> CalResult<GainStagingEvaluation> {
        policy.validate()?;
        let mut reports = Vec::with_capacity(correlations.len());
        let mut worst = GainStagingStatus::UnityMatched;
        for corr in correlations {
            let gain_db = corr.return_rms_dbfs - stimulus.rms_dbfs;
            let raw_trim = -gain_db;
            if raw_trim.abs() > policy.max_auto_trim_db {
                return Err(HardwareInsertCalError::GainMismatchOutOfRange(
                    corr.channel_index,
                    gain_db,
                    policy.max_auto_trim_db,
                ));
            }
            let status = if corr.return_peak_dbfs > policy.headroom_warning_dbfs {
                GainStagingStatus::HeadroomRisk
            } else if corr.return_rms_dbfs < policy.noise_floor_warning_dbfs {
                GainStagingStatus::NoiseFloorRisk
            } else if gain_db.abs() <= policy.unity_tolerance_db {
                GainStagingStatus::UnityMatched
            } else {
                GainStagingStatus::TrimRequired
            };
            worst = worst.max(status);
            let trim = if gain_db.abs() <= policy.unity_tolerance_db {
                0.0
            } else {
                raw_trim
            };
            reports.push(ChannelGainReport {
                channel_index: corr.channel_index,
                send_rms_dbfs: stimulus.rms_dbfs,
                return_rms_dbfs: corr.return_rms_dbfs,
                measured_loop_gain_db: gain_db,
                recommended_return_trim_db: trim,
                recommended_linear_multiplier: dbfs_to_linear(trim),
                headroom_margin_db: -corr.return_peak_dbfs,
                status,
            });
        }
        let imbalance = if reports.len() >= 2 {
            (reports[0].measured_loop_gain_db - reports[1].measured_loop_gain_db).abs()
        } else {
            0.0
        };
        let imbalance_exceeded =
            topology.is_stereo_pair() && imbalance > policy.max_channel_imbalance_db;
        let linked_trim_db =
            if topology.is_stereo_pair() && policy.link_stereo_trim && reports.len() >= 2 {
                Some(
                    0.5 * (reports[0].recommended_return_trim_db
                        + reports[1].recommended_return_trim_db),
                )
            } else {
                None
            };
        let advice_zh = if imbalance_exceeded {
            format!(
                "立体声左右增益不平衡 {:.2} dB（上限 {:.2} dB），建议先微调外部硬件输出",
                imbalance, policy.max_channel_imbalance_db
            )
        } else {
            worst.label_zh().to_string()
        };
        Ok(GainStagingEvaluation {
            channels: reports,
            stereo_imbalance_db: imbalance,
            imbalance_exceeded,
            linked_trim_db,
            overall_status: worst,
            advice_zh,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdcRoundingMode {
    NearestSample,
    FloorConservative,
    CeilGuard,
    SubSampleWithAllpassResidual,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FractionalDelayAllpassSpec {
    pub fractional_delay_samples: f64,
    pub thiran_a1_coefficient: f64,
    pub stable: bool,
    pub phase_error_deg_at_1khz: f64,
}

impl FractionalDelayAllpassSpec {
    pub fn from_residual(residual_samples: f64, sample_rate_hz: u32) -> Self {
        let d = residual_samples.clamp(0.0, 0.999);
        let a1 = (1.0 - d) / (1.0 + d);
        let omega = 2.0 * core::f64::consts::PI * 1000.0 / f64::from(sample_rate_hz.max(1));
        let actual_phase = (-omega.sin()).atan2(a1 + omega.cos())
            - (-a1 * omega.sin()).atan2(1.0 + a1 * omega.cos());
        let phase_error_deg = ((actual_phase + d * omega) * 180.0 / core::f64::consts::PI).abs();
        Self {
            fractional_delay_samples: d,
            thiran_a1_coefficient: a1,
            stable: a1.abs() < 1.0,
            phase_error_deg_at_1khz: phase_error_deg,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdcWritePolicy {
    pub rounding_mode: PdcRoundingMode,
    pub driver_reported_roundtrip_samples: u32,
    pub subtract_driver_reported_latency: bool,
    pub max_pdc_samples: u32,
    pub safety_guard_samples: u32,
    pub clamp_negative_delta_to_zero: bool,
    pub auto_apply_polarity_invert: bool,
    pub auto_apply_return_trim: bool,
    pub require_stereo_coherence_pass: bool,
    pub min_polarity_margin: f64,
    pub max_stereo_skew_samples: f64,
}

impl Default for PdcWritePolicy {
    fn default() -> Self {
        Self {
            rounding_mode: PdcRoundingMode::NearestSample,
            driver_reported_roundtrip_samples: 0,
            subtract_driver_reported_latency: false,
            max_pdc_samples: 48_000,
            safety_guard_samples: 0,
            clamp_negative_delta_to_zero: true,
            auto_apply_polarity_invert: true,
            auto_apply_return_trim: true,
            require_stereo_coherence_pass: true,
            min_polarity_margin: 1.5,
            max_stereo_skew_samples: 2.0,
        }
    }
}

impl PdcWritePolicy {
    pub fn validate(&self) -> CalResult<()> {
        if self.max_pdc_samples == 0
            || self.max_pdc_samples > MAX_ALLOWED_PDC_SAMPLES
            || self.safety_guard_samples > 1_024
            || !self.min_polarity_margin.is_finite()
            || self.min_polarity_margin < 1.05
            || !self.max_stereo_skew_samples.is_finite()
            || self.max_stereo_skew_samples < 0.0
        {
            return Err(HardwareInsertCalError::InvalidPolicyParameter(
                "PDC 写入策略参数非法".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdcCompensationEntry {
    pub insert_id: String,
    pub sample_rate_hz: u32,
    pub measured_roundtrip_samples: f64,
    pub driver_reported_samples: u32,
    pub net_additional_hardware_samples: i64,
    pub committed_pdc_samples: u32,
    pub residual_fractional_samples: f64,
    pub allpass_spec: Option<FractionalDelayAllpassSpec>,
    pub apply_polarity_invert: Vec<bool>,
    pub return_trim_db: Vec<f64>,
    pub revision: u64,
    pub profile_fingerprint: u64,
}

impl PdcCompensationEntry {
    pub fn compute_fingerprint(&self) -> u64 {
        let mut h = fnv1a_str(FNV1A_OFFSET_BASIS, &self.insert_id);
        h = fnv1a_bytes(h, &self.sample_rate_hz.to_le_bytes());
        h = fnv1a_f64(h, self.measured_roundtrip_samples);
        h = fnv1a_bytes(h, &self.driver_reported_samples.to_le_bytes());
        h = fnv1a_bytes(h, &self.net_additional_hardware_samples.to_le_bytes());
        h = fnv1a_bytes(h, &self.committed_pdc_samples.to_le_bytes());
        h = fnv1a_f64(h, self.residual_fractional_samples);
        for flag in &self.apply_polarity_invert {
            h = fnv1a_bytes(h, &[u8::from(*flag)]);
        }
        for trim in &self.return_trim_db {
            h = fnv1a_f64(h, *trim);
        }
        fnv1a_bytes(h, &self.revision.to_le_bytes())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcAuditDelta {
    pub insert_id: String,
    pub previous_pdc_samples: Option<u32>,
    pub new_pdc_samples: u32,
    pub delta_samples: i64,
    pub revision: u64,
    pub requires_audio_graph_rebalance: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, Default)]
pub struct PdcCompensationLedger {
    active: BTreeMap<String, PdcCompensationEntry>,
    history: BTreeMap<String, Vec<PdcCompensationEntry>>,
    audit_log: Vec<PdcAuditDelta>,
}

impl PdcCompensationLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn commit(&mut self, mut entry: PdcCompensationEntry) -> PdcAuditDelta {
        let previous = self.active.get(&entry.insert_id).cloned();
        entry.revision = previous
            .as_ref()
            .map_or(1, |p| p.revision.saturating_add(1));
        entry.profile_fingerprint = entry.compute_fingerprint();
        let prev_pdc = previous.as_ref().map(|p| p.committed_pdc_samples);
        let delta_samples =
            i64::from(entry.committed_pdc_samples) - i64::from(prev_pdc.map_or(0, |v| v));
        if let Some(prev_e) = previous {
            self.history
                .entry(entry.insert_id.clone())
                .or_default()
                .push(prev_e);
        }
        let summary_zh = format!(
            "硬件插入「{}」PDC 写入 {} 采样点（变化 {:+}，v{}）",
            entry.insert_id, entry.committed_pdc_samples, delta_samples, entry.revision
        );
        let delta = PdcAuditDelta {
            insert_id: entry.insert_id.clone(),
            previous_pdc_samples: prev_pdc,
            new_pdc_samples: entry.committed_pdc_samples,
            delta_samples,
            revision: entry.revision,
            requires_audio_graph_rebalance: prev_pdc != Some(entry.committed_pdc_samples),
            summary_zh,
        };
        self.active.insert(entry.insert_id.clone(), entry);
        self.audit_log.push(delta.clone());
        delta
    }

    pub fn rollback(&mut self, insert_id: &str) -> CalResult<PdcAuditDelta> {
        let cur = self.active.get(insert_id).cloned().ok_or_else(|| {
            HardwareInsertCalError::CalibrationProfileNotFound(insert_id.to_string())
        })?;
        let prev = self
            .history
            .get_mut(insert_id)
            .and_then(Vec::pop)
            .ok_or_else(|| HardwareInsertCalError::RollbackUnavailable(insert_id.to_string()))?;
        let delta_samples =
            i64::from(prev.committed_pdc_samples) - i64::from(cur.committed_pdc_samples);
        let delta = PdcAuditDelta {
            insert_id: insert_id.to_string(),
            previous_pdc_samples: Some(cur.committed_pdc_samples),
            new_pdc_samples: prev.committed_pdc_samples,
            delta_samples,
            revision: prev.revision,
            requires_audio_graph_rebalance: delta_samples != 0,
            summary_zh: format!(
                "硬件插入「{}」已回滚至 v{}，PDC 恢复为 {} 采样点",
                insert_id, prev.revision, prev.committed_pdc_samples
            ),
        };
        self.active.insert(insert_id.to_string(), prev);
        self.audit_log.push(delta.clone());
        Ok(delta)
    }

    pub fn invalidate_mismatched_sample_rate(&mut self, new_sr: u32) -> Vec<String> {
        let stale: Vec<String> = self
            .active
            .iter()
            .filter(|(_, e)| e.sample_rate_hz != new_sr)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &stale {
            if let Some(old) = self.active.remove(id) {
                self.history.entry(id.clone()).or_default().push(old);
            }
        }
        stale
    }

    pub fn get(&self, insert_id: &str) -> Option<&PdcCompensationEntry> {
        self.active.get(insert_id)
    }

    pub fn total_pdc_samples(&self) -> u64 {
        self.active
            .values()
            .map(|e| u64::from(e.committed_pdc_samples))
            .sum()
    }

    pub fn max_branch_pdc_samples(&self) -> u32 {
        self.active
            .values()
            .map(|e| e.committed_pdc_samples)
            .max()
            .map_or(0, |v| v)
    }

    pub fn audit_log(&self) -> &[PdcAuditDelta] {
        &self.audit_log
    }

    pub fn ledger_fingerprint(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        for (id, e) in &self.active {
            h = fnv1a_str(h, id);
            h = fnv1a_bytes(h, &e.profile_fingerprint.to_le_bytes());
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitterStabilityVerdict {
    RockSolid,
    AcceptableMinorJitter,
    ClockDriftWarning,
    UnstableAbort,
}

impl JitterStabilityVerdict {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RockSolid => "时钟锁定稳定（零抖动）",
            Self::AcceptableMinorJitter => "轻微亚样本抖动（可接受）",
            Self::ClockDriftWarning => "存在字时钟漂移风险",
            Self::UnstableAbort => "延迟剧烈抖动建议中止写入",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JitterStabilityReport {
    pub run_count: usize,
    pub mean_roundtrip_samples: f64,
    pub median_roundtrip_samples: f64,
    pub min_roundtrip_samples: f64,
    pub max_roundtrip_samples: f64,
    pub peak_to_peak_jitter_samples: f64,
    pub std_dev_samples: f64,
    pub polarity_consistent: bool,
    pub verdict: JitterStabilityVerdict,
    pub summary_zh: String,
}

pub fn evaluate_multi_run_stability(
    latencies: &[f64],
    polarities: &[PolarityVerdict],
) -> CalResult<JitterStabilityReport> {
    if latencies.is_empty() || latencies.len() != polarities.len() {
        return Err(HardwareInsertCalError::SignalLengthMismatch(
            1,
            latencies.len(),
        ));
    }
    for (idx, v) in latencies.iter().enumerate() {
        if !v.is_finite() || *v < 0.0 {
            return Err(HardwareInsertCalError::SignalContainsNonFinite(0, idx));
        }
    }
    let mut sorted = latencies.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    let (min_v, max_v) = (sorted[0], sorted[n - 1]);
    let span = max_v - min_v;
    let mean = sorted.iter().copied().sum::<f64>() / (n as f64);
    let median = if n % 2 == 1 {
        sorted[n / 2]
    } else {
        0.5 * (sorted[n / 2 - 1] + sorted[n / 2])
    };
    let std_dev = (sorted.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / (n as f64)).sqrt();
    let first = polarities[0];
    let polarity_consistent =
        polarities.iter().all(|p| *p == first) && first != PolarityVerdict::AmbiguousLowConfidence;
    let verdict = if !polarity_consistent || span > 2.0 {
        JitterStabilityVerdict::UnstableAbort
    } else if span > 0.5 {
        JitterStabilityVerdict::ClockDriftWarning
    } else if span > 0.05 {
        JitterStabilityVerdict::AcceptableMinorJitter
    } else {
        JitterStabilityVerdict::RockSolid
    };
    Ok(JitterStabilityReport {
        run_count: n,
        mean_roundtrip_samples: mean,
        median_roundtrip_samples: median,
        min_roundtrip_samples: min_v,
        max_roundtrip_samples: max_v,
        peak_to_peak_jitter_samples: span,
        std_dev_samples: std_dev,
        polarity_consistent,
        verdict,
        summary_zh: format!(
            "共 {} 次回环测算：均值 {:.3} 采样点，峰峰抖动 {:.3} 采样点，判定「{}」",
            n,
            mean,
            span,
            verdict.label_zh()
        ),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationPhase {
    Idle,
    StimulusArmed,
    VerifiedReadyToCommit,
    Committed,
    StaleSampleRateChanged,
    Faulted,
}

impl CalibrationPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲未校准",
            Self::StimulusArmed => "探测激励已就绪",
            Self::VerifiedReadyToCommit => "已校验待写入 PDC",
            Self::Committed => "已完成并写入 PDC",
            Self::StaleSampleRateChanged => "采样率变更待重校",
            Self::Faulted => "校准异常需排查",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationReport {
    pub insert_id: String,
    pub sample_rate_hz: u32,
    pub probe_kind: ProbeSignalKind,
    pub channel_correlations: Vec<ChannelCorrelationResult>,
    pub phase_reports: Vec<ChannelPhaseReport>,
    pub stereo_coherence: Option<StereoPhaseCoherenceReport>,
    pub gain_evaluation: GainStagingEvaluation,
    pub proposed_pdc_entry: PdcCompensationEntry,
    pub passed: bool,
    pub warnings_zh: Vec<String>,
    pub report_fingerprint: u64,
}

#[derive(Debug, Clone, Default)]
pub struct HardwareInsertCalibrationEngine {
    registry: PortRoutingRegistry,
    ledger: PdcCompensationLedger,
    phases: BTreeMap<String, CalibrationPhase>,
    pending: BTreeMap<String, CalibrationReport>,
}

impl HardwareInsertCalibrationEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn registry(&self) -> &PortRoutingRegistry {
        &self.registry
    }

    pub fn ledger(&self) -> &PdcCompensationLedger {
        &self.ledger
    }

    pub fn phase_of(&self, insert_id: &str) -> Option<CalibrationPhase> {
        self.phases.get(insert_id).copied()
    }

    pub fn register_insert_pair(&mut self, pair: HardwareInsertPortPair) -> CalResult<u64> {
        let id = pair.insert_id.clone();
        let fp = self.registry.register(pair)?;
        self.phases.insert(id, CalibrationPhase::Idle);
        Ok(fp)
    }

    pub fn unregister_insert_pair(&mut self, insert_id: &str) -> CalResult<HardwareInsertPortPair> {
        let removed = self.registry.unregister(insert_id)?;
        self.phases.remove(insert_id);
        self.pending.remove(insert_id);
        Ok(removed)
    }

    pub fn prepare_probe(
        &mut self,
        insert_id: &str,
        config: &ProbeConfig,
    ) -> CalResult<ProbeStimulus> {
        if self.registry.get(insert_id).is_none() {
            return Err(HardwareInsertCalError::InsertNotFound(
                insert_id.to_string(),
            ));
        }
        let stim = config.build_stimulus()?;
        self.phases
            .insert(insert_id.to_string(), CalibrationPhase::StimulusArmed);
        Ok(stim)
    }

    pub fn analyze_loopback_capture(
        &mut self,
        insert_id: &str,
        config: &ProbeConfig,
        stimulus: &ProbeStimulus,
        captured_channels: &[Vec<f64>],
        gain_policy: &GainStagingPolicy,
        pdc_policy: &PdcWritePolicy,
    ) -> CalResult<CalibrationReport> {
        let pair = self
            .registry
            .get(insert_id)
            .cloned()
            .ok_or_else(|| HardwareInsertCalError::InsertNotFound(insert_id.to_string()))?;
        config.validate()?;
        gain_policy.validate()?;
        pdc_policy.validate()?;

        let req_ch = pair.channel_count();
        if captured_channels.len() != req_ch {
            self.phases
                .insert(insert_id.to_string(), CalibrationPhase::Faulted);
            return Err(HardwareInsertCalError::ChannelCountMismatch(
                req_ch,
                captured_channels.len(),
            ));
        }

        let mut correlations = Vec::with_capacity(req_ch);
        let mut phase_reports = Vec::with_capacity(req_ch);
        let mut warnings_zh = Vec::new();
        for (idx, ch) in captured_channels.iter().enumerate() {
            let corr = match CrossCorrelationAnalyzer::analyze_channel(idx, config, stimulus, ch) {
                Ok(c) => c,
                Err(e) => {
                    self.phases
                        .insert(insert_id.to_string(), CalibrationPhase::Faulted);
                    return Err(e);
                }
            };
            let phase = PhaseDetector::evaluate_channel(&corr, pdc_policy.min_polarity_margin);
            if phase.verdict != PolarityVerdict::NormalInPhase {
                warnings_zh.push(phase.note_zh.clone());
            }
            correlations.push(corr);
            phase_reports.push(phase);
        }

        let stereo_coherence = if req_ch == 2 {
            let coh = PhaseDetector::evaluate_stereo_coherence(
                &correlations[0],
                &correlations[1],
                &phase_reports[0],
                &phase_reports[1],
                &captured_channels[0],
                &captured_channels[1],
                config.sample_rate_hz,
                pdc_policy.max_stereo_skew_samples,
            );
            if pair.topology.is_stereo_pair() && pdc_policy.require_stereo_coherence_pass {
                if !coh.polarity_matched {
                    self.phases
                        .insert(insert_id.to_string(), CalibrationPhase::Faulted);
                    return Err(HardwareInsertCalError::StereoPolarityMismatch(
                        phase_reports[0].verdict,
                        phase_reports[1].verdict,
                    ));
                }
                if !coh.within_skew_tolerance {
                    self.phases
                        .insert(insert_id.to_string(), CalibrationPhase::Faulted);
                    return Err(HardwareInsertCalError::StereoSkewExceeded(
                        coh.inter_channel_skew_samples,
                        pdc_policy.max_stereo_skew_samples,
                    ));
                }
            }
            Some(coh)
        } else {
            None
        };

        let gain_evaluation = match GainStagingAnalyzer::evaluate(
            stimulus,
            &correlations,
            pair.topology,
            gain_policy,
        ) {
            Ok(ev) => ev,
            Err(e) => {
                self.phases
                    .insert(insert_id.to_string(), CalibrationPhase::Faulted);
                return Err(e);
            }
        };
        if gain_evaluation.imbalance_exceeded {
            warnings_zh.push(gain_evaluation.advice_zh.clone());
        }

        let rep_rt = if correlations.len() == 2 {
            0.5 * (correlations[0].total_roundtrip_samples
                + correlations[1].total_roundtrip_samples)
        } else {
            correlations[0].total_roundtrip_samples
        };
        let drv = pdc_policy.driver_reported_roundtrip_samples;
        let eff_lat = if pdc_policy.subtract_driver_reported_latency {
            rep_rt - f64::from(drv)
        } else {
            rep_rt
        };
        let clamped_lat = if eff_lat < 0.0 {
            if pdc_policy.clamp_negative_delta_to_zero {
                warnings_zh.push(format!(
                    "实测延迟 {:.2} 低于驱动上报 {}，已钳位为 0",
                    rep_rt, drv
                ));
                0.0
            } else {
                self.phases
                    .insert(insert_id.to_string(), CalibrationPhase::Faulted);
                return Err(HardwareInsertCalError::InvalidPolicyParameter(
                    "扣除驱动上报后净延迟为负值".to_string(),
                ));
            }
        } else {
            eff_lat
        };

        let (base_pdc, residual) = match pdc_policy.rounding_mode {
            PdcRoundingMode::NearestSample => {
                let r = clamped_lat.round();
                (r as u64, clamped_lat - r)
            }
            PdcRoundingMode::FloorConservative | PdcRoundingMode::SubSampleWithAllpassResidual => {
                let fl = clamped_lat.floor();
                (fl as u64, clamped_lat - fl)
            }
            PdcRoundingMode::CeilGuard => {
                let cl = clamped_lat.ceil();
                (cl as u64, clamped_lat - cl)
            }
        };
        let total_pdc = base_pdc.saturating_add(u64::from(pdc_policy.safety_guard_samples));
        if total_pdc > u64::from(pdc_policy.max_pdc_samples) {
            self.phases
                .insert(insert_id.to_string(), CalibrationPhase::Faulted);
            return Err(HardwareInsertCalError::PdcCompensationOverflow(
                insert_id.to_string(),
                total_pdc,
                pdc_policy.max_pdc_samples,
            ));
        }

        let allpass_spec = if pdc_policy.rounding_mode
            == PdcRoundingMode::SubSampleWithAllpassResidual
            && residual > 1.0e-4
        {
            Some(FractionalDelayAllpassSpec::from_residual(
                residual,
                config.sample_rate_hz,
            ))
        } else {
            None
        };
        let apply_polarity_invert: Vec<bool> = phase_reports
            .iter()
            .map(|p| pdc_policy.auto_apply_polarity_invert && p.recommended_invert_switch)
            .collect();
        let return_trim_db: Vec<f64> = if !pdc_policy.auto_apply_return_trim {
            vec![0.0; req_ch]
        } else if let Some(linked) = gain_evaluation.linked_trim_db {
            vec![linked; req_ch]
        } else {
            gain_evaluation
                .channels
                .iter()
                .map(|c| c.recommended_return_trim_db)
                .collect()
        };

        let mut proposed = PdcCompensationEntry {
            insert_id: insert_id.to_string(),
            sample_rate_hz: config.sample_rate_hz,
            measured_roundtrip_samples: rep_rt,
            driver_reported_samples: drv,
            net_additional_hardware_samples: (rep_rt.round() as i64)
                - i64::from(pair.nominal_converter_roundtrip_samples()),
            committed_pdc_samples: total_pdc as u32,
            residual_fractional_samples: residual,
            allpass_spec,
            apply_polarity_invert,
            return_trim_db,
            revision: 0,
            profile_fingerprint: 0,
        };
        proposed.profile_fingerprint = proposed.compute_fingerprint();

        let mut rh = fnv1a_str(FNV1A_OFFSET_BASIS, insert_id);
        rh = fnv1a_bytes(rh, &config.sample_rate_hz.to_le_bytes());
        rh = fnv1a_bytes(rh, &stimulus.stimulus_hash.to_le_bytes());
        rh = fnv1a_bytes(rh, &proposed.profile_fingerprint.to_le_bytes());

        let report = CalibrationReport {
            insert_id: insert_id.to_string(),
            sample_rate_hz: config.sample_rate_hz,
            probe_kind: config.kind,
            channel_correlations: correlations,
            phase_reports,
            stereo_coherence,
            gain_evaluation,
            proposed_pdc_entry: proposed,
            passed: true,
            warnings_zh,
            report_fingerprint: rh,
        };
        self.phases.insert(
            insert_id.to_string(),
            CalibrationPhase::VerifiedReadyToCommit,
        );
        self.pending.insert(insert_id.to_string(), report.clone());
        Ok(report)
    }

    pub fn commit_calibration_to_pdc(&mut self, insert_id: &str) -> CalResult<PdcAuditDelta> {
        let phase = self
            .phases
            .get(insert_id)
            .copied()
            .ok_or_else(|| HardwareInsertCalError::InsertNotFound(insert_id.to_string()))?;
        if phase != CalibrationPhase::VerifiedReadyToCommit {
            return Err(HardwareInsertCalError::CalibrationSessionNotReady(
                insert_id.to_string(),
                phase,
            ));
        }
        let report = self.pending.remove(insert_id).ok_or_else(|| {
            HardwareInsertCalError::CalibrationSessionNotReady(insert_id.to_string(), phase)
        })?;
        let delta = self.ledger.commit(report.proposed_pdc_entry);
        self.phases
            .insert(insert_id.to_string(), CalibrationPhase::Committed);
        Ok(delta)
    }

    pub fn rollback_pdc(&mut self, insert_id: &str) -> CalResult<PdcAuditDelta> {
        if self.registry.get(insert_id).is_none() {
            return Err(HardwareInsertCalError::InsertNotFound(
                insert_id.to_string(),
            ));
        }
        self.ledger.rollback(insert_id)
    }

    pub fn handle_sample_rate_change(&mut self, new_sr: u32) -> CalResult<Vec<String>> {
        validate_sr(new_sr)?;
        let stale = self.ledger.invalidate_mismatched_sample_rate(new_sr);
        for id in &stale {
            self.phases
                .insert(id.clone(), CalibrationPhase::StaleSampleRateChanged);
            self.pending.remove(id);
        }
        Ok(stale)
    }

    pub fn system_summary_zh(&self) -> String {
        let committed = self
            .phases
            .values()
            .filter(|p| **p == CalibrationPhase::Committed)
            .count();
        let stale = self
            .phases
            .values()
            .filter(|p| **p == CalibrationPhase::StaleSampleRateChanged)
            .count();
        format!(
            "已注册硬件插入 {} 路，已完成 PDC 写入 {} 路，待重校 {} 路，最高分支 PDC {} 采样点",
            self.registry.len(),
            committed,
            stale,
            self.ledger.max_branch_pdc_samples()
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopbackSimulationParams {
    pub delay_samples: f64,
    pub gain_db: f64,
    pub invert_polarity: bool,
    pub dc_offset: f64,
    pub noise_amplitude: f64,
    pub noise_seed: u64,
    pub extra_tail_samples: usize,
}

impl Default for LoopbackSimulationParams {
    fn default() -> Self {
        Self {
            delay_samples: 128.0,
            gain_db: 0.0,
            invert_polarity: false,
            dc_offset: 0.0,
            noise_amplitude: 0.0,
            noise_seed: 0x517c_c1b7_2722_0a95,
            extra_tail_samples: 256,
        }
    }
}

pub fn simulate_hardware_loopback(
    stimulus: &ProbeStimulus,
    params: &LoopbackSimulationParams,
) -> Vec<f64> {
    let delay = params.delay_samples.max(0.0);
    let int_delay = delay.floor() as usize;
    let frac = delay - (int_delay as f64);
    let gain = dbfs_to_linear(params.gain_db) * if params.invert_polarity { -1.0 } else { 1.0 };
    let out_len = stimulus
        .samples
        .len()
        .saturating_add(int_delay)
        .saturating_add(params.extra_tail_samples)
        .saturating_add(8);
    let mut out = vec![0.0_f64; out_len];
    for (n, y) in out.iter_mut().enumerate() {
        let val = if frac.abs() <= 1.0e-9 {
            if n >= int_delay {
                stimulus
                    .samples
                    .get(n - int_delay)
                    .copied()
                    .map_or(0.0, |v| v)
            } else {
                0.0
            }
        } else {
            lagrange4_sample(&stimulus.samples, (n as f64) - delay)
        };
        *y = val * gain + params.dc_offset;
    }
    if params.noise_amplitude > 0.0 {
        let mut rng = params.noise_seed.max(1);
        for y in &mut out {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            *y += (((rng as f64) / (u64::MAX as f64)) * 2.0 - 1.0) * params.noise_amplitude;
        }
    }
    out
}

fn lagrange4_sample(samples: &[f64], pos: f64) -> f64 {
    if pos < -2.0 || pos > (samples.len() as f64) + 2.0 {
        return 0.0;
    }
    let base = pos.floor() as isize;
    let mu = pos - (base as f64);
    let fetch = |idx: isize| -> f64 {
        if idx < 0 || (idx as usize) >= samples.len() {
            0.0
        } else {
            samples[idx as usize]
        }
    };
    let (xm1, x0, x1, x2) = (
        fetch(base - 1),
        fetch(base),
        fetch(base + 1),
        fetch(base + 2),
    );
    let c0 = -mu * (mu - 1.0) * (mu - 2.0) / 6.0;
    let c1 = (mu + 1.0) * (mu - 1.0) * (mu - 2.0) / 2.0;
    let c2 = -(mu + 1.0) * mu * (mu - 2.0) / 2.0;
    let c3 = (mu + 1.0) * mu * (mu - 1.0) / 6.0;
    c0 * xm1 + c1 * x0 + c2 * x1 + c3 * x2
}

#[cfg(test)]
mod tests;
