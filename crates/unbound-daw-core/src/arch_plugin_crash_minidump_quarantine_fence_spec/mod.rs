use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn fnv1a_64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let offset_basis: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_64_update(offset_basis, bytes)
}

fn format_hex_u64(value: u64) -> String {
    format!("{value:016x}")
}

fn sanitize_identifier(
    raw: &str,
    field_name: &str,
    max_len: usize,
) -> Result<String, QuarantineError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(QuarantineError::InvalidField {
            field: field_name.to_string(),
            reason: "字段不能为空或仅包含空白字符".to_string(),
        });
    }
    if trimmed.len() > max_len {
        return Err(QuarantineError::InvalidField {
            field: field_name.to_string(),
            reason: format!("字段长度超出上限 {max_len} 字节"),
        });
    }
    if trimmed.contains('\0') {
        return Err(QuarantineError::PathTraversalDetected {
            raw: trimmed.to_string(),
            reason: "检测到空字节注入字符".to_string(),
        });
    }
    if trimmed.contains("..") || trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return Err(QuarantineError::PathTraversalDetected {
            raw: trimmed.to_string(),
            reason: "检测到目录穿越或绝对路径前缀".to_string(),
        });
    }
    for ch in trimmed.chars() {
        if ch.is_control() || ch == '/' || ch == '\\' || ch == ':' {
            return Err(QuarantineError::PathTraversalDetected {
                raw: trimmed.to_string(),
                reason: "检测到非法路径分隔符或控制字符".to_string(),
            });
        }
    }
    let upper = trimmed.to_ascii_uppercase();
    let reserved = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let stem = upper.split('.').next().unwrap_or("");
    if reserved.contains(&stem) {
        return Err(QuarantineError::PathTraversalDetected {
            raw: trimmed.to_string(),
            reason: "禁止使用系统保留设备名作为隔离标识".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

fn validate_dump_filename(name: &str) -> Result<String, QuarantineError> {
    let cleaned = sanitize_identifier(name, "转储文件名", 128)?;
    if !cleaned.ends_with(".dmp") && !cleaned.ends_with(".mdmp") {
        return Err(QuarantineError::InvalidField {
            field: "转储文件名".to_string(),
            reason: "仅允许 .dmp 或 .mdmp 扩展名".to_string(),
        });
    }
    Ok(cleaned)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuarantineError {
    InvalidField {
        field: String,
        reason: String,
    },
    InvalidPolicy {
        reason: String,
    },
    PathTraversalDetected {
        raw: String,
        reason: String,
    },
    InvalidMinidumpHeader {
        reason: String,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    DumpTooLarge {
        size_bytes: usize,
        limit_bytes: usize,
    },
    VaultCapacityExceeded {
        requested_bytes: usize,
        available_bytes: usize,
    },
    PluginNotFound {
        plugin_id: String,
    },
    DumpNotFound {
        dump_id: String,
    },
    InvalidStateTransition {
        plugin_id: String,
        from_state: String,
        action: String,
    },
    ClockRegression {
        previous_secs: u64,
        current_secs: u64,
    },
}

impl fmt::Display for QuarantineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidField { field, reason } => {
                write!(f, "字段 {field} 校验失败：{reason}")
            }
            Self::InvalidPolicy { reason } => {
                write!(f, "隔离围栏策略配置无效：{reason}")
            }
            Self::PathTraversalDetected { raw, reason } => {
                write!(f, "拦截非法路径 {raw}：{reason}")
            }
            Self::InvalidMinidumpHeader { reason } => {
                write!(f, "迷你转储文件头校验失败：{reason}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "迷你转储校验和不匹配：期望 {expected:016x}，实际 {actual:016x}"
                )
            }
            Self::DumpTooLarge {
                size_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "转储文件体积 {size_bytes} 字节超过单文件上限 {limit_bytes} 字节"
                )
            }
            Self::VaultCapacityExceeded {
                requested_bytes,
                available_bytes,
            } => {
                write!(
                    f,
                    "隔离仓剩余容量不足：需要 {requested_bytes} 字节，可用 {available_bytes} 字节"
                )
            }
            Self::PluginNotFound { plugin_id } => {
                write!(f, "未找到插件记录：{plugin_id}")
            }
            Self::DumpNotFound { dump_id } => {
                write!(f, "未找到隔离转储记录：{dump_id}")
            }
            Self::InvalidStateTransition {
                plugin_id,
                from_state,
                action,
            } => {
                write!(
                    f,
                    "插件 {plugin_id} 当前处于 {from_state} 状态，不允许执行动作：{action}"
                )
            }
            Self::ClockRegression {
                previous_secs,
                current_secs,
            } => {
                write!(
                    f,
                    "检测到单调时钟回退：上次 {previous_secs} 秒，当前 {current_secs} 秒"
                )
            }
        }
    }
}

impl Error for QuarantineError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginFormat {
    Vst3,
    Clap,
    Au,
    Lv2,
    Internal,
}

impl PluginFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::Clap => "CLAP",
            Self::Au => "AU",
            Self::Lv2 => "LV2",
            Self::Internal => "内置",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginIdentity {
    pub plugin_id: String,
    pub vendor: String,
    pub name: String,
    pub version: String,
    pub format: PluginFormat,
    pub binary_hash_hex: String,
}

impl PluginIdentity {
    pub fn new(
        plugin_id: &str,
        vendor: &str,
        name: &str,
        version: &str,
        format: PluginFormat,
        binary_hash_hex: &str,
    ) -> Result<Self, QuarantineError> {
        let cleaned_id = sanitize_identifier(plugin_id, "插件标识", 96)?;
        let cleaned_vendor = sanitize_identifier(vendor, "插件厂商", 64)?;
        let cleaned_name = name.trim();
        if cleaned_name.is_empty() || cleaned_name.len() > 128 {
            return Err(QuarantineError::InvalidField {
                field: "插件名称".to_string(),
                reason: "名称不能为空且长度不得超过 128 字节".to_string(),
            });
        }
        let cleaned_version = version.trim();
        if cleaned_version.is_empty() || cleaned_version.len() > 32 {
            return Err(QuarantineError::InvalidField {
                field: "插件版本".to_string(),
                reason: "版本号不能为空且长度不得超过 32 字节".to_string(),
            });
        }
        let cleaned_hash = binary_hash_hex.trim().to_ascii_lowercase();
        if cleaned_hash.len() < 8
            || cleaned_hash.len() > 64
            || !cleaned_hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(QuarantineError::InvalidField {
                field: "二进制哈希".to_string(),
                reason: "必须为 8 至 64 位十六进制摘要字符串".to_string(),
            });
        }
        Ok(Self {
            plugin_id: cleaned_id,
            vendor: cleaned_vendor,
            name: cleaned_name.to_string(),
            version: cleaned_version.to_string(),
            format,
            binary_hash_hex: cleaned_hash,
        })
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = fnv1a_64(self.plugin_id.as_bytes());
        h = fnv1a_64_update(h, b"|");
        h = fnv1a_64_update(h, self.vendor.as_bytes());
        h = fnv1a_64_update(h, b"|");
        h = fnv1a_64_update(h, self.version.as_bytes());
        h = fnv1a_64_update(h, b"|");
        h = fnv1a_64_update(h, self.format.label().as_bytes());
        h = fnv1a_64_update(h, b"|");
        fnv1a_64_update(h, self.binary_hash_hex.as_bytes())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrashSignal {
    Segfault,
    Abort,
    BusError,
    IllegalInstruction,
    FloatingPoint,
    StackOverflow,
    AccessViolation,
    WatchdogTimeout,
    Unknown,
}

impl CrashSignal {
    pub fn severity(self) -> CrashSeverity {
        match self {
            Self::StackOverflow | Self::IllegalInstruction | Self::BusError => {
                CrashSeverity::Critical
            }
            Self::Segfault | Self::AccessViolation | Self::Abort => CrashSeverity::High,
            Self::WatchdogTimeout => CrashSeverity::Medium,
            Self::FloatingPoint | Self::Unknown => CrashSeverity::Low,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Segfault => "段错误",
            Self::Abort => "异常中止",
            Self::BusError => "总线错误",
            Self::IllegalInstruction => "非法指令",
            Self::FloatingPoint => "浮点异常",
            Self::StackOverflow => "栈溢出",
            Self::AccessViolation => "内存访问违例",
            Self::WatchdogTimeout => "看门狗超时",
            Self::Unknown => "未知信号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrashSeverity {
    Low,
    Medium,
    High,
    Critical,
}

impl CrashSeverity {
    pub fn weight(self) -> u32 {
        match self {
            Self::Low => 1,
            Self::Medium => 1,
            Self::High => 2,
            Self::Critical => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "低",
            Self::Medium => "中",
            Self::High => "高",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MinidumpStatus {
    Quarantined,
    RejectedOversize,
    RejectedQuota,
    RejectedPathTraversal,
    RejectedInvalidHeader,
    RejectedChecksumMismatch,
}

impl MinidumpStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Quarantined => "已隔离保存",
            Self::RejectedOversize => "因体积超限拒收",
            Self::RejectedQuota => "因配额已满拒收",
            Self::RejectedPathTraversal => "因路径越界拒收",
            Self::RejectedInvalidHeader => "因文件头非法拒收",
            Self::RejectedChecksumMismatch => "因校验和失配拒收",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinidumpHeader {
    pub magic: [u8; 4],
    pub version: u16,
    pub stream_count: u16,
    pub captured_at_secs: u64,
    pub payload_len: u32,
    pub payload_checksum: u64,
}

impl MinidumpHeader {
    pub fn encode(&self) -> [u8; 28] {
        let mut out = [0u8; 28];
        out[0..4].copy_from_slice(&self.magic);
        out[4..6].copy_from_slice(&self.version.to_le_bytes());
        out[6..8].copy_from_slice(&self.stream_count.to_le_bytes());
        out[8..16].copy_from_slice(&self.captured_at_secs.to_le_bytes());
        out[16..20].copy_from_slice(&self.payload_len.to_le_bytes());
        out[20..28].copy_from_slice(&self.payload_checksum.to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, QuarantineError> {
        if bytes.len() < 28 {
            return Err(QuarantineError::InvalidMinidumpHeader {
                reason: "文件头长度不足 28 字节".to_string(),
            });
        }
        let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if &magic != b"MDMP" {
            return Err(QuarantineError::InvalidMinidumpHeader {
                reason: "魔数不匹配，必须为 MDMP".to_string(),
            });
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version == 0 || version > 2 {
            return Err(QuarantineError::InvalidMinidumpHeader {
                reason: format!("不支持的转储协议版本：{version}"),
            });
        }
        let stream_count = u16::from_le_bytes([bytes[6], bytes[7]]);
        if stream_count == 0 || stream_count > 64 {
            return Err(QuarantineError::InvalidMinidumpHeader {
                reason: format!("转储流数量越界：{stream_count}"),
            });
        }
        let captured_at_secs = u64::from_le_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]);
        let payload_len = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let payload_checksum = u64::from_le_bytes([
            bytes[20], bytes[21], bytes[22], bytes[23], bytes[24], bytes[25], bytes[26], bytes[27],
        ]);
        Ok(Self {
            magic,
            version,
            stream_count,
            captured_at_secs,
            payload_len,
            payload_checksum,
        })
    }
}

pub fn build_minidump_envelope(
    version: u16,
    stream_count: u16,
    captured_at_secs: u64,
    payload: &[u8],
) -> Result<Vec<u8>, QuarantineError> {
    if version == 0 || version > 2 {
        return Err(QuarantineError::InvalidMinidumpHeader {
            reason: format!("不支持的转储协议版本：{version}"),
        });
    }
    if stream_count == 0 || stream_count > 64 {
        return Err(QuarantineError::InvalidMinidumpHeader {
            reason: format!("转储流数量越界：{stream_count}"),
        });
    }
    let payload_len = u32::try_from(payload.len()).map_err(|_| QuarantineError::DumpTooLarge {
        size_bytes: payload.len(),
        limit_bytes: u32::MAX as usize,
    })?;
    let header = MinidumpHeader {
        magic: *b"MDMP",
        version,
        stream_count,
        captured_at_secs,
        payload_len,
        payload_checksum: fnv1a_64(payload),
    };
    let mut out = Vec::with_capacity(28 + payload.len());
    out.extend_from_slice(&header.encode());
    out.extend_from_slice(payload);
    Ok(out)
}

pub fn verify_minidump_envelope(bytes: &[u8]) -> Result<MinidumpHeader, QuarantineError> {
    let header = MinidumpHeader::decode(bytes)?;
    let expected_total = 28usize
        .checked_add(header.payload_len as usize)
        .ok_or_else(|| QuarantineError::InvalidMinidumpHeader {
            reason: "载荷长度计算发生整数溢出".to_string(),
        })?;
    if bytes.len() != expected_total {
        return Err(QuarantineError::InvalidMinidumpHeader {
            reason: format!(
                "文件实际长度 {} 字节与头部声明 {} 字节不一致",
                bytes.len(),
                expected_total
            ),
        });
    }
    let actual_checksum = fnv1a_64(&bytes[28..]);
    if actual_checksum != header.payload_checksum {
        return Err(QuarantineError::ChecksumMismatch {
            expected: header.payload_checksum,
            actual: actual_checksum,
        });
    }
    Ok(header)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineFencePolicy {
    pub max_dump_bytes: usize,
    pub max_dumps_per_plugin: usize,
    pub max_total_bytes: usize,
    pub retention_secs: u64,
    pub allow_eviction_on_pressure: bool,
    pub quarantine_root_label: String,
}

impl Default for QuarantineFencePolicy {
    fn default() -> Self {
        Self {
            max_dump_bytes: 512 * 1024,
            max_dumps_per_plugin: 4,
            max_total_bytes: 4 * 1024 * 1024,
            retention_secs: 7 * 24 * 3600,
            allow_eviction_on_pressure: true,
            quarantine_root_label: "quarantine_vault".to_string(),
        }
    }
}

impl QuarantineFencePolicy {
    pub fn validate(&self) -> Result<(), QuarantineError> {
        if self.max_dump_bytes < 28 {
            return Err(QuarantineError::InvalidPolicy {
                reason: "单文件体积上限不得小于 28 字节文件头".to_string(),
            });
        }
        if self.max_dumps_per_plugin == 0 {
            return Err(QuarantineError::InvalidPolicy {
                reason: "单插件最大隔离转储数量必须大于 0".to_string(),
            });
        }
        if self.max_total_bytes < self.max_dump_bytes {
            return Err(QuarantineError::InvalidPolicy {
                reason: "隔离仓总容量上限不得小于单文件上限".to_string(),
            });
        }
        if self.retention_secs == 0 {
            return Err(QuarantineError::InvalidPolicy {
                reason: "转储保留时长必须大于 0 秒".to_string(),
            });
        }
        sanitize_identifier(&self.quarantine_root_label, "隔离仓根目录标签", 64)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantinedDump {
    pub dump_id: String,
    pub plugin_id: String,
    pub sanitized_filename: String,
    pub fenced_path: String,
    pub size_bytes: usize,
    pub payload_checksum: u64,
    pub captured_at_secs: u64,
    pub expires_at_secs: u64,
    pub signal: CrashSignal,
    pub pinned: bool,
}

#[derive(Debug, Clone)]
pub struct QuarantineVault {
    policy: QuarantineFencePolicy,
    dumps: BTreeMap<String, QuarantinedDump>,
    plugin_index: BTreeMap<String, BTreeSet<String>>,
    total_bytes: usize,
    next_seq: u64,
    evicted_count: u64,
    rejected_count: u64,
}

impl QuarantineVault {
    pub fn new(policy: QuarantineFencePolicy) -> Result<Self, QuarantineError> {
        policy.validate()?;
        Ok(Self {
            policy,
            dumps: BTreeMap::new(),
            plugin_index: BTreeMap::new(),
            total_bytes: 0,
            next_seq: 1,
            evicted_count: 0,
            rejected_count: 0,
        })
    }

    pub fn policy(&self) -> &QuarantineFencePolicy {
        &self.policy
    }

    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    pub fn dump_count(&self) -> usize {
        self.dumps.len()
    }

    pub fn evicted_count(&self) -> u64 {
        self.evicted_count
    }

    pub fn rejected_count(&self) -> u64 {
        self.rejected_count
    }

    pub fn get_dump(&self, dump_id: &str) -> Option<&QuarantinedDump> {
        self.dumps.get(dump_id)
    }

    pub fn dumps_for_plugin(&self, plugin_id: &str) -> Vec<&QuarantinedDump> {
        let mut out = Vec::new();
        if let Some(ids) = self.plugin_index.get(plugin_id) {
            for id in ids {
                if let Some(entry) = self.dumps.get(id) {
                    out.push(entry);
                }
            }
        }
        out
    }

    pub fn pin_dump(&mut self, dump_id: &str, pinned: bool) -> Result<(), QuarantineError> {
        let entry = self
            .dumps
            .get_mut(dump_id)
            .ok_or_else(|| QuarantineError::DumpNotFound {
                dump_id: dump_id.to_string(),
            })?;
        entry.pinned = pinned;
        Ok(())
    }

    pub fn store_minidump(
        &mut self,
        plugin_id: &str,
        raw_filename: &str,
        envelope: &[u8],
        signal: CrashSignal,
        now_secs: u64,
    ) -> Result<QuarantinedDump, (MinidumpStatus, QuarantineError)> {
        let cleaned_plugin = match sanitize_identifier(plugin_id, "插件标识", 96) {
            Ok(v) => v,
            Err(err) => {
                self.rejected_count = self.rejected_count.saturating_add(1);
                return Err((MinidumpStatus::RejectedPathTraversal, err));
            }
        };
        let cleaned_file = match validate_dump_filename(raw_filename) {
            Ok(v) => v,
            Err(err) => {
                self.rejected_count = self.rejected_count.saturating_add(1);
                let status = if matches!(err, QuarantineError::PathTraversalDetected { .. }) {
                    MinidumpStatus::RejectedPathTraversal
                } else {
                    MinidumpStatus::RejectedInvalidHeader
                };
                return Err((status, err));
            }
        };
        if envelope.len() > self.policy.max_dump_bytes {
            self.rejected_count = self.rejected_count.saturating_add(1);
            return Err((
                MinidumpStatus::RejectedOversize,
                QuarantineError::DumpTooLarge {
                    size_bytes: envelope.len(),
                    limit_bytes: self.policy.max_dump_bytes,
                },
            ));
        }
        let header = match verify_minidump_envelope(envelope) {
            Ok(h) => h,
            Err(err) => {
                self.rejected_count = self.rejected_count.saturating_add(1);
                let status = if matches!(err, QuarantineError::ChecksumMismatch { .. }) {
                    MinidumpStatus::RejectedChecksumMismatch
                } else {
                    MinidumpStatus::RejectedInvalidHeader
                };
                return Err((status, err));
            }
        };

        self.sweep_expired(now_secs);

        while self
            .plugin_index
            .get(&cleaned_plugin)
            .map_or(0, BTreeSet::len)
            >= self.policy.max_dumps_per_plugin
        {
            if !self.policy.allow_eviction_on_pressure
                || !self.evict_oldest_for_plugin(&cleaned_plugin)
            {
                self.rejected_count = self.rejected_count.saturating_add(1);
                return Err((
                    MinidumpStatus::RejectedQuota,
                    QuarantineError::VaultCapacityExceeded {
                        requested_bytes: envelope.len(),
                        available_bytes: self
                            .policy
                            .max_total_bytes
                            .saturating_sub(self.total_bytes),
                    },
                ));
            }
        }

        while self.total_bytes.saturating_add(envelope.len()) > self.policy.max_total_bytes {
            if !self.policy.allow_eviction_on_pressure || !self.evict_oldest_global() {
                self.rejected_count = self.rejected_count.saturating_add(1);
                return Err((
                    MinidumpStatus::RejectedQuota,
                    QuarantineError::VaultCapacityExceeded {
                        requested_bytes: envelope.len(),
                        available_bytes: self
                            .policy
                            .max_total_bytes
                            .saturating_sub(self.total_bytes),
                    },
                ));
            }
        }

        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let dump_id = format!("dmp-{seq:08}");
        let fenced_path = format!(
            "{}/{}/{}",
            self.policy.quarantine_root_label, cleaned_plugin, cleaned_file
        );
        let record = QuarantinedDump {
            dump_id: dump_id.clone(),
            plugin_id: cleaned_plugin.clone(),
            sanitized_filename: cleaned_file,
            fenced_path,
            size_bytes: envelope.len(),
            payload_checksum: header.payload_checksum,
            captured_at_secs: header.captured_at_secs,
            expires_at_secs: now_secs.saturating_add(self.policy.retention_secs),
            signal,
            pinned: false,
        };
        self.total_bytes = self.total_bytes.saturating_add(record.size_bytes);
        self.dumps.insert(dump_id.clone(), record.clone());
        self.plugin_index
            .entry(cleaned_plugin)
            .or_default()
            .insert(dump_id);
        Ok(record)
    }

    pub fn sweep_expired(&mut self, now_secs: u64) -> usize {
        let mut to_remove = Vec::new();
        for (id, entry) in &self.dumps {
            if !entry.pinned && entry.expires_at_secs <= now_secs {
                to_remove.push(id.clone());
            }
        }
        let removed = to_remove.len();
        for id in to_remove {
            self.remove_dump_internal(&id);
        }
        removed
    }

    fn evict_oldest_for_plugin(&mut self, plugin_id: &str) -> bool {
        let mut candidate: Option<(u64, String)> = None;
        if let Some(ids) = self.plugin_index.get(plugin_id) {
            for id in ids {
                if let Some(entry) = self.dumps.get(id)
                    && !entry.pinned
                {
                    let key = (entry.captured_at_secs, entry.dump_id.clone());
                    if candidate.as_ref().is_none_or(|best| key < *best) {
                        candidate = Some(key);
                    }
                }
            }
        }
        if let Some((_, id)) = candidate {
            self.remove_dump_internal(&id);
            self.evicted_count = self.evicted_count.saturating_add(1);
            true
        } else {
            false
        }
    }

    fn evict_oldest_global(&mut self) -> bool {
        let mut candidate: Option<(u64, String)> = None;
        for entry in self.dumps.values() {
            if !entry.pinned {
                let key = (entry.captured_at_secs, entry.dump_id.clone());
                if candidate.as_ref().is_none_or(|best| key < *best) {
                    candidate = Some(key);
                }
            }
        }
        if let Some((_, id)) = candidate {
            self.remove_dump_internal(&id);
            self.evicted_count = self.evicted_count.saturating_add(1);
            true
        } else {
            false
        }
    }

    fn remove_dump_internal(&mut self, dump_id: &str) {
        if let Some(entry) = self.dumps.remove(dump_id) {
            self.total_bytes = self.total_bytes.saturating_sub(entry.size_bytes);
            if let Some(ids) = self.plugin_index.get_mut(&entry.plugin_id) {
                ids.remove(dump_id);
                if ids.is_empty() {
                    self.plugin_index.remove(&entry.plugin_id);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CircuitState {
    Closed,
    Open,
    HalfOpen,
    PermanentlyQuarantined,
}

impl CircuitState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Closed => "闭合正常",
            Self::Open => "熔断开启",
            Self::HalfOpen => "半开试探",
            Self::PermanentlyQuarantined => "永久隔离",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BypassMode {
    None,
    SoftBypassDryOnly,
    OutOfProcessSandbox,
    FullIsolate,
    HostProcessRestartRequired,
}

impl BypassMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "无需旁路",
            Self::SoftBypassDryOnly => "软旁路干声直通",
            Self::OutOfProcessSandbox => "进程外沙箱试探加载",
            Self::FullIsolate => "完全隔离禁用",
            Self::HostProcessRestartRequired => "建议重启宿主进程并禁用插件",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CircuitBreakerPolicy {
    pub window_secs: u64,
    pub crash_weight_threshold: u32,
    pub base_cooldown_secs: u64,
    pub max_cooldown_secs: u64,
    pub backoff_multiplier: u32,
    pub half_open_max_probes: u32,
    pub recovery_success_threshold: u32,
    pub max_trips_before_quarantine: u32,
}

impl Default for CircuitBreakerPolicy {
    fn default() -> Self {
        Self {
            window_secs: 300,
            crash_weight_threshold: 3,
            base_cooldown_secs: 60,
            max_cooldown_secs: 3600,
            backoff_multiplier: 2,
            half_open_max_probes: 2,
            recovery_success_threshold: 2,
            max_trips_before_quarantine: 3,
        }
    }
}

impl CircuitBreakerPolicy {
    pub fn validate(&self) -> Result<(), QuarantineError> {
        if self.window_secs == 0 {
            return Err(QuarantineError::InvalidPolicy {
                reason: "崩溃滑窗时长必须大于 0 秒".to_string(),
            });
        }
        if self.crash_weight_threshold == 0 {
            return Err(QuarantineError::InvalidPolicy {
                reason: "熔断权重阈值必须大于 0".to_string(),
            });
        }
        if self.base_cooldown_secs == 0 || self.max_cooldown_secs < self.base_cooldown_secs {
            return Err(QuarantineError::InvalidPolicy {
                reason: "冷却时长上下限配置不合法".to_string(),
            });
        }
        if self.backoff_multiplier == 0 {
            return Err(QuarantineError::InvalidPolicy {
                reason: "指数退避倍率必须大于 0".to_string(),
            });
        }
        if self.half_open_max_probes == 0 || self.recovery_success_threshold == 0 {
            return Err(QuarantineError::InvalidPolicy {
                reason: "半开试探次数与恢复成功阈值必须大于 0".to_string(),
            });
        }
        if self.max_trips_before_quarantine == 0 {
            return Err(QuarantineError::InvalidPolicy {
                reason: "永久隔离前最大熔断次数必须大于 0".to_string(),
            });
        }
        Ok(())
    }

    pub fn cooldown_for_trip(&self, trip_count: u32) -> u64 {
        let mut cooldown = self.base_cooldown_secs;
        let steps = trip_count.saturating_sub(1);
        for _ in 0..steps {
            cooldown = cooldown.saturating_mul(u64::from(self.backoff_multiplier));
            if cooldown >= self.max_cooldown_secs {
                return self.max_cooldown_secs;
            }
        }
        cooldown.min(self.max_cooldown_secs)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginCircuitRecord {
    pub identity: PluginIdentity,
    pub state: CircuitState,
    pub trip_count: u32,
    pub consecutive_successes: u32,
    pub half_open_probes_used: u32,
    pub opened_at_secs: Option<u64>,
    pub cooldown_until_secs: Option<u64>,
    pub recent_crashes: Vec<(u64, u32)>,
    pub last_signal: Option<CrashSignal>,
    pub last_dump_id: Option<String>,
    pub total_crashes: u64,
}

impl PluginCircuitRecord {
    fn new(identity: PluginIdentity) -> Self {
        Self {
            identity,
            state: CircuitState::Closed,
            trip_count: 0,
            consecutive_successes: 0,
            half_open_probes_used: 0,
            opened_at_secs: None,
            cooldown_until_secs: None,
            recent_crashes: Vec::new(),
            last_signal: None,
            last_dump_id: None,
            total_crashes: 0,
        }
    }

    fn prune_window(&mut self, now_secs: u64, window_secs: u64) {
        let cutoff = now_secs.saturating_sub(window_secs);
        self.recent_crashes.retain(|(ts, _)| *ts >= cutoff);
    }

    pub fn window_crash_weight(&self) -> u32 {
        self.recent_crashes
            .iter()
            .fold(0u32, |acc, (_, w)| acc.saturating_add(*w))
    }

    pub fn cooldown_remaining_secs(&self, now_secs: u64) -> u64 {
        match self.cooldown_until_secs {
            Some(until) if until > now_secs => until - now_secs,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashEventInput<'a> {
    pub identity: PluginIdentity,
    pub signal: CrashSignal,
    pub raw_filename: &'a str,
    pub minidump_envelope: &'a [u8],
    pub fault_module: &'a str,
    pub now_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPlan {
    pub plugin_id: String,
    pub circuit_state: CircuitState,
    pub bypass_mode: BypassMode,
    pub minidump_status: MinidumpStatus,
    pub dump_id: Option<String>,
    pub auto_reload_allowed: bool,
    pub cooldown_remaining_secs: u64,
    pub crash_fingerprint: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadPermission {
    pub plugin_id: String,
    pub allowed_in_process: bool,
    pub allowed_in_sandbox: bool,
    pub state: CircuitState,
    pub bypass_mode: BypassMode,
    pub cooldown_remaining_secs: u64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub seq: u64,
    pub timestamp_secs: u64,
    pub plugin_id: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct QuarantineCoordinator {
    vault: QuarantineVault,
    circuit_policy: CircuitBreakerPolicy,
    circuits: BTreeMap<String, PluginCircuitRecord>,
    audit_log: Vec<AuditEvent>,
    last_clock_secs: u64,
    next_audit_seq: u64,
    max_audit_events: usize,
}

impl QuarantineCoordinator {
    pub fn new(
        fence_policy: QuarantineFencePolicy,
        circuit_policy: CircuitBreakerPolicy,
    ) -> Result<Self, QuarantineError> {
        circuit_policy.validate()?;
        let vault = QuarantineVault::new(fence_policy)?;
        Ok(Self {
            vault,
            circuit_policy,
            circuits: BTreeMap::new(),
            audit_log: Vec::new(),
            last_clock_secs: 0,
            next_audit_seq: 1,
            max_audit_events: 512,
        })
    }

    pub fn vault(&self) -> &QuarantineVault {
        &self.vault
    }

    pub fn circuit_policy(&self) -> &CircuitBreakerPolicy {
        &self.circuit_policy
    }

    pub fn circuit_for(&self, plugin_id: &str) -> Option<&PluginCircuitRecord> {
        self.circuits.get(plugin_id)
    }

    pub fn audit_log(&self) -> &[AuditEvent] {
        &self.audit_log
    }

    fn check_and_advance_clock(&mut self, now_secs: u64) -> Result<(), QuarantineError> {
        if now_secs < self.last_clock_secs {
            return Err(QuarantineError::ClockRegression {
                previous_secs: self.last_clock_secs,
                current_secs: now_secs,
            });
        }
        self.last_clock_secs = now_secs;
        Ok(())
    }

    fn push_audit(&mut self, timestamp_secs: u64, plugin_id: &str, kind: &str, detail: String) {
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        if self.audit_log.len() >= self.max_audit_events {
            self.audit_log.remove(0);
        }
        self.audit_log.push(AuditEvent {
            seq,
            timestamp_secs,
            plugin_id: plugin_id.to_string(),
            kind: kind.to_string(),
            detail,
        });
    }

    pub fn ingest_crash(
        &mut self,
        input: CrashEventInput<'_>,
    ) -> Result<RecoveryPlan, QuarantineError> {
        self.check_and_advance_clock(input.now_secs)?;
        let plugin_id = input.identity.plugin_id.clone();

        let (minidump_status, dump_id, dump_checksum) = match self.vault.store_minidump(
            &plugin_id,
            input.raw_filename,
            input.minidump_envelope,
            input.signal,
            input.now_secs,
        ) {
            Ok(saved) => (
                MinidumpStatus::Quarantined,
                Some(saved.dump_id),
                saved.payload_checksum,
            ),
            Err((status, err)) => {
                self.push_audit(
                    input.now_secs,
                    &plugin_id,
                    "转储拒收",
                    format!("{}：{}", status.label(), err),
                );
                (status, None, fnv1a_64(input.minidump_envelope))
            }
        };

        let mut fp_hash = input.identity.fingerprint();
        fp_hash = fnv1a_64_update(fp_hash, input.signal.label().as_bytes());
        fp_hash = fnv1a_64_update(fp_hash, input.fault_module.trim().as_bytes());
        fp_hash = fnv1a_64_update(fp_hash, &dump_checksum.to_le_bytes());
        let crash_fingerprint = format_hex_u64(fp_hash);

        let window_secs = self.circuit_policy.window_secs;
        let threshold = self.circuit_policy.crash_weight_threshold;
        let max_trips = self.circuit_policy.max_trips_before_quarantine;
        let severity = input.signal.severity();
        let weight = severity.weight();

        let record = self
            .circuits
            .entry(plugin_id.clone())
            .or_insert_with(|| PluginCircuitRecord::new(input.identity.clone()));
        record.identity = input.identity;
        record.last_signal = Some(input.signal);
        if dump_id.is_some() {
            record.last_dump_id = dump_id.clone();
        }
        record.total_crashes = record.total_crashes.saturating_add(1);
        record.consecutive_successes = 0;
        record.prune_window(input.now_secs, window_secs);
        record.recent_crashes.push((input.now_secs, weight));

        let mut transitioned_detail: Option<String> = None;
        match record.state {
            CircuitState::Closed => {
                if record.window_crash_weight() >= threshold {
                    record.trip_count = record.trip_count.saturating_add(1);
                    if record.trip_count >= max_trips {
                        record.state = CircuitState::PermanentlyQuarantined;
                        record.opened_at_secs = Some(input.now_secs);
                        record.cooldown_until_secs = None;
                        transitioned_detail =
                            Some("滑窗崩溃权重超限且熔断次数达到上限，升级为永久隔离".to_string());
                    } else {
                        let cooldown = self.circuit_policy.cooldown_for_trip(record.trip_count);
                        record.state = CircuitState::Open;
                        record.opened_at_secs = Some(input.now_secs);
                        record.cooldown_until_secs = Some(input.now_secs.saturating_add(cooldown));
                        transitioned_detail = Some(format!(
                            "滑窗崩溃权重达到 {}，触发第 {} 次熔断，冷却 {} 秒",
                            record.window_crash_weight(),
                            record.trip_count,
                            cooldown
                        ));
                    }
                }
            }
            CircuitState::Open => {
                let cooldown = self.circuit_policy.cooldown_for_trip(record.trip_count);
                record.cooldown_until_secs = Some(input.now_secs.saturating_add(cooldown));
                transitioned_detail = Some(format!("熔断期间再次崩溃，延长冷却至 {} 秒", cooldown));
            }
            CircuitState::HalfOpen => {
                record.trip_count = record.trip_count.saturating_add(1);
                record.half_open_probes_used = 0;
                if record.trip_count >= max_trips {
                    record.state = CircuitState::PermanentlyQuarantined;
                    record.opened_at_secs = Some(input.now_secs);
                    record.cooldown_until_secs = None;
                    transitioned_detail =
                        Some("半开试探期间崩溃，达到最大熔断上限，升级为永久隔离".to_string());
                } else {
                    let cooldown = self.circuit_policy.cooldown_for_trip(record.trip_count);
                    record.state = CircuitState::Open;
                    record.opened_at_secs = Some(input.now_secs);
                    record.cooldown_until_secs = Some(input.now_secs.saturating_add(cooldown));
                    transitioned_detail = Some(format!(
                        "半开试探崩溃，重新进入第 {} 次熔断，冷却 {} 秒",
                        record.trip_count, cooldown
                    ));
                }
            }
            CircuitState::PermanentlyQuarantined => {
                transitioned_detail = Some("插件已处于永久隔离状态，拦截重复崩溃事件".to_string());
            }
        }

        let state_after = record.state;
        let cooldown_remaining = record.cooldown_remaining_secs(input.now_secs);
        let bypass_mode = match state_after {
            CircuitState::Closed => {
                if severity == CrashSeverity::Critical {
                    BypassMode::HostProcessRestartRequired
                } else {
                    BypassMode::SoftBypassDryOnly
                }
            }
            CircuitState::Open => {
                if severity == CrashSeverity::Critical {
                    BypassMode::HostProcessRestartRequired
                } else {
                    BypassMode::FullIsolate
                }
            }
            CircuitState::HalfOpen => BypassMode::OutOfProcessSandbox,
            CircuitState::PermanentlyQuarantined => {
                if severity == CrashSeverity::Critical {
                    BypassMode::HostProcessRestartRequired
                } else {
                    BypassMode::FullIsolate
                }
            }
        };
        let auto_reload_allowed =
            state_after == CircuitState::Closed && severity != CrashSeverity::Critical;
        let recommendation = match state_after {
            CircuitState::Closed => format!(
                "已捕获 {} 崩溃，建议临时软旁路干声直通并保留现场指纹 {}",
                input.signal.label(),
                crash_fingerprint
            ),
            CircuitState::Open => format!(
                "插件已触发熔断隔离，剩余冷却 {} 秒，请勿在宿主进程内自动重载",
                cooldown_remaining
            ),
            CircuitState::HalfOpen => "仅允许在进程外沙箱中执行受限试探加载".to_string(),
            CircuitState::PermanentlyQuarantined => {
                "插件已永久隔离，需人工核查转储并显式重置后方可恢复".to_string()
            }
        };

        if let Some(detail) = transitioned_detail {
            self.push_audit(input.now_secs, &plugin_id, "状态跃迁", detail);
        } else {
            self.push_audit(
                input.now_secs,
                &plugin_id,
                "崩溃记录",
                format!(
                    "信号 {}，严重度 {}，指纹 {}",
                    input.signal.label(),
                    severity.label(),
                    crash_fingerprint
                ),
            );
        }

        Ok(RecoveryPlan {
            plugin_id,
            circuit_state: state_after,
            bypass_mode,
            minidump_status,
            dump_id,
            auto_reload_allowed,
            cooldown_remaining_secs: cooldown_remaining,
            crash_fingerprint,
            recommendation,
        })
    }

    pub fn advance_and_sweep(&mut self, now_secs: u64) -> Result<(usize, usize), QuarantineError> {
        self.check_and_advance_clock(now_secs)?;
        let expired_dumps = self.vault.sweep_expired(now_secs);
        let mut promoted = Vec::new();
        for (id, record) in &mut self.circuits {
            record.prune_window(now_secs, self.circuit_policy.window_secs);
            if record.state == CircuitState::Open && record.cooldown_remaining_secs(now_secs) == 0 {
                record.state = CircuitState::HalfOpen;
                record.half_open_probes_used = 0;
                record.consecutive_successes = 0;
                promoted.push(id.clone());
            }
        }
        let promoted_count = promoted.len();
        for id in promoted {
            self.push_audit(
                now_secs,
                &id,
                "状态跃迁",
                "熔断冷却到期，进入半开试探状态".to_string(),
            );
        }
        Ok((expired_dumps, promoted_count))
    }

    pub fn evaluate_load_permission(
        &mut self,
        plugin_id: &str,
        now_secs: u64,
    ) -> Result<LoadPermission, QuarantineError> {
        self.check_and_advance_clock(now_secs)?;
        let Some(record) = self.circuits.get_mut(plugin_id) else {
            return Ok(LoadPermission {
                plugin_id: plugin_id.to_string(),
                allowed_in_process: true,
                allowed_in_sandbox: true,
                state: CircuitState::Closed,
                bypass_mode: BypassMode::None,
                cooldown_remaining_secs: 0,
                reason: "无崩溃历史记录，允许正常加载".to_string(),
            });
        };

        if record.state == CircuitState::Open && record.cooldown_remaining_secs(now_secs) == 0 {
            record.state = CircuitState::HalfOpen;
            record.half_open_probes_used = 0;
            record.consecutive_successes = 0;
            self.push_audit(
                now_secs,
                plugin_id,
                "状态跃迁",
                "加载评估发现冷却到期，自动转入半开试探状态".to_string(),
            );
        }

        let record =
            self.circuits
                .get(plugin_id)
                .ok_or_else(|| QuarantineError::PluginNotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        let remaining = record.cooldown_remaining_secs(now_secs);
        Ok(match record.state {
            CircuitState::Closed => LoadPermission {
                plugin_id: plugin_id.to_string(),
                allowed_in_process: true,
                allowed_in_sandbox: true,
                state: CircuitState::Closed,
                bypass_mode: BypassMode::None,
                cooldown_remaining_secs: 0,
                reason: "熔断器闭合正常，允许加载".to_string(),
            },
            CircuitState::Open => LoadPermission {
                plugin_id: plugin_id.to_string(),
                allowed_in_process: false,
                allowed_in_sandbox: false,
                state: CircuitState::Open,
                bypass_mode: BypassMode::FullIsolate,
                cooldown_remaining_secs: remaining,
                reason: format!("熔断冷却中，剩余 {remaining} 秒，禁止加载"),
            },
            CircuitState::HalfOpen => {
                let probe_left =
                    record.half_open_probes_used < self.circuit_policy.half_open_max_probes;
                LoadPermission {
                    plugin_id: plugin_id.to_string(),
                    allowed_in_process: false,
                    allowed_in_sandbox: probe_left,
                    state: CircuitState::HalfOpen,
                    bypass_mode: if probe_left {
                        BypassMode::OutOfProcessSandbox
                    } else {
                        BypassMode::FullIsolate
                    },
                    cooldown_remaining_secs: 0,
                    reason: if probe_left {
                        "半开试探状态，仅允许在进程外沙箱执行试探加载".to_string()
                    } else {
                        "半开试探额度已用尽，等待当前试探结果".to_string()
                    },
                }
            }
            CircuitState::PermanentlyQuarantined => LoadPermission {
                plugin_id: plugin_id.to_string(),
                allowed_in_process: false,
                allowed_in_sandbox: false,
                state: CircuitState::PermanentlyQuarantined,
                bypass_mode: BypassMode::FullIsolate,
                cooldown_remaining_secs: 0,
                reason: "插件处于永久隔离状态，严禁自动加载".to_string(),
            },
        })
    }

    pub fn record_probe_success(
        &mut self,
        plugin_id: &str,
        now_secs: u64,
    ) -> Result<CircuitState, QuarantineError> {
        self.check_and_advance_clock(now_secs)?;
        let threshold = self.circuit_policy.recovery_success_threshold;
        let record =
            self.circuits
                .get_mut(plugin_id)
                .ok_or_else(|| QuarantineError::PluginNotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        if record.state != CircuitState::HalfOpen {
            return Err(QuarantineError::InvalidStateTransition {
                plugin_id: plugin_id.to_string(),
                from_state: record.state.label().to_string(),
                action: "记录半开试探成功".to_string(),
            });
        }
        record.half_open_probes_used = record.half_open_probes_used.saturating_add(1);
        record.consecutive_successes = record.consecutive_successes.saturating_add(1);
        if record.consecutive_successes >= threshold {
            record.state = CircuitState::Closed;
            record.trip_count = 0;
            record.opened_at_secs = None;
            record.cooldown_until_secs = None;
            record.recent_crashes.clear();
            record.half_open_probes_used = 0;
            self.push_audit(
                now_secs,
                plugin_id,
                "恢复成功",
                "连续试探健康通过，熔断器已闭合恢复正常".to_string(),
            );
        }
        Ok(self
            .circuits
            .get(plugin_id)
            .map_or(CircuitState::Closed, |r| r.state))
    }

    pub fn operator_reset_plugin(
        &mut self,
        plugin_id: &str,
        now_secs: u64,
        reason: &str,
    ) -> Result<(), QuarantineError> {
        self.check_and_advance_clock(now_secs)?;
        let record =
            self.circuits
                .get_mut(plugin_id)
                .ok_or_else(|| QuarantineError::PluginNotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        record.state = CircuitState::Closed;
        record.trip_count = 0;
        record.consecutive_successes = 0;
        record.half_open_probes_used = 0;
        record.opened_at_secs = None;
        record.cooldown_until_secs = None;
        record.recent_crashes.clear();
        let cleaned_reason = if reason.trim().is_empty() {
            "管理员手动解除隔离"
        } else {
            reason.trim()
        };
        self.push_audit(
            now_secs,
            plugin_id,
            "人工重置",
            format!("已重置熔断状态：{cleaned_reason}"),
        );
        Ok(())
    }

    pub fn state_fingerprint(&self) -> String {
        let mut h = fnv1a_64(b"arch_w249");
        h = fnv1a_64_update(h, &(self.vault.dump_count() as u64).to_le_bytes());
        h = fnv1a_64_update(h, &(self.vault.total_bytes() as u64).to_le_bytes());
        h = fnv1a_64_update(h, &self.vault.evicted_count().to_le_bytes());
        for (id, rec) in &self.circuits {
            h = fnv1a_64_update(h, id.as_bytes());
            h = fnv1a_64_update(h, rec.state.label().as_bytes());
            h = fnv1a_64_update(h, &rec.trip_count.to_le_bytes());
            h = fnv1a_64_update(h, &rec.total_crashes.to_le_bytes());
        }
        format_hex_u64(h)
    }

    pub fn export_chinese_report(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "隔离仓概况：转储 {} 份，占用 {} 字节，累计驱逐 {} 份，累计拒收 {} 份",
            self.vault.dump_count(),
            self.vault.total_bytes(),
            self.vault.evicted_count(),
            self.vault.rejected_count()
        ));
        for record in self.circuits.values() {
            lines.push(format!(
                "插件 {} [{}]：状态={}，累计崩溃={}，熔断次数={}",
                record.identity.plugin_id,
                record.identity.format.label(),
                record.state.label(),
                record.total_crashes,
                record.trip_count
            ));
        }
        lines.push(format!("状态指纹：{}", self.state_fingerprint()));
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests;
