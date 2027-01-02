use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SACN_DEFAULT_PORT: u16 = 5568;
const MIN_UNIVERSE: u16 = 1;
const MAX_UNIVERSE: u16 = 63999;
const DISCOVERY_UNIVERSE: u16 = 64214;
const DMX_SLOT_COUNT: usize = 512;
const MAX_PRIORITY: u8 = 200;
const DEFAULT_PRIORITY: u8 = 100;
const SOURCE_NAME_LEN: usize = 64;
const CID_LEN: usize = 16;
const ROOT_PREAMBLE_SIZE: u16 = 0x0010;
const ROOT_POSTAMBLE_SIZE: u16 = 0x0000;
const ROOT_VECTOR_E131_DATA: u32 = 0x0000_0004;
const FRAMING_VECTOR_E131_DATA: u32 = 0x0000_0002;
const DMP_VECTOR_SET_PROPERTY: u8 = 0x02;
const DMP_ADDR_AND_DATA_TYPE: u8 = 0xA1;
const DMP_FIRST_PROPERTY_ADDR: u16 = 0x0000;
const DMP_ADDR_INCREMENT: u16 = 0x0001;
const HEADER_LEN_BYTES: usize = 126;
const OPTION_PREVIEW_DATA: u8 = 0b1000_0000;
const OPTION_STREAM_TERMINATED: u8 = 0b0100_0000;
const OPTION_FORCE_SYNC: u8 = 0b0010_0000;
const START_CODE_DMX: u8 = 0x00;
const START_CODE_PER_ADDRESS_PRIORITY: u8 = 0xDD;
const ACN_PACKET_ID: [u8; 12] = [
    0x41, 0x53, 0x43, 0x2D, 0x45, 0x31, 0x2E, 0x31, 0x37, 0x00, 0x00, 0x00,
];
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn sacn_default_udp_port() -> u16 {
    SACN_DEFAULT_PORT
}

pub fn sacn_discovery_universe_id() -> u16 {
    DISCOVERY_UNIVERSE
}

pub fn sacn_dmx_slot_capacity() -> usize {
    DMX_SLOT_COUNT
}

pub fn sacn_max_priority_value() -> u8 {
    MAX_PRIORITY
}

pub fn sacn_null_start_code() -> u8 {
    START_CODE_DMX
}

pub fn sacn_per_address_priority_start_code() -> u8 {
    START_CODE_PER_ADDRESS_PRIORITY
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SacnBridgeError {
    InvalidUniverse(u16),
    InvalidPriority(u8),
    InvalidSlotIndex(u16),
    InvalidSlotRange {
        start: u16,
        count: u16,
    },
    InvalidActiveSlotCount(usize),
    InvalidCidAllZero,
    InvalidSourceNameLength(usize),
    InvalidSourceNameUtf8,
    InvalidPacketLength {
        required_min: usize,
        actual: usize,
    },
    InvalidPreambleOrPostamble {
        preamble: u16,
        postamble: u16,
    },
    InvalidAcnIdentifier,
    InvalidLayerLength {
        layer: &'static str,
        declared: usize,
        actual_remaining: usize,
    },
    InvalidLayerVector {
        layer: &'static str,
        vector: u32,
    },
    InvalidDmpHeader,
    InvalidPropertyValueCount(usize),
    InvalidStartCode(u8),
    DuplicateFixtureId(u32),
    DuplicateCueId(u32),
    DuplicateUniverse(u16),
    UniverseNotRegistered(u16),
    FixturePatchOverlap {
        universe: u16,
        slot: u16,
    },
    InvalidConfig {
        field: &'static str,
        reason: &'static str,
    },
    InvalidCueOrder {
        previous_tick: u64,
        current_tick: u64,
    },
    InvalidTimestampRegression {
        previous_ms: u64,
        current_ms: u64,
    },
}

impl fmt::Display for SacnBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUniverse(u) => {
                write!(f, "无效的 sACN 宇宙编号：{u}，合法范围为 1..=63999")
            }
            Self::InvalidPriority(p) => {
                write!(f, "无效的 sACN 优先级：{p}，合法范围为 0..=200")
            }
            Self::InvalidSlotIndex(s) => {
                write!(f, "无效的 DMX 通道槽位：{s}，合法范围为 1..=512")
            }
            Self::InvalidSlotRange { start, count } => {
                write!(
                    f,
                    "DMX 通道区间越界：起始 {start}，长度 {count}，超出 512 上限"
                )
            }
            Self::InvalidActiveSlotCount(n) => {
                write!(f, "无效的有效槽位数量：{n}，合法范围为 1..=512")
            }
            Self::InvalidCidAllZero => write!(f, "无效的发送端 CID：不能为全零 16 字节"),
            Self::InvalidSourceNameLength(len) => {
                write!(f, "发送端名称长度超出限制：{len} 字节，最大允许 64 字节")
            }
            Self::InvalidSourceNameUtf8 => write!(f, "发送端名称包含非法 UTF-8 字节序列"),
            Self::InvalidPacketLength {
                required_min,
                actual,
            } => {
                write!(
                    f,
                    "sACN 数据包长度不足：至少需要 {required_min} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidPreambleOrPostamble {
                preamble,
                postamble,
            } => {
                write!(
                    f,
                    "sACN 根层前导或后导字段异常：preamble={preamble:#06x}，postamble={postamble:#06x}"
                )
            }
            Self::InvalidAcnIdentifier => write!(f, "sACN 根层 ACN 协议标识不匹配"),
            Self::InvalidLayerLength {
                layer,
                declared,
                actual_remaining,
            } => {
                write!(
                    f,
                    "sACN {layer} 声明长度 {declared} 与实际剩余长度 {actual_remaining} 不一致"
                )
            }
            Self::InvalidLayerVector { layer, vector } => {
                write!(f, "sACN {layer} Vector 字段不受支持：{vector:#010x}")
            }
            Self::InvalidDmpHeader => write!(f, "sACN DMP 层地址类型、起始地址或步长字段非法"),
            Self::InvalidPropertyValueCount(c) => {
                write!(f, "sACN DMP 属性值数量非法：{c}，合法范围为 1..=513")
            }
            Self::InvalidStartCode(sc) => {
                write!(f, "不支持的 DMX 起始码：{sc:#04x}，仅支持 0x00 或 0xDD")
            }
            Self::DuplicateFixtureId(id) => write!(f, "灯具 ID 重复注册：{id}"),
            Self::DuplicateCueId(id) => write!(f, "灯光 Cue ID 重复注册：{id}"),
            Self::DuplicateUniverse(u) => write!(f, "灯光宇宙重复注册：{u}"),
            Self::UniverseNotRegistered(u) => write!(f, "目标灯光宇宙尚未注册：{u}"),
            Self::FixturePatchOverlap { universe, slot } => {
                write!(f, "灯具地址配接冲突：宇宙 {universe} 槽位 {slot} 已被占用")
            }
            Self::InvalidConfig { field, reason } => {
                write!(f, "桥接配置项 {field} 非法：{reason}")
            }
            Self::InvalidCueOrder {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "Cue 时间轴顺序非法：当前 tick {current_tick} 小于前一条 {previous_tick}"
                )
            }
            Self::InvalidTimestampRegression {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "单调时钟回退：当前 {current_ms} ms 小于上次 {previous_ms} ms"
                )
            }
        }
    }
}

impl Error for SacnBridgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UniverseId(u16);

impl UniverseId {
    pub fn new(value: u16) -> Result<Self, SacnBridgeError> {
        if !(MIN_UNIVERSE..=MAX_UNIVERSE).contains(&value) {
            return Err(SacnBridgeError::InvalidUniverse(value));
        }
        Ok(Self(value))
    }

    pub fn value(self) -> u16 {
        self.0
    }

    pub fn multicast_ipv4(self) -> [u8; 4] {
        [239, 255, (self.0 >> 8) as u8, (self.0 & 0x00FF) as u8]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DmxSlot(u16);

impl DmxSlot {
    pub fn new(slot: u16) -> Result<Self, SacnBridgeError> {
        if slot == 0 || usize::from(slot) > DMX_SLOT_COUNT {
            return Err(SacnBridgeError::InvalidSlotIndex(slot));
        }
        Ok(Self(slot))
    }

    pub fn one_based(self) -> u16 {
        self.0
    }

    pub fn zero_based_index(self) -> usize {
        usize::from(self.0 - 1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotRange {
    pub start: DmxSlot,
    pub count: u16,
}

impl SlotRange {
    pub fn new(start: DmxSlot, count: u16) -> Result<Self, SacnBridgeError> {
        let end = u32::from(start.one_based()) + u32::from(count).saturating_sub(1);
        if count == 0 || end > DMX_SLOT_COUNT as u32 {
            return Err(SacnBridgeError::InvalidSlotRange {
                start: start.one_based(),
                count,
            });
        }
        Ok(Self { start, count })
    }

    pub fn end_inclusive(self) -> u16 {
        self.start.one_based() + self.count - 1
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start.one_based() <= other.end_inclusive()
            && other.start.one_based() <= self.end_inclusive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceCid([u8; CID_LEN]);

impl SourceCid {
    pub fn new(bytes: [u8; CID_LEN]) -> Result<Self, SacnBridgeError> {
        if bytes.iter().all(|b| *b == 0) {
            return Err(SacnBridgeError::InvalidCidAllZero);
        }
        Ok(Self(bytes))
    }

    pub fn from_seed(seed: u64) -> Self {
        let mut bytes = [0u8; CID_LEN];
        let h1 = fnv1a_step(FNV1A_OFFSET_BASIS, &seed.to_be_bytes());
        let h2 = fnv1a_step(h1, b"unbound-daw-sacn");
        bytes[0..8].copy_from_slice(&h1.to_be_bytes());
        bytes[8..16].copy_from_slice(&h2.to_be_bytes());
        if bytes.iter().all(|b| *b == 0) {
            bytes[15] = 1;
        }
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; CID_LEN] {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SacnPriority(u8);

impl SacnPriority {
    pub fn new(value: u8) -> Result<Self, SacnBridgeError> {
        if value > MAX_PRIORITY {
            return Err(SacnBridgeError::InvalidPriority(value));
        }
        Ok(Self(value))
    }

    pub fn default_priority() -> Self {
        Self(DEFAULT_PRIORITY)
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartCode {
    Dmx512Null,
    PerAddressPriority,
}

impl StartCode {
    pub fn from_byte(byte: u8) -> Result<Self, SacnBridgeError> {
        match byte {
            START_CODE_DMX => Ok(Self::Dmx512Null),
            START_CODE_PER_ADDRESS_PRIORITY => Ok(Self::PerAddressPriority),
            other => Err(SacnBridgeError::InvalidStartCode(other)),
        }
    }

    pub fn as_byte(self) -> u8 {
        match self {
            Self::Dmx512Null => START_CODE_DMX,
            Self::PerAddressPriority => START_CODE_PER_ADDRESS_PRIORITY,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketOptions {
    pub preview_data: bool,
    pub stream_terminated: bool,
    pub force_synchronization: bool,
}

impl PacketOptions {
    pub fn normal() -> Self {
        Self {
            preview_data: false,
            stream_terminated: false,
            force_synchronization: false,
        }
    }

    pub fn from_byte(byte: u8) -> Self {
        Self {
            preview_data: (byte & OPTION_PREVIEW_DATA) != 0,
            stream_terminated: (byte & OPTION_STREAM_TERMINATED) != 0,
            force_synchronization: (byte & OPTION_FORCE_SYNC) != 0,
        }
    }

    pub fn to_byte(self) -> u8 {
        let mut out = 0u8;
        if self.preview_data {
            out |= OPTION_PREVIEW_DATA;
        }
        if self.stream_terminated {
            out |= OPTION_STREAM_TERMINATED;
        }
        if self.force_synchronization {
            out |= OPTION_FORCE_SYNC;
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SacnDataPacket {
    pub cid: SourceCid,
    pub source_name: String,
    pub priority: SacnPriority,
    pub sync_address: u16,
    pub sequence: u8,
    pub options: PacketOptions,
    pub universe: UniverseId,
    pub start_code: StartCode,
    pub values: Vec<u8>,
}

impl SacnDataPacket {
    pub fn new(
        cid: SourceCid,
        source_name: String,
        priority: SacnPriority,
        sync_address: u16,
        sequence: u8,
        options: PacketOptions,
        universe: UniverseId,
        start_code: StartCode,
        values: Vec<u8>,
    ) -> Result<Self, SacnBridgeError> {
        if source_name.len() > SOURCE_NAME_LEN {
            return Err(SacnBridgeError::InvalidSourceNameLength(source_name.len()));
        }
        if values.is_empty() || values.len() > DMX_SLOT_COUNT {
            return Err(SacnBridgeError::InvalidActiveSlotCount(values.len()));
        }
        Ok(Self {
            cid,
            source_name,
            priority,
            sync_address,
            sequence,
            options,
            universe,
            start_code,
            values,
        })
    }
}

pub fn encode_data_packet(packet: &SacnDataPacket) -> Result<Vec<u8>, SacnBridgeError> {
    if packet.source_name.len() > SOURCE_NAME_LEN {
        return Err(SacnBridgeError::InvalidSourceNameLength(
            packet.source_name.len(),
        ));
    }
    if packet.values.is_empty() || packet.values.len() > DMX_SLOT_COUNT {
        return Err(SacnBridgeError::InvalidActiveSlotCount(packet.values.len()));
    }
    let prop_val_count = 1 + packet.values.len();
    let total_len = HEADER_LEN_BYTES + packet.values.len();
    let root_len = (total_len - 16) as u16;
    let framing_len = (total_len - 38) as u16;
    let dmp_len = (total_len - 115) as u16;

    let mut buf = Vec::with_capacity(total_len);
    buf.extend_from_slice(&ROOT_PREAMBLE_SIZE.to_be_bytes());
    buf.extend_from_slice(&ROOT_POSTAMBLE_SIZE.to_be_bytes());
    buf.extend_from_slice(&ACN_PACKET_ID);
    buf.extend_from_slice(&(0x7000 | root_len).to_be_bytes());
    buf.extend_from_slice(&ROOT_VECTOR_E131_DATA.to_be_bytes());
    buf.extend_from_slice(packet.cid.as_bytes());

    buf.extend_from_slice(&(0x7000 | framing_len).to_be_bytes());
    buf.extend_from_slice(&FRAMING_VECTOR_E131_DATA.to_be_bytes());
    let mut name_buf = [0u8; SOURCE_NAME_LEN];
    let name_bytes = packet.source_name.as_bytes();
    name_buf[..name_bytes.len()].copy_from_slice(name_bytes);
    buf.extend_from_slice(&name_buf);
    buf.push(packet.priority.value());
    buf.extend_from_slice(&packet.sync_address.to_be_bytes());
    buf.push(packet.sequence);
    buf.push(packet.options.to_byte());
    buf.extend_from_slice(&packet.universe.value().to_be_bytes());

    buf.extend_from_slice(&(0x7000 | dmp_len).to_be_bytes());
    buf.push(DMP_VECTOR_SET_PROPERTY);
    buf.push(DMP_ADDR_AND_DATA_TYPE);
    buf.extend_from_slice(&DMP_FIRST_PROPERTY_ADDR.to_be_bytes());
    buf.extend_from_slice(&DMP_ADDR_INCREMENT.to_be_bytes());
    buf.extend_from_slice(&(prop_val_count as u16).to_be_bytes());
    buf.push(packet.start_code.as_byte());
    buf.extend_from_slice(&packet.values);
    Ok(buf)
}

pub fn decode_data_packet(bytes: &[u8]) -> Result<SacnDataPacket, SacnBridgeError> {
    if bytes.len() < HEADER_LEN_BYTES {
        return Err(SacnBridgeError::InvalidPacketLength {
            required_min: HEADER_LEN_BYTES,
            actual: bytes.len(),
        });
    }
    let preamble = u16::from_be_bytes([bytes[0], bytes[1]]);
    let postamble = u16::from_be_bytes([bytes[2], bytes[3]]);
    if preamble != ROOT_PREAMBLE_SIZE || postamble != ROOT_POSTAMBLE_SIZE {
        return Err(SacnBridgeError::InvalidPreambleOrPostamble {
            preamble,
            postamble,
        });
    }
    if bytes[4..16] != ACN_PACKET_ID {
        return Err(SacnBridgeError::InvalidAcnIdentifier);
    }
    let root_fl = usize::from(u16::from_be_bytes([bytes[16], bytes[17]]) & 0x0FFF);
    let root_remaining = bytes.len() - 16;
    if root_fl != root_remaining {
        return Err(SacnBridgeError::InvalidLayerLength {
            layer: "Root",
            declared: root_fl,
            actual_remaining: root_remaining,
        });
    }
    let root_vec = u32::from_be_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
    if root_vec != ROOT_VECTOR_E131_DATA {
        return Err(SacnBridgeError::InvalidLayerVector {
            layer: "Root",
            vector: root_vec,
        });
    }
    let mut cid_bytes = [0u8; CID_LEN];
    cid_bytes.copy_from_slice(&bytes[22..38]);
    let cid = SourceCid::new(cid_bytes)?;

    let framing_fl = usize::from(u16::from_be_bytes([bytes[38], bytes[39]]) & 0x0FFF);
    let framing_remaining = bytes.len() - 38;
    if framing_fl != framing_remaining {
        return Err(SacnBridgeError::InvalidLayerLength {
            layer: "Framing",
            declared: framing_fl,
            actual_remaining: framing_remaining,
        });
    }
    let framing_vec = u32::from_be_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]);
    if framing_vec != FRAMING_VECTOR_E131_DATA {
        return Err(SacnBridgeError::InvalidLayerVector {
            layer: "Framing",
            vector: framing_vec,
        });
    }
    let raw_name = &bytes[44..108];
    let name_end = match raw_name.iter().position(|b| *b == 0) {
        Some(pos) => pos,
        None => SOURCE_NAME_LEN,
    };
    let source_name = core::str::from_utf8(&raw_name[..name_end])
        .map_err(|_| SacnBridgeError::InvalidSourceNameUtf8)?
        .to_string();
    let priority = SacnPriority::new(bytes[108])?;
    let sync_address = u16::from_be_bytes([bytes[109], bytes[110]]);
    let sequence = bytes[111];
    let options = PacketOptions::from_byte(bytes[112]);
    let universe = UniverseId::new(u16::from_be_bytes([bytes[113], bytes[114]]))?;

    let dmp_fl = usize::from(u16::from_be_bytes([bytes[115], bytes[116]]) & 0x0FFF);
    let dmp_remaining = bytes.len() - 115;
    if dmp_fl != dmp_remaining {
        return Err(SacnBridgeError::InvalidLayerLength {
            layer: "DMP",
            declared: dmp_fl,
            actual_remaining: dmp_remaining,
        });
    }
    if bytes[117] != DMP_VECTOR_SET_PROPERTY {
        return Err(SacnBridgeError::InvalidLayerVector {
            layer: "DMP",
            vector: u32::from(bytes[117]),
        });
    }
    let addr_data_type = bytes[118];
    let first_prop_addr = u16::from_be_bytes([bytes[119], bytes[120]]);
    let addr_inc = u16::from_be_bytes([bytes[121], bytes[122]]);
    if addr_data_type != DMP_ADDR_AND_DATA_TYPE
        || first_prop_addr != DMP_FIRST_PROPERTY_ADDR
        || addr_inc != DMP_ADDR_INCREMENT
    {
        return Err(SacnBridgeError::InvalidDmpHeader);
    }
    let prop_val_count = usize::from(u16::from_be_bytes([bytes[123], bytes[124]]));
    if prop_val_count == 0 || prop_val_count > DMX_SLOT_COUNT + 1 {
        return Err(SacnBridgeError::InvalidPropertyValueCount(prop_val_count));
    }
    let required_total = 125 + prop_val_count;
    if bytes.len() != required_total {
        return Err(SacnBridgeError::InvalidPacketLength {
            required_min: required_total,
            actual: bytes.len(),
        });
    }
    let start_code = StartCode::from_byte(bytes[125])?;
    let values = bytes[126..required_total].to_vec();
    if values.is_empty() {
        return Err(SacnBridgeError::InvalidActiveSlotCount(0));
    }
    Ok(SacnDataPacket {
        cid,
        source_name,
        priority,
        sync_address,
        sequence,
        options,
        universe,
        start_code,
        values,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceDecision {
    Accepted,
    DroppedOutOfOrder,
    AcceptedAfterGap,
}

pub fn evaluate_sequence_number(last: u8, incoming: u8) -> SequenceDecision {
    let diff = incoming as i16 - last as i16;
    if diff > -20 && diff <= 0 {
        SequenceDecision::DroppedOutOfOrder
    } else if diff == 1 || diff == -255 {
        SequenceDecision::Accepted
    } else {
        SequenceDecision::AcceptedAfterGap
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxUniverseFrame {
    pub slots: [u8; DMX_SLOT_COUNT],
    pub active_count: usize,
}

impl DmxUniverseFrame {
    pub fn blackout(active_count: usize) -> Result<Self, SacnBridgeError> {
        if active_count == 0 || active_count > DMX_SLOT_COUNT {
            return Err(SacnBridgeError::InvalidActiveSlotCount(active_count));
        }
        Ok(Self {
            slots: [0u8; DMX_SLOT_COUNT],
            active_count,
        })
    }

    pub fn from_slice(values: &[u8]) -> Result<Self, SacnBridgeError> {
        if values.is_empty() || values.len() > DMX_SLOT_COUNT {
            return Err(SacnBridgeError::InvalidActiveSlotCount(values.len()));
        }
        let mut slots = [0u8; DMX_SLOT_COUNT];
        slots[..values.len()].copy_from_slice(values);
        Ok(Self {
            slots,
            active_count: values.len(),
        })
    }

    pub fn get_slot(&self, slot: DmxSlot) -> u8 {
        self.slots[slot.zero_based_index()]
    }

    pub fn set_slot(&mut self, slot: DmxSlot, value: u8) {
        let idx = slot.zero_based_index();
        self.slots[idx] = value;
        if idx + 1 > self.active_count {
            self.active_count = idx + 1;
        }
    }

    pub fn active_slice(&self) -> &[u8] {
        &self.slots[..self.active_count]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergePolicy {
    Htp,
    Ltp,
    PriorityThenHtp,
    PriorityThenLtp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceStreamState {
    pub cid: SourceCid,
    pub source_name: String,
    pub priority: SacnPriority,
    pub last_sequence: u8,
    pub last_update_ms: u64,
    pub preview_data: bool,
    pub frame: DmxUniverseFrame,
    pub per_address_priority: Option<[u8; DMX_SLOT_COUNT]>,
}

#[derive(Debug, Clone)]
pub struct UniverseMerger {
    universe: UniverseId,
    policy: MergePolicy,
    ignore_preview: bool,
    enable_per_address_priority: bool,
    sources: BTreeMap<SourceCid, SourceStreamState>,
}

impl UniverseMerger {
    pub fn new(
        universe: UniverseId,
        policy: MergePolicy,
        ignore_preview: bool,
        enable_per_address_priority: bool,
    ) -> Self {
        Self {
            universe,
            policy,
            ignore_preview,
            enable_per_address_priority,
            sources: BTreeMap::new(),
        }
    }

    pub fn universe(&self) -> UniverseId {
        self.universe
    }

    pub fn active_source_count(&self) -> usize {
        self.sources.len()
    }

    pub fn ingest_packet(
        &mut self,
        packet: &SacnDataPacket,
        now_ms: u64,
    ) -> Result<SequenceDecision, SacnBridgeError> {
        if packet.universe != self.universe {
            return Err(SacnBridgeError::InvalidUniverse(packet.universe.value()));
        }
        if packet.options.stream_terminated {
            self.sources.remove(&packet.cid);
            return Ok(SequenceDecision::Accepted);
        }
        if self.ignore_preview && packet.options.preview_data {
            return Ok(SequenceDecision::DroppedOutOfOrder);
        }
        if let Some(existing) = self.sources.get_mut(&packet.cid) {
            let decision = evaluate_sequence_number(existing.last_sequence, packet.sequence);
            if decision == SequenceDecision::DroppedOutOfOrder {
                return Ok(decision);
            }
            existing.last_sequence = packet.sequence;
            existing.last_update_ms = now_ms;
            existing.priority = packet.priority;
            existing.preview_data = packet.options.preview_data;
            existing.source_name = packet.source_name.clone();
            match packet.start_code {
                StartCode::Dmx512Null => {
                    existing.frame = DmxUniverseFrame::from_slice(&packet.values)?;
                }
                StartCode::PerAddressPriority => {
                    let mut pap = [0u8; DMX_SLOT_COUNT];
                    let limit = packet.values.len().min(DMX_SLOT_COUNT);
                    pap[..limit].copy_from_slice(&packet.values[..limit]);
                    existing.per_address_priority = Some(pap);
                }
            }
            Ok(decision)
        } else {
            let (frame, pap) = match packet.start_code {
                StartCode::Dmx512Null => (DmxUniverseFrame::from_slice(&packet.values)?, None),
                StartCode::PerAddressPriority => {
                    let mut arr = [0u8; DMX_SLOT_COUNT];
                    let limit = packet.values.len().min(DMX_SLOT_COUNT);
                    arr[..limit].copy_from_slice(&packet.values[..limit]);
                    (DmxUniverseFrame::blackout(1)?, Some(arr))
                }
            };
            self.sources.insert(
                packet.cid,
                SourceStreamState {
                    cid: packet.cid,
                    source_name: packet.source_name.clone(),
                    priority: packet.priority,
                    last_sequence: packet.sequence,
                    last_update_ms: now_ms,
                    preview_data: packet.options.preview_data,
                    frame,
                    per_address_priority: pap,
                },
            );
            Ok(SequenceDecision::Accepted)
        }
    }

    pub fn prune_expired(&mut self, now_ms: u64, timeout_ms: u64) -> usize {
        let before = self.sources.len();
        self.sources
            .retain(|_, st| now_ms.saturating_sub(st.last_update_ms) <= timeout_ms);
        before - self.sources.len()
    }

    pub fn merge(&self) -> Result<DmxUniverseFrame, SacnBridgeError> {
        let mut active_len = 1usize;
        for st in self.sources.values() {
            if st.frame.active_count > active_len {
                active_len = st.frame.active_count;
            }
        }
        let mut out = DmxUniverseFrame::blackout(active_len)?;
        if self.sources.is_empty() {
            return Ok(out);
        }
        for idx in 0..active_len {
            let mut best_val = 0u8;
            let mut best_prio = 0u8;
            let mut best_ts = 0u64;
            let mut initialized = false;
            for st in self.sources.values() {
                let val = st.frame.slots[idx];
                let prio = if self.enable_per_address_priority {
                    match st.per_address_priority {
                        Some(pap) => pap[idx].min(MAX_PRIORITY),
                        None => st.priority.value(),
                    }
                } else {
                    st.priority.value()
                };
                if self.enable_per_address_priority
                    && prio == 0
                    && st.per_address_priority.is_some()
                {
                    continue;
                }
                if !initialized {
                    best_val = val;
                    best_prio = prio;
                    best_ts = st.last_update_ms;
                    initialized = true;
                    continue;
                }
                match self.policy {
                    MergePolicy::Htp => {
                        if val > best_val {
                            best_val = val;
                            best_ts = st.last_update_ms;
                        }
                    }
                    MergePolicy::Ltp => {
                        if st.last_update_ms >= best_ts {
                            best_val = val;
                            best_ts = st.last_update_ms;
                        }
                    }
                    MergePolicy::PriorityThenHtp => {
                        if prio > best_prio || (prio == best_prio && val > best_val) {
                            best_prio = prio;
                            best_val = val;
                            best_ts = st.last_update_ms;
                        }
                    }
                    MergePolicy::PriorityThenLtp => {
                        if prio > best_prio || (prio == best_prio && st.last_update_ms >= best_ts) {
                            best_prio = prio;
                            best_val = val;
                            best_ts = st.last_update_ms;
                        }
                    }
                }
            }
            out.slots[idx] = best_val;
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    EqualPowerApprox,
    EaseInOutQuadratic,
    SnapStart,
    SnapEnd,
}

impl FadeCurve {
    pub fn interpolate(self, start: u8, end: u8, progress_milli: u16) -> u8 {
        let p = u32::from(progress_milli.min(1000));
        if p == 0 {
            return match self {
                Self::SnapStart => end,
                _ => start,
            };
        }
        if p >= 1000 {
            return end;
        }
        let shaped = match self {
            Self::Linear => p,
            Self::SnapStart => 1000,
            Self::SnapEnd => 0,
            Self::EaseInOutQuadratic => {
                if p < 500 {
                    (2 * p * p) / 1000
                } else {
                    let inv = 1000 - p;
                    1000 - (2 * inv * inv) / 1000
                }
            }
            Self::EqualPowerApprox => {
                let inv = 1000 - p;
                let s = 1000u32.saturating_sub((inv * inv) / 1000);
                (s + p) / 2
            }
        };
        let s = i32::from(start);
        let e = i32::from(end);
        let delta = e - s;
        let result = s + (delta * shaped as i32 + if delta >= 0 { 500 } else { -500 }) / 1000;
        result.clamp(0, 255) as u8
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixturePatch {
    pub fixture_id: u32,
    pub name: String,
    pub universe: UniverseId,
    pub range: SlotRange,
    pub master_dimmer_offset: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CueTargetKey {
    pub universe: UniverseId,
    pub slot: DmxSlot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotCueTarget {
    pub universe: UniverseId,
    pub slot: DmxSlot,
    pub value: u8,
    pub dimmer_scaled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingCue {
    pub cue_id: u32,
    pub name: String,
    pub trigger_tick: u64,
    pub fade_duration_ms: u32,
    pub curve: FadeCurve,
    pub targets: Vec<SlotCueTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeConfig {
    pub cid: SourceCid,
    pub source_name: String,
    pub priority: SacnPriority,
    pub sync_address: u16,
    pub min_frame_interval_ms: u32,
    pub keepalive_interval_ms: u32,
    pub source_timeout_ms: u32,
    pub default_merge_policy: MergePolicy,
    pub preview_mode: bool,
}

impl BridgeConfig {
    pub fn validate(&self) -> Result<(), SacnBridgeError> {
        if self.source_name.is_empty() || self.source_name.len() > SOURCE_NAME_LEN {
            return Err(SacnBridgeError::InvalidSourceNameLength(
                self.source_name.len(),
            ));
        }
        if self.min_frame_interval_ms == 0 || self.min_frame_interval_ms > 1000 {
            return Err(SacnBridgeError::InvalidConfig {
                field: "min_frame_interval_ms",
                reason: "帧间隔必须在 1..=1000 毫秒之间",
            });
        }
        if self.keepalive_interval_ms < self.min_frame_interval_ms
            || self.keepalive_interval_ms > 5000
        {
            return Err(SacnBridgeError::InvalidConfig {
                field: "keepalive_interval_ms",
                reason: "保活间隔必须不小于帧间隔且不超过 5000 毫秒",
            });
        }
        if self.source_timeout_ms < self.keepalive_interval_ms {
            return Err(SacnBridgeError::InvalidConfig {
                field: "source_timeout_ms",
                reason: "源超时时间不得小于保活间隔",
            });
        }
        Ok(())
    }
}

pub fn stage_concert_preset(seed: u64) -> BridgeConfig {
    BridgeConfig {
        cid: SourceCid::from_seed(seed),
        source_name: "Unbound-DAW Live Concert".to_string(),
        priority: SacnPriority::default_priority(),
        sync_address: 0,
        min_frame_interval_ms: 22,
        keepalive_interval_ms: 850,
        source_timeout_ms: 2500,
        default_merge_policy: MergePolicy::PriorityThenHtp,
        preview_mode: false,
    }
}

pub fn theater_rehearsal_preset(seed: u64) -> BridgeConfig {
    BridgeConfig {
        cid: SourceCid::from_seed(seed),
        source_name: "Unbound-DAW Theater Preview".to_string(),
        priority: match SacnPriority::new(80) {
            Ok(v) => v,
            Err(_) => SacnPriority::default_priority(),
        },
        sync_address: 64000,
        min_frame_interval_ms: 25,
        keepalive_interval_ms: 900,
        source_timeout_ms: 2500,
        default_merge_policy: MergePolicy::PriorityThenLtp,
        preview_mode: true,
    }
}

pub fn club_synced_preset(seed: u64) -> BridgeConfig {
    BridgeConfig {
        cid: SourceCid::from_seed(seed),
        source_name: "Unbound-DAW Club Sync".to_string(),
        priority: match SacnPriority::new(120) {
            Ok(v) => v,
            Err(_) => SacnPriority::default_priority(),
        },
        sync_address: 0,
        min_frame_interval_ms: 20,
        keepalive_interval_ms: 800,
        source_timeout_ms: 2000,
        default_merge_policy: MergePolicy::Htp,
        preview_mode: false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ActiveFade {
    start_value: u8,
    end_value: u8,
    start_ms: u64,
    duration_ms: u32,
    curve: FadeCurve,
    dimmer_scaled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UniverseOutputState {
    universe: UniverseId,
    frame: DmxUniverseFrame,
    scaled_slots: BTreeSet<DmxSlot>,
    sequence: u8,
    last_tx_ms: Option<u64>,
    dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeAuditReport {
    pub universe_count: usize,
    pub fixture_count: usize,
    pub cue_count: usize,
    pub active_fade_count: usize,
    pub dirty_universe_count: usize,
    pub packets_emitted: u64,
    pub blackout_active: bool,
    pub grand_master: u8,
    pub fingerprint: u64,
}

#[derive(Debug, Clone)]
pub struct LightingCueBridge {
    config: BridgeConfig,
    universes: BTreeMap<UniverseId, UniverseOutputState>,
    fixtures: BTreeMap<u32, FixturePatch>,
    cues: Vec<LightingCue>,
    cue_ids: BTreeSet<u32>,
    active_fades: BTreeMap<CueTargetKey, ActiveFade>,
    grand_master: u8,
    blackout: bool,
    last_now_ms: u64,
    next_cue_cursor: usize,
    packets_emitted: u64,
}

impl LightingCueBridge {
    pub fn new(config: BridgeConfig) -> Result<Self, SacnBridgeError> {
        config.validate()?;
        Ok(Self {
            config,
            universes: BTreeMap::new(),
            fixtures: BTreeMap::new(),
            cues: Vec::new(),
            cue_ids: BTreeSet::new(),
            active_fades: BTreeMap::new(),
            grand_master: 255,
            blackout: false,
            last_now_ms: 0,
            next_cue_cursor: 0,
            packets_emitted: 0,
        })
    }

    pub fn register_universe(
        &mut self,
        universe: UniverseId,
        active_slots: usize,
    ) -> Result<(), SacnBridgeError> {
        if self.universes.contains_key(&universe) {
            return Err(SacnBridgeError::DuplicateUniverse(universe.value()));
        }
        let frame = DmxUniverseFrame::blackout(active_slots)?;
        self.universes.insert(
            universe,
            UniverseOutputState {
                universe,
                frame,
                scaled_slots: BTreeSet::new(),
                sequence: 0,
                last_tx_ms: None,
                dirty: true,
            },
        );
        Ok(())
    }

    pub fn register_fixture(&mut self, patch: FixturePatch) -> Result<(), SacnBridgeError> {
        if !self.universes.contains_key(&patch.universe) {
            return Err(SacnBridgeError::UniverseNotRegistered(
                patch.universe.value(),
            ));
        }
        if self.fixtures.contains_key(&patch.fixture_id) {
            return Err(SacnBridgeError::DuplicateFixtureId(patch.fixture_id));
        }
        for existing in self.fixtures.values() {
            if existing.universe == patch.universe && existing.range.overlaps(patch.range) {
                let overlap_slot = existing
                    .range
                    .start
                    .one_based()
                    .max(patch.range.start.one_based());
                return Err(SacnBridgeError::FixturePatchOverlap {
                    universe: patch.universe.value(),
                    slot: overlap_slot,
                });
            }
        }
        self.fixtures.insert(patch.fixture_id, patch);
        Ok(())
    }

    pub fn append_cue(&mut self, cue: LightingCue) -> Result<(), SacnBridgeError> {
        if self.cue_ids.contains(&cue.cue_id) {
            return Err(SacnBridgeError::DuplicateCueId(cue.cue_id));
        }
        if let Some(last) = self.cues.last()
            && cue.trigger_tick < last.trigger_tick
        {
            return Err(SacnBridgeError::InvalidCueOrder {
                previous_tick: last.trigger_tick,
                current_tick: cue.trigger_tick,
            });
        }
        for target in &cue.targets {
            if !self.universes.contains_key(&target.universe) {
                return Err(SacnBridgeError::UniverseNotRegistered(
                    target.universe.value(),
                ));
            }
        }
        self.cue_ids.insert(cue.cue_id);
        self.cues.push(cue);
        Ok(())
    }

    pub fn set_grand_master(&mut self, level: u8) {
        if self.grand_master != level {
            self.grand_master = level;
            for state in self.universes.values_mut() {
                state.dirty = true;
            }
        }
    }

    pub fn set_blackout(&mut self, enabled: bool) {
        if self.blackout != enabled {
            self.blackout = enabled;
            for state in self.universes.values_mut() {
                state.dirty = true;
            }
        }
    }

    pub fn advance_to(&mut self, current_tick: u64, now_ms: u64) -> Result<usize, SacnBridgeError> {
        if now_ms < self.last_now_ms {
            return Err(SacnBridgeError::InvalidTimestampRegression {
                previous_ms: self.last_now_ms,
                current_ms: now_ms,
            });
        }
        self.last_now_ms = now_ms;
        let mut triggered = 0usize;
        while self.next_cue_cursor < self.cues.len()
            && self.cues[self.next_cue_cursor].trigger_tick <= current_tick
        {
            let cue = self.cues[self.next_cue_cursor].clone();
            self.fire_cue(&cue, now_ms);
            self.next_cue_cursor += 1;
            triggered += 1;
        }
        self.evaluate_active_fades(now_ms);
        Ok(triggered)
    }

    pub fn seek_to_tick(
        &mut self,
        target_tick: u64,
        now_ms: u64,
    ) -> Result<usize, SacnBridgeError> {
        if now_ms < self.last_now_ms {
            return Err(SacnBridgeError::InvalidTimestampRegression {
                previous_ms: self.last_now_ms,
                current_ms: now_ms,
            });
        }
        self.last_now_ms = now_ms;
        self.active_fades.clear();
        for state in self.universes.values_mut() {
            state.frame.slots = [0u8; DMX_SLOT_COUNT];
            state.scaled_slots.clear();
            state.dirty = true;
        }
        let mut applied = 0usize;
        self.next_cue_cursor = 0;
        while self.next_cue_cursor < self.cues.len()
            && self.cues[self.next_cue_cursor].trigger_tick <= target_tick
        {
            let cue = &self.cues[self.next_cue_cursor];
            for target in &cue.targets {
                if let Some(state) = self.universes.get_mut(&target.universe) {
                    state.frame.set_slot(target.slot, target.value);
                    if target.dimmer_scaled {
                        state.scaled_slots.insert(target.slot);
                    } else {
                        state.scaled_slots.remove(&target.slot);
                    }
                    state.dirty = true;
                }
            }
            self.next_cue_cursor += 1;
            applied += 1;
        }
        Ok(applied)
    }

    fn fire_cue(&mut self, cue: &LightingCue, now_ms: u64) {
        for target in &cue.targets {
            let key = CueTargetKey {
                universe: target.universe,
                slot: target.slot,
            };
            let current_value = match self.universes.get(&target.universe) {
                Some(s) => s.frame.get_slot(target.slot),
                None => 0,
            };
            if let Some(state) = self.universes.get_mut(&target.universe) {
                if target.dimmer_scaled {
                    state.scaled_slots.insert(target.slot);
                } else {
                    state.scaled_slots.remove(&target.slot);
                }
                if cue.fade_duration_ms == 0 {
                    state.frame.set_slot(target.slot, target.value);
                    state.dirty = true;
                    self.active_fades.remove(&key);
                } else {
                    self.active_fades.insert(
                        key,
                        ActiveFade {
                            start_value: current_value,
                            end_value: target.value,
                            start_ms: now_ms,
                            duration_ms: cue.fade_duration_ms,
                            curve: cue.curve,
                            dimmer_scaled: target.dimmer_scaled,
                        },
                    );
                }
            }
        }
    }

    fn evaluate_active_fades(&mut self, now_ms: u64) {
        let mut finished = Vec::new();
        for (key, fade) in &self.active_fades {
            let elapsed = now_ms.saturating_sub(fade.start_ms);
            let progress_milli = if fade.duration_ms == 0 {
                1000
            } else {
                ((elapsed.saturating_mul(1000)) / u64::from(fade.duration_ms)).min(1000) as u16
            };
            let next_value =
                fade.curve
                    .interpolate(fade.start_value, fade.end_value, progress_milli);
            if let Some(state) = self.universes.get_mut(&key.universe) {
                let prev = state.frame.get_slot(key.slot);
                if prev != next_value {
                    state.frame.set_slot(key.slot, next_value);
                    state.dirty = true;
                }
                if fade.dimmer_scaled {
                    state.scaled_slots.insert(key.slot);
                }
            }
            if progress_milli >= 1000 {
                finished.push(*key);
            }
        }
        for key in finished {
            self.active_fades.remove(&key);
        }
    }

    pub fn build_tx_packets(
        &mut self,
        now_ms: u64,
    ) -> Result<Vec<SacnDataPacket>, SacnBridgeError> {
        if now_ms < self.last_now_ms {
            return Err(SacnBridgeError::InvalidTimestampRegression {
                previous_ms: self.last_now_ms,
                current_ms: now_ms,
            });
        }
        self.last_now_ms = now_ms;
        let min_interval = u64::from(self.config.min_frame_interval_ms);
        let keepalive = u64::from(self.config.keepalive_interval_ms);
        let options = PacketOptions {
            preview_data: self.config.preview_mode,
            stream_terminated: false,
            force_synchronization: self.config.sync_address != 0,
        };
        let mut packets = Vec::new();
        for state in self.universes.values_mut() {
            let should_send = match state.last_tx_ms {
                None => true,
                Some(last) => {
                    let elapsed = now_ms.saturating_sub(last);
                    (state.dirty && elapsed >= min_interval) || elapsed >= keepalive
                }
            };
            if !should_send {
                continue;
            }
            let mut values = state.frame.active_slice().to_vec();
            if self.blackout {
                for v in &mut values {
                    *v = 0;
                }
            } else if self.grand_master < 255 {
                for slot in &state.scaled_slots {
                    let idx = slot.zero_based_index();
                    if idx < values.len() {
                        let scaled =
                            ((u16::from(values[idx]) * u16::from(self.grand_master)) + 127) / 255;
                        values[idx] = scaled.min(255) as u8;
                    }
                }
            }
            let pkt = SacnDataPacket::new(
                self.config.cid,
                self.config.source_name.clone(),
                self.config.priority,
                self.config.sync_address,
                state.sequence,
                options,
                state.universe,
                StartCode::Dmx512Null,
                values,
            )?;
            state.sequence = state.sequence.wrapping_add(1);
            state.last_tx_ms = Some(now_ms);
            state.dirty = false;
            self.packets_emitted = self.packets_emitted.saturating_add(1);
            packets.push(pkt);
        }
        Ok(packets)
    }

    pub fn build_termination_packets(&mut self) -> Result<Vec<SacnDataPacket>, SacnBridgeError> {
        let options = PacketOptions {
            preview_data: self.config.preview_mode,
            stream_terminated: true,
            force_synchronization: false,
        };
        let mut packets = Vec::new();
        for state in self.universes.values_mut() {
            let pkt = SacnDataPacket::new(
                self.config.cid,
                self.config.source_name.clone(),
                self.config.priority,
                self.config.sync_address,
                state.sequence,
                options,
                state.universe,
                StartCode::Dmx512Null,
                vec![0u8; state.frame.active_count],
            )?;
            state.sequence = state.sequence.wrapping_add(1);
            self.packets_emitted = self.packets_emitted.saturating_add(1);
            packets.push(pkt);
        }
        Ok(packets)
    }

    pub fn universe_slot_value(&self, universe: UniverseId, slot: DmxSlot) -> Option<u8> {
        self.universes
            .get(&universe)
            .map(|state| state.frame.get_slot(slot))
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_step(hash, self.config.cid.as_bytes());
        hash = fnv1a_step(hash, &[self.grand_master, u8::from(self.blackout)]);
        for (uid, state) in &self.universes {
            hash = fnv1a_step(hash, &uid.value().to_be_bytes());
            hash = fnv1a_step(hash, state.frame.active_slice());
            hash = fnv1a_step(hash, &[state.sequence, u8::from(state.dirty)]);
        }
        hash
    }

    pub fn audit_report(&self) -> BridgeAuditReport {
        let dirty_universe_count = self.universes.values().filter(|u| u.dirty).count();
        BridgeAuditReport {
            universe_count: self.universes.len(),
            fixture_count: self.fixtures.len(),
            cue_count: self.cues.len(),
            active_fade_count: self.active_fades.len(),
            dirty_universe_count,
            packets_emitted: self.packets_emitted,
            blackout_active: self.blackout,
            grand_master: self.grand_master,
            fingerprint: self.state_fingerprint(),
        }
    }
}

fn fnv1a_step(mut hash: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
