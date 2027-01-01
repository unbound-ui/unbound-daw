use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DMX_CHANNEL_COUNT: usize = 512;
const ARTNET_HEADER_LEN: usize = 18;
const ARTNET_PACKET_LEN: usize = ARTNET_HEADER_LEN + DMX_CHANNEL_COUNT;
const ARTNET_SIGNATURE: [u8; 8] = *b"Art-Net\0";
const ARTNET_OPCODE_OUTPUT_LO: u8 = 0x00;
const ARTNET_OPCODE_OUTPUT_HI: u8 = 0x50;
const ARTNET_PROTOCOL_VERSION_HI: u8 = 0x00;
const ARTNET_PROTOCOL_VERSION_LO: u8 = 0x0E;
const MIN_FRAME_RATE_HZ: f64 = 1.0;
const MAX_FRAME_RATE_HZ: f64 = 44.0;
const MAX_ARTNET_NET: u8 = 127;
const MAX_ARTNET_SUBNET: u8 = 15;
const MAX_ARTNET_UNIVERSE: u8 = 15;
const MAX_PORT_ADDRESS: u16 = 32_767;
const MAX_BLACKOUT_MS: u64 = 600_000;
const MAX_FADE_MS: u64 = 3_600_000;
const MAX_SCENE_LAYERS: usize = 64;
const MAX_LAYER_PRIORITY: u16 = 10_000;
const MIN_CURVE_EXPONENT: f64 = 0.25;
const MAX_CURVE_EXPONENT: f64 = 8.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum UniverseFadeError {
    InvalidChannelNumber { channel: u16 },
    ChannelRangeOutOfBounds { start: u16, end: u16 },
    OverlappingFinePair { coarse: u16, fine: u16 },
    InvalidUniverseAddress { net: u8, subnet: u8, universe: u8 },
    InvalidPortAddress { address: u16 },
    InvalidFrameRate { hz: f64 },
    InvalidWeight { weight: f64 },
    InvalidDurationMs { duration_ms: u64 },
    InvalidPriority { priority: u16 },
    InvalidLayerId { reason: &'static str },
    LayerLimitExceeded { limit: usize },
    LayerNotFound { layer_id: String },
    InvalidCurveExponent { exponent: f64 },
    PacketLengthInvalid { len: usize },
    PacketHeaderInvalid,
    ChannelBufferLengthMismatch { expected: usize, actual: usize },
    InvalidBlackoutTarget { level: f64 },
}

impl UniverseFadeError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidChannelNumber { channel } => {
                format!("DMX 通道号越界：{channel}，有效范围为 1 至 512")
            }
            Self::ChannelRangeOutOfBounds { start, end } => {
                format!("DMX 通道区间非法：{start} 至 {end}，要求 1 <= 起始 <= 结束 <= 512")
            }
            Self::OverlappingFinePair { coarse, fine } => {
                format!("16 位精细通道对冲突或重叠：粗调通道 {coarse}，微调通道 {fine}")
            }
            Self::InvalidUniverseAddress {
                net,
                subnet,
                universe,
            } => {
                format!(
                    "Art-Net 宇宙地址越界：网络 {net}（0..=127），子网 {subnet}（0..=15），宇宙 {universe}（0..=15）"
                )
            }
            Self::InvalidPortAddress { address } => {
                format!("Art-Net 端口地址越界：{address}，有效范围为 0 至 32767")
            }
            Self::InvalidFrameRate { hz } => {
                format!("DMX 输出帧率非法：{hz} Hz，有效范围为 1.0 至 44.0 Hz")
            }
            Self::InvalidWeight { weight } => {
                format!("场景层权重非法：{weight}，有效范围为 0.0 至 1.0")
            }
            Self::InvalidDurationMs { duration_ms } => {
                format!("淡变时长越界：{duration_ms} 毫秒")
            }
            Self::InvalidPriority { priority } => {
                format!("场景层优先级越界：{priority}，有效范围为 0 至 {MAX_LAYER_PRIORITY}")
            }
            Self::InvalidLayerId { reason } => {
                format!("场景层标识非法：{reason}")
            }
            Self::LayerLimitExceeded { limit } => {
                format!("场景层数量超过上限：最多允许 {limit} 层")
            }
            Self::LayerNotFound { layer_id } => {
                format!("未找到指定的场景层：{layer_id}")
            }
            Self::InvalidCurveExponent { exponent } => {
                format!("淡变曲线指数非法：{exponent}，有效范围为 0.25 至 8.0")
            }
            Self::PacketLengthInvalid { len } => {
                format!("ArtDmx 数据包长度非法：{len} 字节，要求固定为 {ARTNET_PACKET_LEN} 字节")
            }
            Self::PacketHeaderInvalid => {
                "ArtDmx 数据包头部签名、操作码或协议版本校验失败".to_string()
            }
            Self::ChannelBufferLengthMismatch { expected, actual } => {
                format!("DMX 通道缓冲区长度不匹配：期望 {expected} 字节，实际 {actual} 字节")
            }
            Self::InvalidBlackoutTarget { level } => {
                format!("黑场主控目标亮度非法：{level}，有效范围为 0.0 至 1.0")
            }
        }
    }
}

impl fmt::Display for UniverseFadeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for UniverseFadeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MergeMode {
    Htp,
    Ltp,
    Override,
    Multiply,
}

impl MergeMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Htp => "最高值优先（HTP）",
            Self::Ltp => "最新值优先（LTP）",
            Self::Override => "强制覆写",
            Self::Multiply => "乘算缩放",
        }
    }
}

impl fmt::Display for MergeMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FadeCurve {
    Linear,
    SmoothStep,
    EqualPowerSine,
    QuadraticIn,
    QuadraticOut,
    Exponential,
    SnapStart,
    SnapEnd,
}

impl FadeCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性渐变",
            Self::SmoothStep => "平滑阶梯曲线",
            Self::EqualPowerSine => "等功率正弦曲线",
            Self::QuadraticIn => "二次缓入曲线",
            Self::QuadraticOut => "二次缓出曲线",
            Self::Exponential => "指数响应曲线",
            Self::SnapStart => "起点立即跳变",
            Self::SnapEnd => "终点立即跳变",
        }
    }
}

impl fmt::Display for FadeCurve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlackoutState {
    Normal,
    FadingOut,
    BlackoutActive,
    FadingIn,
}

impl BlackoutState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常输出",
            Self::FadingOut => "淡出至黑场",
            Self::BlackoutActive => "黑场保持",
            Self::FadingIn => "从黑场恢复",
        }
    }
}

impl fmt::Display for BlackoutState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelResolution {
    Bit8,
    Bit16,
}

impl ChannelResolution {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bit8 => "8 位标准通道",
            Self::Bit16 => "16 位精细通道",
        }
    }
}

impl fmt::Display for ChannelResolution {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrameEmitReason {
    Scheduled,
    ForcedImmediate,
    BlackoutTransition,
    SceneCommit,
}

impl FrameEmitReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Scheduled => "周期帧率触发",
            Self::ForcedImmediate => "强制立即输出",
            Self::BlackoutTransition => "黑场状态切换",
            Self::SceneCommit => "场景切换提交",
        }
    }
}

impl fmt::Display for FrameEmitReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

pub fn dmx_channel_count() -> usize {
    DMX_CHANNEL_COUNT
}

pub fn artnet_packet_len() -> usize {
    ARTNET_PACKET_LEN
}

pub fn validate_channel(channel: u16) -> Result<usize, UniverseFadeError> {
    if channel == 0 || usize::from(channel) > DMX_CHANNEL_COUNT {
        return Err(UniverseFadeError::InvalidChannelNumber { channel });
    }
    Ok(usize::from(channel) - 1)
}

pub fn validate_weight(weight: f64) -> Result<f64, UniverseFadeError> {
    if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
        return Err(UniverseFadeError::InvalidWeight { weight });
    }
    Ok(weight)
}

pub fn validate_curve_exponent(exponent: f64) -> Result<f64, UniverseFadeError> {
    if !exponent.is_finite() || !(MIN_CURVE_EXPONENT..=MAX_CURVE_EXPONENT).contains(&exponent) {
        return Err(UniverseFadeError::InvalidCurveExponent { exponent });
    }
    Ok(exponent)
}

pub fn evaluate_fade_curve(
    curve: FadeCurve,
    progress: f64,
    exponent: f64,
) -> Result<f64, UniverseFadeError> {
    let exp = validate_curve_exponent(exponent)?;
    let t = if !progress.is_finite() {
        0.0
    } else {
        progress.clamp(0.0, 1.0)
    };
    let shaped = match curve {
        FadeCurve::Linear => t,
        FadeCurve::SmoothStep => t * t * (3.0 - 2.0 * t),
        FadeCurve::EqualPowerSine => (t * std::f64::consts::FRAC_PI_2).sin(),
        FadeCurve::QuadraticIn => t * t,
        FadeCurve::QuadraticOut => 1.0 - (1.0 - t) * (1.0 - t),
        FadeCurve::Exponential => t.powf(exp),
        FadeCurve::SnapStart => {
            if t > 0.0 {
                1.0
            } else {
                0.0
            }
        }
        FadeCurve::SnapEnd => {
            if t >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
    };
    Ok(shaped.clamp(0.0, 1.0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArtNetAddress {
    net: u8,
    subnet: u8,
    universe: u8,
}

impl ArtNetAddress {
    pub fn new(net: u8, subnet: u8, universe: u8) -> Result<Self, UniverseFadeError> {
        if net > MAX_ARTNET_NET || subnet > MAX_ARTNET_SUBNET || universe > MAX_ARTNET_UNIVERSE {
            return Err(UniverseFadeError::InvalidUniverseAddress {
                net,
                subnet,
                universe,
            });
        }
        Ok(Self {
            net,
            subnet,
            universe,
        })
    }

    pub fn from_port_address(address: u16) -> Result<Self, UniverseFadeError> {
        if address > MAX_PORT_ADDRESS {
            return Err(UniverseFadeError::InvalidPortAddress { address });
        }
        let universe = (address & 0x000F) as u8;
        let subnet = ((address >> 4) & 0x000F) as u8;
        let net = ((address >> 8) & 0x007F) as u8;
        Ok(Self {
            net,
            subnet,
            universe,
        })
    }

    pub fn net(self) -> u8 {
        self.net
    }

    pub fn subnet(self) -> u8 {
        self.subnet
    }

    pub fn universe(self) -> u8 {
        self.universe
    }

    pub fn sub_uni_byte(self) -> u8 {
        (self.subnet << 4) | self.universe
    }

    pub fn port_address(self) -> u16 {
        (u16::from(self.net) << 8) | (u16::from(self.subnet) << 4) | u16::from(self.universe)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelRange {
    start: u16,
    end: u16,
}

impl ChannelRange {
    pub fn new(start: u16, end: u16) -> Result<Self, UniverseFadeError> {
        if start == 0 || end == 0 || start > end || usize::from(end) > DMX_CHANNEL_COUNT {
            return Err(UniverseFadeError::ChannelRangeOutOfBounds { start, end });
        }
        Ok(Self { start, end })
    }

    pub fn start(self) -> u16 {
        self.start
    }

    pub fn end(self) -> u16 {
        self.end
    }

    pub fn len(self) -> usize {
        usize::from(self.end - self.start) + 1
    }

    pub fn is_empty(self) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FineChannelPair {
    coarse: u16,
    fine: u16,
}

impl FineChannelPair {
    pub fn new(coarse: u16, fine: u16) -> Result<Self, UniverseFadeError> {
        let _ = validate_channel(coarse)?;
        let _ = validate_channel(fine)?;
        if coarse == fine {
            return Err(UniverseFadeError::OverlappingFinePair { coarse, fine });
        }
        Ok(Self { coarse, fine })
    }

    pub fn consecutive(coarse: u16) -> Result<Self, UniverseFadeError> {
        let fine = coarse
            .checked_add(1)
            .ok_or(UniverseFadeError::InvalidChannelNumber { channel: coarse })?;
        Self::new(coarse, fine)
    }

    pub fn coarse(self) -> u16 {
        self.coarse
    }

    pub fn fine(self) -> u16 {
        self.fine
    }

    pub fn coarse_index(self) -> usize {
        usize::from(self.coarse) - 1
    }

    pub fn fine_index(self) -> usize {
        usize::from(self.fine) - 1
    }

    pub fn combine(coarse_val: u8, fine_val: u8) -> u16 {
        (u16::from(coarse_val) << 8) | u16::from(fine_val)
    }

    pub fn split(value: u16) -> (u8, u8) {
        ((value >> 8) as u8, (value & 0x00FF) as u8)
    }

    pub fn interpolate_u16(from: u16, to: u16, shaped_t: f64) -> u16 {
        let t = if !shaped_t.is_finite() {
            0.0
        } else {
            shaped_t.clamp(0.0, 1.0)
        };
        let a = f64::from(from);
        let b = f64::from(to);
        let v = (a + (b - a) * t).round().clamp(0.0, f64::from(u16::MAX));
        v as u16
    }

    pub fn scale_u16(value: u16, factor: f64) -> u16 {
        let k = if !factor.is_finite() {
            0.0
        } else {
            factor.clamp(0.0, 1.0)
        };
        (f64::from(value) * k)
            .round()
            .clamp(0.0, f64::from(u16::MAX)) as u16
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxUniverseFrame {
    address: ArtNetAddress,
    sequence: u8,
    timestamp_us: u64,
    channels: [u8; DMX_CHANNEL_COUNT],
}

impl DmxUniverseFrame {
    pub fn zeroed(address: ArtNetAddress, sequence: u8, timestamp_us: u64) -> Self {
        Self {
            address,
            sequence,
            timestamp_us,
            channels: [0u8; DMX_CHANNEL_COUNT],
        }
    }

    pub fn from_slice(
        address: ArtNetAddress,
        sequence: u8,
        timestamp_us: u64,
        data: &[u8],
    ) -> Result<Self, UniverseFadeError> {
        if data.len() != DMX_CHANNEL_COUNT {
            return Err(UniverseFadeError::ChannelBufferLengthMismatch {
                expected: DMX_CHANNEL_COUNT,
                actual: data.len(),
            });
        }
        let mut channels = [0u8; DMX_CHANNEL_COUNT];
        channels.copy_from_slice(data);
        Ok(Self {
            address,
            sequence,
            timestamp_us,
            channels,
        })
    }

    pub fn address(&self) -> ArtNetAddress {
        self.address
    }

    pub fn sequence(&self) -> u8 {
        self.sequence
    }

    pub fn timestamp_us(&self) -> u64 {
        self.timestamp_us
    }

    pub fn channels(&self) -> &[u8; DMX_CHANNEL_COUNT] {
        &self.channels
    }

    pub fn get_channel(&self, channel: u16) -> Result<u8, UniverseFadeError> {
        let idx = validate_channel(channel)?;
        Ok(self.channels[idx])
    }

    pub fn set_channel(&mut self, channel: u16, value: u8) -> Result<(), UniverseFadeError> {
        let idx = validate_channel(channel)?;
        self.channels[idx] = value;
        Ok(())
    }

    pub fn get_fine_u16(&self, pair: FineChannelPair) -> u16 {
        FineChannelPair::combine(
            self.channels[pair.coarse_index()],
            self.channels[pair.fine_index()],
        )
    }

    pub fn set_fine_u16(&mut self, pair: FineChannelPair, value: u16) {
        let (hi, lo) = FineChannelPair::split(value);
        self.channels[pair.coarse_index()] = hi;
        self.channels[pair.fine_index()] = lo;
    }

    pub fn encode_artdmx_packet(&self) -> Vec<u8> {
        let mut packet = Vec::with_capacity(ARTNET_PACKET_LEN);
        packet.extend_from_slice(&ARTNET_SIGNATURE);
        packet.push(ARTNET_OPCODE_OUTPUT_LO);
        packet.push(ARTNET_OPCODE_OUTPUT_HI);
        packet.push(ARTNET_PROTOCOL_VERSION_HI);
        packet.push(ARTNET_PROTOCOL_VERSION_LO);
        packet.push(self.sequence);
        packet.push(0);
        packet.push(self.address.sub_uni_byte());
        packet.push(self.address.net());
        packet.push(((DMX_CHANNEL_COUNT >> 8) & 0xFF) as u8);
        packet.push((DMX_CHANNEL_COUNT & 0xFF) as u8);
        packet.extend_from_slice(&self.channels);
        packet
    }

    pub fn decode_artdmx_packet(
        packet: &[u8],
        timestamp_us: u64,
    ) -> Result<Self, UniverseFadeError> {
        if packet.len() != ARTNET_PACKET_LEN {
            return Err(UniverseFadeError::PacketLengthInvalid { len: packet.len() });
        }
        if packet[0..8] != ARTNET_SIGNATURE
            || packet[8] != ARTNET_OPCODE_OUTPUT_LO
            || packet[9] != ARTNET_OPCODE_OUTPUT_HI
            || packet[10] != ARTNET_PROTOCOL_VERSION_HI
            || packet[11] != ARTNET_PROTOCOL_VERSION_LO
        {
            return Err(UniverseFadeError::PacketHeaderInvalid);
        }
        let len_field = (usize::from(packet[16]) << 8) | usize::from(packet[17]);
        if len_field != DMX_CHANNEL_COUNT {
            return Err(UniverseFadeError::PacketHeaderInvalid);
        }
        let sequence = packet[12];
        let sub_uni = packet[14];
        let net = packet[15];
        let address = ArtNetAddress::new(net, (sub_uni >> 4) & 0x0F, sub_uni & 0x0F)?;
        let mut channels = [0u8; DMX_CHANNEL_COUNT];
        channels.copy_from_slice(&packet[ARTNET_HEADER_LEN..ARTNET_PACKET_LEN]);
        Ok(Self {
            address,
            sequence,
            timestamp_us,
            channels,
        })
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        fnv1a_universe_digest(self.address, &self.channels)
    }
}

fn fnv1a_universe_digest(address: ArtNetAddress, channels: &[u8; DMX_CHANNEL_COUNT]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    let port_bytes = address.port_address().to_be_bytes();
    for byte in port_bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for &byte in channels {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn validate_layer_id(layer_id: &str) -> Result<(), UniverseFadeError> {
    let trimmed = layer_id.trim();
    if trimmed.is_empty() {
        return Err(UniverseFadeError::InvalidLayerId {
            reason: "标识不能为空",
        });
    }
    if trimmed.len() > 64 {
        return Err(UniverseFadeError::InvalidLayerId {
            reason: "标识长度不能超过 64 字节",
        });
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SceneLayer {
    layer_id: String,
    priority: u16,
    weight: f64,
    enabled: bool,
    default_merge: MergeMode,
    channel_overrides: BTreeMap<u16, MergeMode>,
    values: [u8; DMX_CHANNEL_COUNT],
    active_mask: [bool; DMX_CHANNEL_COUNT],
    last_updated_seq: u64,
}

impl SceneLayer {
    pub fn new(
        layer_id: impl Into<String>,
        priority: u16,
        weight: f64,
        default_merge: MergeMode,
    ) -> Result<Self, UniverseFadeError> {
        let id = layer_id.into();
        validate_layer_id(&id)?;
        if priority > MAX_LAYER_PRIORITY {
            return Err(UniverseFadeError::InvalidPriority { priority });
        }
        let valid_weight = validate_weight(weight)?;
        Ok(Self {
            layer_id: id,
            priority,
            weight: valid_weight,
            enabled: true,
            default_merge,
            channel_overrides: BTreeMap::new(),
            values: [0u8; DMX_CHANNEL_COUNT],
            active_mask: [false; DMX_CHANNEL_COUNT],
            last_updated_seq: 0,
        })
    }

    pub fn layer_id(&self) -> &str {
        &self.layer_id
    }

    pub fn priority(&self) -> u16 {
        self.priority
    }

    pub fn weight(&self) -> f64 {
        self.weight
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn default_merge(&self) -> MergeMode {
        self.default_merge
    }

    pub fn last_updated_seq(&self) -> u64 {
        self.last_updated_seq
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn set_weight(&mut self, weight: f64) -> Result<(), UniverseFadeError> {
        self.weight = validate_weight(weight)?;
        Ok(())
    }

    pub fn set_priority(&mut self, priority: u16) -> Result<(), UniverseFadeError> {
        if priority > MAX_LAYER_PRIORITY {
            return Err(UniverseFadeError::InvalidPriority { priority });
        }
        self.priority = priority;
        Ok(())
    }

    pub fn set_channel_merge_override(
        &mut self,
        channel: u16,
        mode: MergeMode,
    ) -> Result<(), UniverseFadeError> {
        let _ = validate_channel(channel)?;
        self.channel_overrides.insert(channel, mode);
        Ok(())
    }

    pub fn set_channel(&mut self, channel: u16, value: u8) -> Result<(), UniverseFadeError> {
        let idx = validate_channel(channel)?;
        self.values[idx] = value;
        self.active_mask[idx] = true;
        Ok(())
    }

    pub fn set_range(&mut self, range: ChannelRange, value: u8) {
        let start = usize::from(range.start()) - 1;
        let end = usize::from(range.end());
        for idx in start..end {
            self.values[idx] = value;
            self.active_mask[idx] = true;
        }
    }

    pub fn set_fine_u16(&mut self, pair: FineChannelPair, value: u16) {
        let (hi, lo) = FineChannelPair::split(value);
        self.values[pair.coarse_index()] = hi;
        self.values[pair.fine_index()] = lo;
        self.active_mask[pair.coarse_index()] = true;
        self.active_mask[pair.fine_index()] = true;
    }

    pub fn load_universe_snapshot(&mut self, snapshot: &[u8]) -> Result<(), UniverseFadeError> {
        if snapshot.len() != DMX_CHANNEL_COUNT {
            return Err(UniverseFadeError::ChannelBufferLengthMismatch {
                expected: DMX_CHANNEL_COUNT,
                actual: snapshot.len(),
            });
        }
        self.values.copy_from_slice(snapshot);
        self.active_mask = [true; DMX_CHANNEL_COUNT];
        Ok(())
    }

    pub fn clear_channel(&mut self, channel: u16) -> Result<(), UniverseFadeError> {
        let idx = validate_channel(channel)?;
        self.values[idx] = 0;
        self.active_mask[idx] = false;
        Ok(())
    }

    pub fn merge_mode_for(&self, channel: u16, fallback: MergeMode) -> MergeMode {
        self.channel_overrides
            .get(&channel)
            .copied()
            .unwrap_or(match self.default_merge {
                MergeMode::Htp => fallback,
                other => other,
            })
    }

    pub fn active_channel_count(&self) -> usize {
        self.active_mask.iter().filter(|&&active| active).count()
    }
}

#[derive(Debug, Clone)]
pub struct FrameRateLimiter {
    target_hz: f64,
    min_interval_us: u64,
    last_emit_us: Option<u64>,
    emitted_frames: u64,
    suppressed_frames: u64,
}

impl FrameRateLimiter {
    pub fn new(target_hz: f64) -> Result<Self, UniverseFadeError> {
        if !target_hz.is_finite() || !(MIN_FRAME_RATE_HZ..=MAX_FRAME_RATE_HZ).contains(&target_hz) {
            return Err(UniverseFadeError::InvalidFrameRate { hz: target_hz });
        }
        let min_interval_us = (1_000_000.0 / target_hz).ceil() as u64;
        Ok(Self {
            target_hz,
            min_interval_us: min_interval_us.max(1),
            last_emit_us: None,
            emitted_frames: 0,
            suppressed_frames: 0,
        })
    }

    pub fn target_hz(&self) -> f64 {
        self.target_hz
    }

    pub fn min_interval_us(&self) -> u64 {
        self.min_interval_us
    }

    pub fn emitted_frames(&self) -> u64 {
        self.emitted_frames
    }

    pub fn suppressed_frames(&self) -> u64 {
        self.suppressed_frames
    }

    pub fn set_target_hz(&mut self, target_hz: f64) -> Result<(), UniverseFadeError> {
        if !target_hz.is_finite() || !(MIN_FRAME_RATE_HZ..=MAX_FRAME_RATE_HZ).contains(&target_hz) {
            return Err(UniverseFadeError::InvalidFrameRate { hz: target_hz });
        }
        self.target_hz = target_hz;
        self.min_interval_us = ((1_000_000.0 / target_hz).ceil() as u64).max(1);
        Ok(())
    }

    pub fn try_acquire(&mut self, now_us: u64, force: bool) -> bool {
        if force {
            self.last_emit_us = Some(now_us);
            self.emitted_frames = self.emitted_frames.saturating_add(1);
            return true;
        }
        match self.last_emit_us {
            None => {
                self.last_emit_us = Some(now_us);
                self.emitted_frames = self.emitted_frames.saturating_add(1);
                true
            }
            Some(prev) => {
                let elapsed = now_us.saturating_sub(prev);
                if elapsed >= self.min_interval_us {
                    self.last_emit_us = Some(now_us);
                    self.emitted_frames = self.emitted_frames.saturating_add(1);
                    true
                } else {
                    self.suppressed_frames = self.suppressed_frames.saturating_add(1);
                    false
                }
            }
        }
    }

    pub fn reset(&mut self) {
        self.last_emit_us = None;
        self.emitted_frames = 0;
        self.suppressed_frames = 0;
    }
}

#[derive(Debug, Clone)]
pub struct BlackoutController {
    state: BlackoutState,
    current_master: f64,
    start_master: f64,
    target_master: f64,
    start_us: u64,
    duration_us: u64,
    curve: FadeCurve,
    curve_exponent: f64,
}

impl Default for BlackoutController {
    fn default() -> Self {
        Self::new()
    }
}

impl BlackoutController {
    pub fn new() -> Self {
        Self {
            state: BlackoutState::Normal,
            current_master: 1.0,
            start_master: 1.0,
            target_master: 1.0,
            start_us: 0,
            duration_us: 0,
            curve: FadeCurve::SmoothStep,
            curve_exponent: 2.0,
        }
    }

    pub fn state(&self) -> BlackoutState {
        self.state
    }

    pub fn current_master(&self) -> f64 {
        self.current_master
    }

    pub fn trigger_blackout(
        &mut self,
        now_us: u64,
        duration_ms: u64,
        curve: FadeCurve,
        curve_exponent: f64,
    ) -> Result<(), UniverseFadeError> {
        if duration_ms > MAX_BLACKOUT_MS {
            return Err(UniverseFadeError::InvalidDurationMs { duration_ms });
        }
        let exp = validate_curve_exponent(curve_exponent)?;
        let current = self.sample(now_us);
        self.start_master = current;
        self.target_master = 0.0;
        self.start_us = now_us;
        self.duration_us = duration_ms.saturating_mul(1_000);
        self.curve = curve;
        self.curve_exponent = exp;
        if self.duration_us == 0 {
            self.current_master = 0.0;
            self.state = BlackoutState::BlackoutActive;
        } else {
            self.state = BlackoutState::FadingOut;
        }
        Ok(())
    }

    pub fn release_blackout(
        &mut self,
        now_us: u64,
        duration_ms: u64,
        curve: FadeCurve,
        curve_exponent: f64,
    ) -> Result<(), UniverseFadeError> {
        self.fade_to_level(now_us, 1.0, duration_ms, curve, curve_exponent)
    }

    pub fn fade_to_level(
        &mut self,
        now_us: u64,
        target_level: f64,
        duration_ms: u64,
        curve: FadeCurve,
        curve_exponent: f64,
    ) -> Result<(), UniverseFadeError> {
        if !target_level.is_finite() || !(0.0..=1.0).contains(&target_level) {
            return Err(UniverseFadeError::InvalidBlackoutTarget {
                level: target_level,
            });
        }
        if duration_ms > MAX_BLACKOUT_MS {
            return Err(UniverseFadeError::InvalidDurationMs { duration_ms });
        }
        let exp = validate_curve_exponent(curve_exponent)?;
        let current = self.sample(now_us);
        self.start_master = current;
        self.target_master = target_level;
        self.start_us = now_us;
        self.duration_us = duration_ms.saturating_mul(1_000);
        self.curve = curve;
        self.curve_exponent = exp;
        if self.duration_us == 0 {
            self.current_master = target_level;
            self.state = if target_level <= f64::EPSILON {
                BlackoutState::BlackoutActive
            } else {
                BlackoutState::Normal
            };
        } else if target_level < current {
            self.state = BlackoutState::FadingOut;
        } else if target_level > current {
            self.state = BlackoutState::FadingIn;
        } else {
            self.state = if target_level <= f64::EPSILON {
                BlackoutState::BlackoutActive
            } else {
                BlackoutState::Normal
            };
        }
        Ok(())
    }

    pub fn sample(&mut self, now_us: u64) -> f64 {
        match self.state {
            BlackoutState::Normal | BlackoutState::BlackoutActive => self.current_master,
            BlackoutState::FadingOut | BlackoutState::FadingIn => {
                if self.duration_us == 0 {
                    self.current_master = self.target_master;
                    self.state = if self.target_master <= f64::EPSILON {
                        BlackoutState::BlackoutActive
                    } else {
                        BlackoutState::Normal
                    };
                    return self.current_master;
                }
                let elapsed = now_us.saturating_sub(self.start_us);
                let progress = (elapsed as f64 / self.duration_us as f64).clamp(0.0, 1.0);
                let shaped = evaluate_fade_curve(self.curve, progress, self.curve_exponent)
                    .unwrap_or(progress);
                let val = (self.start_master + (self.target_master - self.start_master) * shaped)
                    .clamp(0.0, 1.0);
                self.current_master = val;
                if elapsed >= self.duration_us {
                    self.current_master = self.target_master;
                    self.state = if self.target_master <= f64::EPSILON {
                        BlackoutState::BlackoutActive
                    } else {
                        BlackoutState::Normal
                    };
                }
                self.current_master
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct FadeTransition {
    from_values: [u8; DMX_CHANNEL_COUNT],
    to_values: [u8; DMX_CHANNEL_COUNT],
    curve: FadeCurve,
    curve_exponent: f64,
    start_us: u64,
    duration_us: u64,
}

impl FadeTransition {
    pub fn progress_at(&self, now_us: u64) -> f64 {
        if self.duration_us == 0 {
            return 1.0;
        }
        let elapsed = now_us.saturating_sub(self.start_us);
        (elapsed as f64 / self.duration_us as f64).clamp(0.0, 1.0)
    }

    pub fn is_finished(&self, now_us: u64) -> bool {
        now_us.saturating_sub(self.start_us) >= self.duration_us
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerTickReport {
    pub emitted_frame: Option<DmxUniverseFrame>,
    pub emit_reason: Option<FrameEmitReason>,
    pub master_level: f64,
    pub blackout_state: BlackoutState,
    pub active_layer_count: usize,
    pub htp_channel_count: usize,
    pub ltp_channel_count: usize,
    pub fine_pair_count: usize,
    pub fade_progress: Option<f64>,
    pub emitted_frames_total: u64,
    pub suppressed_frames_total: u64,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone)]
pub struct UniverseFadeMixer {
    address: ArtNetAddress,
    layers: BTreeMap<String, SceneLayer>,
    fine_pairs: BTreeMap<u16, FineChannelPair>,
    fine_used_channels: BTreeSet<u16>,
    channel_defaults: [MergeMode; DMX_CHANNEL_COUNT],
    limiter: FrameRateLimiter,
    blackout: BlackoutController,
    active_fade: Option<FadeTransition>,
    update_counter: u64,
    sequence: u8,
    last_output: [u8; DMX_CHANNEL_COUNT],
    pending_blackout_emit: bool,
    pending_scene_emit: bool,
}

impl UniverseFadeMixer {
    pub fn new(address: ArtNetAddress, target_hz: f64) -> Result<Self, UniverseFadeError> {
        Ok(Self {
            address,
            layers: BTreeMap::new(),
            fine_pairs: BTreeMap::new(),
            fine_used_channels: BTreeSet::new(),
            channel_defaults: [MergeMode::Htp; DMX_CHANNEL_COUNT],
            limiter: FrameRateLimiter::new(target_hz)?,
            blackout: BlackoutController::new(),
            active_fade: None,
            update_counter: 0,
            sequence: 0,
            last_output: [0u8; DMX_CHANNEL_COUNT],
            pending_blackout_emit: false,
            pending_scene_emit: false,
        })
    }

    pub fn address(&self) -> ArtNetAddress {
        self.address
    }

    pub fn blackout_state(&self) -> BlackoutState {
        self.blackout.state()
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    pub fn fine_pair_count(&self) -> usize {
        self.fine_pairs.len()
    }

    pub fn limiter(&self) -> &FrameRateLimiter {
        &self.limiter
    }

    pub fn set_target_frame_rate(&mut self, target_hz: f64) -> Result<(), UniverseFadeError> {
        self.limiter.set_target_hz(target_hz)
    }

    pub fn set_channel_default_merge(
        &mut self,
        channel: u16,
        mode: MergeMode,
    ) -> Result<(), UniverseFadeError> {
        let idx = validate_channel(channel)?;
        self.channel_defaults[idx] = mode;
        Ok(())
    }

    pub fn set_range_default_merge(&mut self, range: ChannelRange, mode: MergeMode) {
        let start = usize::from(range.start()) - 1;
        let end = usize::from(range.end());
        for idx in start..end {
            self.channel_defaults[idx] = mode;
        }
    }

    pub fn register_fine_pair(&mut self, pair: FineChannelPair) -> Result<(), UniverseFadeError> {
        if self.fine_used_channels.contains(&pair.coarse())
            || self.fine_used_channels.contains(&pair.fine())
        {
            return Err(UniverseFadeError::OverlappingFinePair {
                coarse: pair.coarse(),
                fine: pair.fine(),
            });
        }
        self.fine_used_channels.insert(pair.coarse());
        self.fine_used_channels.insert(pair.fine());
        self.fine_pairs.insert(pair.coarse(), pair);
        Ok(())
    }

    pub fn upsert_layer(&mut self, mut layer: SceneLayer) -> Result<(), UniverseFadeError> {
        let exists = self.layers.contains_key(layer.layer_id());
        if !exists && self.layers.len() >= MAX_SCENE_LAYERS {
            return Err(UniverseFadeError::LayerLimitExceeded {
                limit: MAX_SCENE_LAYERS,
            });
        }
        self.update_counter = self.update_counter.saturating_add(1);
        layer.last_updated_seq = self.update_counter;
        self.layers.insert(layer.layer_id().to_string(), layer);
        Ok(())
    }

    pub fn remove_layer(&mut self, layer_id: &str) -> Result<SceneLayer, UniverseFadeError> {
        self.layers
            .remove(layer_id)
            .ok_or_else(|| UniverseFadeError::LayerNotFound {
                layer_id: layer_id.to_string(),
            })
    }

    pub fn trigger_blackout(
        &mut self,
        now_us: u64,
        duration_ms: u64,
        curve: FadeCurve,
        curve_exponent: f64,
    ) -> Result<(), UniverseFadeError> {
        self.blackout
            .trigger_blackout(now_us, duration_ms, curve, curve_exponent)?;
        self.pending_blackout_emit = true;
        Ok(())
    }

    pub fn release_blackout(
        &mut self,
        now_us: u64,
        duration_ms: u64,
        curve: FadeCurve,
        curve_exponent: f64,
    ) -> Result<(), UniverseFadeError> {
        self.blackout
            .release_blackout(now_us, duration_ms, curve, curve_exponent)?;
        self.pending_blackout_emit = true;
        Ok(())
    }

    pub fn start_scene_crossfade(
        &mut self,
        target_frame: &DmxUniverseFrame,
        now_us: u64,
        duration_ms: u64,
        curve: FadeCurve,
        curve_exponent: f64,
    ) -> Result<(), UniverseFadeError> {
        if duration_ms > MAX_FADE_MS {
            return Err(UniverseFadeError::InvalidDurationMs { duration_ms });
        }
        let exp = validate_curve_exponent(curve_exponent)?;
        let from_values = self.last_output;
        let to_values = *target_frame.channels();
        let duration_us = duration_ms.saturating_mul(1_000);
        if duration_us == 0 {
            self.last_output = to_values;
            self.active_fade = None;
        } else {
            self.active_fade = Some(FadeTransition {
                from_values,
                to_values,
                curve,
                curve_exponent: exp,
                start_us: now_us,
                duration_us,
            });
        }
        self.pending_scene_emit = true;
        Ok(())
    }

    pub fn merge_layers(&self) -> ([u8; DMX_CHANNEL_COUNT], usize, usize, usize) {
        let mut out = [0u8; DMX_CHANNEL_COUNT];
        let mut htp_count = 0usize;
        let mut ltp_count = 0usize;
        let mut ordered_layers: Vec<&SceneLayer> =
            self.layers.values().filter(|layer| layer.enabled).collect();
        ordered_layers.sort_by_key(|layer| (layer.priority, layer.last_updated_seq));

        for idx in 0..DMX_CHANNEL_COUNT {
            let channel = (idx + 1) as u16;
            let default_mode = self.channel_defaults[idx];
            let mut htp_acc = 0u8;
            let mut has_ltp = false;
            let mut ltp_val = 0u8;
            let mut has_override = false;
            let mut override_val = 0u8;
            let mut multiply_acc = 1.0f64;
            let mut has_multiply = false;
            let mut saw_htp = false;

            for layer in &ordered_layers {
                if !layer.active_mask[idx] {
                    continue;
                }
                let weighted = (f64::from(layer.values[idx]) * layer.weight)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                let mode = layer.merge_mode_for(channel, default_mode);
                match mode {
                    MergeMode::Htp => {
                        saw_htp = true;
                        if weighted > htp_acc {
                            htp_acc = weighted;
                        }
                    }
                    MergeMode::Ltp => {
                        has_ltp = true;
                        ltp_val = weighted;
                    }
                    MergeMode::Override => {
                        has_override = true;
                        override_val = weighted;
                    }
                    MergeMode::Multiply => {
                        has_multiply = true;
                        let factor = (f64::from(weighted) / 255.0).clamp(0.0, 1.0);
                        multiply_acc *= factor;
                    }
                }
            }

            let base_val = if has_override {
                ltp_count = ltp_count.saturating_add(1);
                override_val
            } else if has_ltp {
                ltp_count = ltp_count.saturating_add(1);
                ltp_val
            } else {
                if saw_htp {
                    htp_count = htp_count.saturating_add(1);
                }
                htp_acc
            };

            let final_val = if has_multiply {
                (f64::from(base_val) * multiply_acc)
                    .round()
                    .clamp(0.0, 255.0) as u8
            } else {
                base_val
            };
            out[idx] = final_val;
        }

        (out, ordered_layers.len(), htp_count, ltp_count)
    }

    pub fn tick(&mut self, now_us: u64, force_emit: bool) -> MixerTickReport {
        let (mut mixed, active_layer_count, htp_channel_count, ltp_channel_count) =
            self.merge_layers();

        let mut fade_progress = None;
        if let Some(transition) = &self.active_fade {
            let progress = transition.progress_at(now_us);
            let shaped = evaluate_fade_curve(transition.curve, progress, transition.curve_exponent)
                .unwrap_or(progress);
            fade_progress = Some(progress);

            for idx in 0..DMX_CHANNEL_COUNT {
                let channel = (idx + 1) as u16;
                if self.fine_used_channels.contains(&channel) {
                    continue;
                }
                let a = f64::from(transition.from_values[idx]);
                let b = f64::from(transition.to_values[idx]);
                mixed[idx] = (a + (b - a) * shaped).round().clamp(0.0, 255.0) as u8;
            }

            for pair in self.fine_pairs.values() {
                let from_u16 = FineChannelPair::combine(
                    transition.from_values[pair.coarse_index()],
                    transition.from_values[pair.fine_index()],
                );
                let to_u16 = FineChannelPair::combine(
                    transition.to_values[pair.coarse_index()],
                    transition.to_values[pair.fine_index()],
                );
                let interp = FineChannelPair::interpolate_u16(from_u16, to_u16, shaped);
                let (hi, lo) = FineChannelPair::split(interp);
                mixed[pair.coarse_index()] = hi;
                mixed[pair.fine_index()] = lo;
            }

            if transition.is_finished(now_us) {
                mixed = transition.to_values;
                self.active_fade = None;
            }
        }

        let master_level = self.blackout.sample(now_us);
        if master_level < 1.0 - f64::EPSILON {
            for idx in 0..DMX_CHANNEL_COUNT {
                let channel = (idx + 1) as u16;
                if self.fine_used_channels.contains(&channel) {
                    continue;
                }
                mixed[idx] = (f64::from(mixed[idx]) * master_level)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
            for pair in self.fine_pairs.values() {
                let raw =
                    FineChannelPair::combine(mixed[pair.coarse_index()], mixed[pair.fine_index()]);
                let scaled = FineChannelPair::scale_u16(raw, master_level);
                let (hi, lo) = FineChannelPair::split(scaled);
                mixed[pair.coarse_index()] = hi;
                mixed[pair.fine_index()] = lo;
            }
        }

        self.last_output = mixed;
        let digest = fnv1a_universe_digest(self.address, &mixed);

        let emit_reason = if force_emit {
            Some(FrameEmitReason::ForcedImmediate)
        } else if self.pending_blackout_emit {
            Some(FrameEmitReason::BlackoutTransition)
        } else if self.pending_scene_emit {
            Some(FrameEmitReason::SceneCommit)
        } else {
            Some(FrameEmitReason::Scheduled)
        };

        let bypass_limiter = force_emit || self.pending_blackout_emit || self.pending_scene_emit;
        let emitted = self.limiter.try_acquire(now_us, bypass_limiter);
        self.pending_blackout_emit = false;
        self.pending_scene_emit = false;

        let (emitted_frame, final_reason) = if emitted {
            self.sequence = self.sequence.wrapping_add(1);
            if self.sequence == 0 {
                self.sequence = 1;
            }
            (
                Some(DmxUniverseFrame {
                    address: self.address,
                    sequence: self.sequence,
                    timestamp_us: now_us,
                    channels: mixed,
                }),
                emit_reason,
            )
        } else {
            (None, None)
        };

        MixerTickReport {
            emitted_frame,
            emit_reason: final_reason,
            master_level,
            blackout_state: self.blackout.state(),
            active_layer_count,
            htp_channel_count,
            ltp_channel_count,
            fine_pair_count: self.fine_pairs.len(),
            fade_progress,
            emitted_frames_total: self.limiter.emitted_frames(),
            suppressed_frames_total: self.limiter.suppressed_frames(),
            digest_fnv1a64: digest,
        }
    }
}

#[cfg(test)]
mod tests;
