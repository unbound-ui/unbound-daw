use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const MCU_FADER_RAW_MAX: u16 = 16_383;
pub const MCU_DEFAULT_BANK_SIZE: usize = 8;
pub const DEFAULT_ECHO_SUPPRESSION_MS: u64 = 120;
pub const DEFAULT_MIN_DB: f64 = -120.0;
pub const DEFAULT_MAX_DB: f64 = 12.0;
pub const DEFAULT_UNITY_DB: f64 = 0.0;
pub const DENORMAL_FLUSH_THRESHOLD: f64 = 1e-24;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcaLinkMode {
    AdditiveDb,
    RelativeOffset,
}

impl VcaLinkMode {
    fn tag(self) -> u8 {
        match self {
            Self::AdditiveDb => 1,
            Self::RelativeOffset => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueSource {
    BaseStatic,
    VcaLinked,
    TouchOverride,
}

impl ValueSource {
    fn tag(self) -> u8 {
        match self {
            Self::BaseStatic => 1,
            Self::VcaLinked => 2,
            Self::TouchOverride => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum VcaLinkError {
    InvalidBounds {
        min_db: f64,
        max_db: f64,
    },
    NonFiniteValue {
        field: &'static str,
    },
    InvalidBankSize {
        bank_size: usize,
    },
    PageOutOfRange {
        page_index: usize,
        total_pages: usize,
    },
    DuplicateChannel {
        channel_id: u32,
    },
    DuplicateVcaGroup {
        vca_id: u32,
    },
    EmptyLabel {
        kind: &'static str,
        id: u32,
    },
    MissingMemberChannel {
        vca_id: u32,
        channel_id: u32,
    },
    InvalidRaw14Bit {
        value: u16,
    },
    MissingVcaGroup {
        vca_id: u32,
    },
    MissingChannel {
        channel_id: u32,
    },
}

impl fmt::Display for VcaLinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBounds { min_db, max_db } => {
                write!(
                    f,
                    "推子分贝边界无效：最小值 {min_db:.2} dB 必须严格小于最大值 {max_db:.2} dB"
                )
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidBankSize { bank_size } => {
                write!(f, "推子 Bank 页大小无效：{bank_size}，必须大于 0")
            }
            Self::PageOutOfRange {
                page_index,
                total_pages,
            } => {
                write!(
                    f,
                    "推子 Bank 页码越界：请求第 {page_index} 页，总页数为 {total_pages}"
                )
            }
            Self::DuplicateChannel { channel_id } => {
                write!(f, "通道编号重复：{channel_id}")
            }
            Self::DuplicateVcaGroup { vca_id } => {
                write!(f, "VCA 组编号重复：{vca_id}")
            }
            Self::EmptyLabel { kind, id } => {
                write!(f, "{kind} 编号 {id} 的名称不能为空")
            }
            Self::MissingMemberChannel { vca_id, channel_id } => {
                write!(f, "VCA 组 {vca_id} 引用了不存在的成员通道 {channel_id}")
            }
            Self::InvalidRaw14Bit { value } => {
                write!(
                    f,
                    "14 位硬件推子采样值越界：{value}，允许范围为 0..={MCU_FADER_RAW_MAX}"
                )
            }
            Self::MissingVcaGroup { vca_id } => {
                write!(f, "未找到指定的 VCA 组：{vca_id}")
            }
            Self::MissingChannel { channel_id } => {
                write!(f, "未找到指定的通道：{channel_id}")
            }
        }
    }
}

impl Error for VcaLinkError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderBoundsDb {
    pub min_db: f64,
    pub max_db: f64,
    pub unity_db: f64,
}

impl Default for FaderBoundsDb {
    fn default() -> Self {
        Self {
            min_db: DEFAULT_MIN_DB,
            max_db: DEFAULT_MAX_DB,
            unity_db: DEFAULT_UNITY_DB,
        }
    }
}

impl FaderBoundsDb {
    pub fn validate(&self) -> Result<(), VcaLinkError> {
        let min_db = sanitize_finite_db(self.min_db, "min_db")?;
        let max_db = sanitize_finite_db(self.max_db, "max_db")?;
        let unity_db = sanitize_finite_db(self.unity_db, "unity_db")?;
        if min_db >= max_db || unity_db < min_db || unity_db > max_db {
            return Err(VcaLinkError::InvalidBounds { min_db, max_db });
        }
        Ok(())
    }

    pub fn clamp_with_overflow(&self, db: f64) -> (f64, bool, f64) {
        let flushed = flush_denormal(db);
        if flushed < self.min_db {
            (self.min_db, true, flushed - self.min_db)
        } else if flushed > self.max_db {
            (self.max_db, true, flushed - self.max_db)
        } else {
            (flushed, false, 0.0)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStripSpec {
    pub channel_id: u32,
    pub label: String,
    pub base_db: f64,
    pub muted: bool,
    pub is_touched: bool,
    pub last_hw_input_ms: Option<u64>,
    pub raw_14bit_fader: u16,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaGroupSpec {
    pub vca_id: u32,
    pub name: String,
    pub master_db: f64,
    pub mute_linked: bool,
    pub master_muted: bool,
    pub mode: VcaLinkMode,
    pub member_channel_ids: BTreeSet<u32>,
    pub relative_offsets_db: BTreeMap<u32, f64>,
    pub touch_override_active: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderBankConfig {
    pub bank_size: usize,
    pub page_index: usize,
    pub echo_suppression_ms: u64,
    pub bounds: FaderBoundsDb,
}

impl Default for FaderBankConfig {
    fn default() -> Self {
        Self {
            bank_size: MCU_DEFAULT_BANK_SIZE,
            page_index: 0,
            echo_suppression_ms: DEFAULT_ECHO_SUPPRESSION_MS,
            bounds: FaderBoundsDb::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedChannelOutput {
    pub channel_id: u32,
    pub effective_db: f64,
    pub base_db: f64,
    pub vca_delta_db: f64,
    pub clamped: bool,
    pub overflow_db: f64,
    pub muted: bool,
    pub touch_override: bool,
    pub suppressed_motor_feedback: bool,
    pub source: ValueSource,
    pub normalized_fader: f64,
    pub raw_14bit_fader: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BankSlotMapping {
    pub slot_index: usize,
    pub channel_id: Option<u32>,
    pub label: String,
    pub effective_db: f64,
    pub raw_14bit_fader: u16,
    pub is_touched: bool,
    pub motor_feedback_allowed: bool,
    pub source: ValueSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlSurfaceLinkPlan {
    pub channels: BTreeMap<u32, ResolvedChannelOutput>,
    pub bank_slots: Vec<BankSlotMapping>,
    pub page_index: usize,
    pub total_pages: usize,
    pub total_channels: usize,
    pub overflow_count: usize,
    pub touch_override_count: usize,
    pub suppressed_feedback_count: usize,
    pub digest_fnv1a64: u64,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlSurfaceVcaMatrix {
    pub channels: BTreeMap<u32, ChannelStripSpec>,
    pub vca_groups: BTreeMap<u32, VcaGroupSpec>,
    pub bank: FaderBankConfig,
}

impl ControlSurfaceVcaMatrix {
    pub fn new(bank: FaderBankConfig) -> Self {
        Self {
            channels: BTreeMap::new(),
            vca_groups: BTreeMap::new(),
            bank,
        }
    }

    pub fn register_channel(&mut self, channel: ChannelStripSpec) -> Result<(), VcaLinkError> {
        if channel.label.trim().is_empty() {
            return Err(VcaLinkError::EmptyLabel {
                kind: "通道",
                id: channel.channel_id,
            });
        }
        if channel.raw_14bit_fader > MCU_FADER_RAW_MAX {
            return Err(VcaLinkError::InvalidRaw14Bit {
                value: channel.raw_14bit_fader,
            });
        }
        sanitize_finite_db(channel.base_db, "base_db")?;
        if self.channels.contains_key(&channel.channel_id) {
            return Err(VcaLinkError::DuplicateChannel {
                channel_id: channel.channel_id,
            });
        }
        self.channels.insert(channel.channel_id, channel);
        Ok(())
    }

    pub fn register_vca_group(&mut self, group: VcaGroupSpec) -> Result<(), VcaLinkError> {
        if group.name.trim().is_empty() {
            return Err(VcaLinkError::EmptyLabel {
                kind: "VCA 组",
                id: group.vca_id,
            });
        }
        sanitize_finite_db(group.master_db, "master_db")?;
        for (&channel_id, &offset_db) in &group.relative_offsets_db {
            sanitize_finite_db(offset_db, "relative_offset_db")?;
            if !self.channels.contains_key(&channel_id) {
                return Err(VcaLinkError::MissingMemberChannel {
                    vca_id: group.vca_id,
                    channel_id,
                });
            }
        }
        for &channel_id in &group.member_channel_ids {
            if !self.channels.contains_key(&channel_id) {
                return Err(VcaLinkError::MissingMemberChannel {
                    vca_id: group.vca_id,
                    channel_id,
                });
            }
        }
        if self.vca_groups.contains_key(&group.vca_id) {
            return Err(VcaLinkError::DuplicateVcaGroup {
                vca_id: group.vca_id,
            });
        }
        self.vca_groups.insert(group.vca_id, group);
        Ok(())
    }

    pub fn apply_master_touch_move(
        &mut self,
        vca_id: u32,
        new_master_db: f64,
    ) -> Result<(), VcaLinkError> {
        self.bank.bounds.validate()?;
        let clean_db = sanitize_finite_db(new_master_db, "new_master_db")?;
        let (clamped_db, _, _) = self.bank.bounds.clamp_with_overflow(clean_db);
        let group = self
            .vca_groups
            .get_mut(&vca_id)
            .ok_or(VcaLinkError::MissingVcaGroup { vca_id })?;
        group.master_db = clamped_db;
        group.touch_override_active = true;
        Ok(())
    }

    pub fn apply_slave_touch_override(
        &mut self,
        channel_id: u32,
        raw_14bit: u16,
        touched: bool,
        timestamp_ms: u64,
    ) -> Result<(), VcaLinkError> {
        self.bank.bounds.validate()?;
        let db = raw14_to_db(raw_14bit, &self.bank.bounds)?;
        let channel = self
            .channels
            .get_mut(&channel_id)
            .ok_or(VcaLinkError::MissingChannel { channel_id })?;
        channel.raw_14bit_fader = raw_14bit;
        channel.base_db = db;
        channel.is_touched = touched;
        channel.last_hw_input_ms = Some(timestamp_ms);
        Ok(())
    }

    pub fn page_channel_range(
        total_channels: usize,
        bank_size: usize,
        page_index: usize,
    ) -> Result<(usize, usize, usize), VcaLinkError> {
        if bank_size == 0 {
            return Err(VcaLinkError::InvalidBankSize { bank_size });
        }
        let total_pages = if total_channels == 0 {
            1
        } else {
            total_channels.div_ceil(bank_size)
        };
        if page_index >= total_pages {
            return Err(VcaLinkError::PageOutOfRange {
                page_index,
                total_pages,
            });
        }
        let start = page_index * bank_size;
        let end = (start + bank_size).min(total_channels);
        Ok((start, end, total_pages))
    }

    pub fn validate_and_resolve(
        &self,
        now_ms: u64,
    ) -> Result<ControlSurfaceLinkPlan, VcaLinkError> {
        self.bank.bounds.validate()?;
        let total_channels = self.channels.len();
        let (start_idx, end_idx, total_pages) =
            Self::page_channel_range(total_channels, self.bank.bank_size, self.bank.page_index)?;

        for group in self.vca_groups.values() {
            if group.name.trim().is_empty() {
                return Err(VcaLinkError::EmptyLabel {
                    kind: "VCA 组",
                    id: group.vca_id,
                });
            }
            sanitize_finite_db(group.master_db, "master_db")?;
            for &member_id in &group.member_channel_ids {
                if !self.channels.contains_key(&member_id) {
                    return Err(VcaLinkError::MissingMemberChannel {
                        vca_id: group.vca_id,
                        channel_id: member_id,
                    });
                }
            }
            for (&member_id, &offset_db) in &group.relative_offsets_db {
                sanitize_finite_db(offset_db, "relative_offset_db")?;
                if !self.channels.contains_key(&member_id) {
                    return Err(VcaLinkError::MissingMemberChannel {
                        vca_id: group.vca_id,
                        channel_id: member_id,
                    });
                }
            }
        }

        let mut resolved = BTreeMap::new();
        let mut overflow_count = 0usize;
        let mut touch_override_count = 0usize;
        let mut suppressed_feedback_count = 0usize;

        for (&channel_id, ch) in &self.channels {
            if ch.label.trim().is_empty() {
                return Err(VcaLinkError::EmptyLabel {
                    kind: "通道",
                    id: channel_id,
                });
            }
            if ch.raw_14bit_fader > MCU_FADER_RAW_MAX {
                return Err(VcaLinkError::InvalidRaw14Bit {
                    value: ch.raw_14bit_fader,
                });
            }
            let base_db = sanitize_finite_db(ch.base_db, "base_db")?;
            let in_echo_window = ch.last_hw_input_ms.is_some_and(|last_ms| {
                now_ms >= last_ms && now_ms - last_ms <= self.bank.echo_suppression_ms
            });
            let suppressed_motor_feedback = ch.is_touched || in_echo_window;
            if suppressed_motor_feedback {
                suppressed_feedback_count += 1;
            }

            let mut vca_delta_db = 0.0;
            let mut vca_muted = false;
            let mut has_vca_link = false;
            let mut master_touch_active = false;

            if ch.enabled {
                for group in self.vca_groups.values() {
                    if !group.enabled || !group.member_channel_ids.contains(&channel_id) {
                        continue;
                    }
                    has_vca_link = true;
                    let master_db = sanitize_finite_db(group.master_db, "master_db")?;
                    let delta = match group.mode {
                        VcaLinkMode::AdditiveDb => master_db - self.bank.bounds.unity_db,
                        VcaLinkMode::RelativeOffset => {
                            let offset = group
                                .relative_offsets_db
                                .get(&channel_id)
                                .copied()
                                .unwrap_or(0.0);
                            (master_db - self.bank.bounds.unity_db)
                                + sanitize_finite_db(offset, "relative_offset_db")?
                        }
                    };
                    vca_delta_db += delta;
                    if group.mute_linked && group.master_muted {
                        vca_muted = true;
                    }
                    if group.touch_override_active {
                        master_touch_active = true;
                    }
                }
            }

            let (raw_candidate_db, source, touch_override) = if ch.is_touched {
                touch_override_count += 1;
                (base_db, ValueSource::TouchOverride, true)
            } else if has_vca_link {
                let src = if master_touch_active {
                    touch_override_count += 1;
                    ValueSource::TouchOverride
                } else {
                    ValueSource::VcaLinked
                };
                (base_db + vca_delta_db, src, master_touch_active)
            } else {
                (base_db, ValueSource::BaseStatic, false)
            };

            let (effective_db, clamped, overflow_db) =
                self.bank.bounds.clamp_with_overflow(raw_candidate_db);
            if clamped {
                overflow_count += 1;
            }
            let normalized_fader = db_to_normalized(effective_db, &self.bank.bounds)?;
            let raw_14bit_fader = db_to_raw14(effective_db, &self.bank.bounds)?;

            resolved.insert(
                channel_id,
                ResolvedChannelOutput {
                    channel_id,
                    effective_db,
                    base_db,
                    vca_delta_db: if ch.is_touched {
                        0.0
                    } else {
                        flush_denormal(vca_delta_db)
                    },
                    clamped,
                    overflow_db,
                    muted: ch.muted || vca_muted,
                    touch_override,
                    suppressed_motor_feedback,
                    source,
                    normalized_fader,
                    raw_14bit_fader,
                },
            );
        }

        let ordered_ids: Vec<u32> = self.channels.keys().copied().collect();
        let mut bank_slots = Vec::with_capacity(self.bank.bank_size);
        for slot_index in 0..self.bank.bank_size {
            let absolute_idx = start_idx + slot_index;
            if absolute_idx < end_idx {
                let channel_id = ordered_ids[absolute_idx];
                if let (Some(spec), Some(out)) =
                    (self.channels.get(&channel_id), resolved.get(&channel_id))
                {
                    bank_slots.push(BankSlotMapping {
                        slot_index,
                        channel_id: Some(channel_id),
                        label: spec.label.clone(),
                        effective_db: out.effective_db,
                        raw_14bit_fader: out.raw_14bit_fader,
                        is_touched: spec.is_touched,
                        motor_feedback_allowed: !out.suppressed_motor_feedback,
                        source: out.source,
                    });
                }
            } else {
                bank_slots.push(BankSlotMapping {
                    slot_index,
                    channel_id: None,
                    label: String::new(),
                    effective_db: self.bank.bounds.min_db,
                    raw_14bit_fader: 0,
                    is_touched: false,
                    motor_feedback_allowed: false,
                    source: ValueSource::BaseStatic,
                });
            }
        }

        let digest_fnv1a64 = fnv1a64_digest(&resolved, &bank_slots, self.bank.page_index);
        let digest_hex = format!("{digest_fnv1a64:016x}");

        Ok(ControlSurfaceLinkPlan {
            channels: resolved,
            bank_slots,
            page_index: self.bank.page_index,
            total_pages,
            total_channels,
            overflow_count,
            touch_override_count,
            suppressed_feedback_count,
            digest_fnv1a64,
            digest_hex,
        })
    }
}

pub fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn sanitize_finite_db(value: f64, field: &'static str) -> Result<f64, VcaLinkError> {
    if !value.is_finite() {
        return Err(VcaLinkError::NonFiniteValue { field });
    }
    Ok(flush_denormal(value))
}

pub fn db_to_normalized(db: f64, bounds: &FaderBoundsDb) -> Result<f64, VcaLinkError> {
    bounds.validate()?;
    let clean = sanitize_finite_db(db, "db")?;
    let (clamped, _, _) = bounds.clamp_with_overflow(clean);
    let span = bounds.max_db - bounds.min_db;
    let norm = ((clamped - bounds.min_db) / span).clamp(0.0, 1.0);
    Ok(flush_denormal(norm))
}

pub fn normalized_to_db(normalized: f64, bounds: &FaderBoundsDb) -> Result<f64, VcaLinkError> {
    bounds.validate()?;
    let clean = sanitize_finite_db(normalized, "normalized")?.clamp(0.0, 1.0);
    let span = bounds.max_db - bounds.min_db;
    Ok(flush_denormal(bounds.min_db + clean * span))
}

pub fn db_to_raw14(db: f64, bounds: &FaderBoundsDb) -> Result<u16, VcaLinkError> {
    let norm = db_to_normalized(db, bounds)?;
    let scaled = (norm * f64::from(MCU_FADER_RAW_MAX)).round();
    Ok(scaled.clamp(0.0, f64::from(MCU_FADER_RAW_MAX)) as u16)
}

pub fn raw14_to_db(raw: u16, bounds: &FaderBoundsDb) -> Result<f64, VcaLinkError> {
    if raw > MCU_FADER_RAW_MAX {
        return Err(VcaLinkError::InvalidRaw14Bit { value: raw });
    }
    let norm = f64::from(raw) / f64::from(MCU_FADER_RAW_MAX);
    normalized_to_db(norm, bounds)
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

pub fn fnv1a64_digest(
    channels: &BTreeMap<u32, ResolvedChannelOutput>,
    bank_slots: &[BankSlotMapping],
    page_index: usize,
) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    fnv1a_update(&mut hash, &(page_index as u64).to_le_bytes());
    fnv1a_update(&mut hash, &(channels.len() as u64).to_le_bytes());
    for (&id, out) in channels {
        fnv1a_update(&mut hash, &id.to_le_bytes());
        fnv1a_update(&mut hash, &out.effective_db.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &out.vca_delta_db.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &[u8::from(out.clamped)]);
        fnv1a_update(&mut hash, &[u8::from(out.muted)]);
        fnv1a_update(&mut hash, &[u8::from(out.touch_override)]);
        fnv1a_update(&mut hash, &[u8::from(out.suppressed_motor_feedback)]);
        fnv1a_update(&mut hash, &[out.source.tag()]);
        fnv1a_update(&mut hash, &out.raw_14bit_fader.to_le_bytes());
    }
    fnv1a_update(&mut hash, &(bank_slots.len() as u64).to_le_bytes());
    for slot in bank_slots {
        fnv1a_update(&mut hash, &(slot.slot_index as u64).to_le_bytes());
        match slot.channel_id {
            Some(cid) => {
                fnv1a_update(&mut hash, &[1]);
                fnv1a_update(&mut hash, &cid.to_le_bytes());
            }
            None => {
                fnv1a_update(&mut hash, &[0]);
            }
        }
        fnv1a_update(&mut hash, &slot.raw_14bit_fader.to_le_bytes());
        fnv1a_update(&mut hash, &[u8::from(slot.is_touched)]);
        fnv1a_update(&mut hash, &[u8::from(slot.motor_feedback_allowed)]);
        fnv1a_update(&mut hash, &[slot.source.tag()]);
    }
    let _ = VcaLinkMode::AdditiveDb.tag();
    hash
}

#[cfg(test)]
mod tests;
