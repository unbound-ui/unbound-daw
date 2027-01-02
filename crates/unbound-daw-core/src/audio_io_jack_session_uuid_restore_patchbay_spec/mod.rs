use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const SNAPSHOT_SCHEMA_VERSION: u16 = 1;
const SNAPSHOT_MAGIC: &str = "UDAW-JACK-SESSION";
const MAX_IDENTIFIER_LEN: usize = 256;
const MAX_COMMAND_LINE_LEN: usize = 2048;
const MAX_BACKOFF_MS: u64 = 16_000;
const BASE_BACKOFF_MS: u64 = 250;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JackSessionError {
    InvalidUuid(String),
    NilUuidForbidden,
    InvalidIdentifier {
        field: &'static str,
        value: String,
    },
    InvalidPortFullName(String),
    IncompatiblePortKinds {
        source: JackPortKind,
        target: JackPortKind,
    },
    InvalidSampleRate(u32),
    InvalidBufferFrames(u32),
    UnsupportedSchemaVersion(u16),
    DuplicateClientUuid(String),
    DuplicatePortName {
        client: String,
        port: String,
    },
    DuplicatePortUuid(String),
    ClientLimitExceeded {
        limit: usize,
    },
    ConnectionLimitExceeded {
        limit: usize,
    },
    SelfConnectionNotAllowed(String),
    FeedbackCycleDetected(Vec<String>),
    MissingEndpoint(String),
    CommandLineTooLong {
        len: usize,
        limit: usize,
    },
    SnapshotFormatError(String),
    ChecksumMismatch {
        expected: u32,
        actual: u32,
    },
    ConnectionNotTracked(String),
}

impl fmt::Display for JackSessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUuid(raw) => write!(f, "无效的 JACK 会话 UUID：{}", raw),
            Self::NilUuidForbidden => write!(f, "不允许使用全零占位 UUID"),
            Self::InvalidIdentifier { field, value } => {
                write!(f, "字段 {} 标识符非法：{}", field, value)
            }
            Self::InvalidPortFullName(raw) => write!(f, "无效的 JACK 端口全名：{}", raw),
            Self::IncompatiblePortKinds { source, target } => {
                write!(
                    f,
                    "端口类型不兼容：源={}，目标={}",
                    source.label(),
                    target.label()
                )
            }
            Self::InvalidSampleRate(rate) => write!(f, "无效的采样率：{} Hz", rate),
            Self::InvalidBufferFrames(frames) => write!(f, "无效的缓冲帧数：{}", frames),
            Self::UnsupportedSchemaVersion(ver) => write!(f, "不支持的会话快照版本：{}", ver),
            Self::DuplicateClientUuid(uuid) => write!(f, "客户端 UUID 重复：{}", uuid),
            Self::DuplicatePortName { client, port } => {
                write!(f, "客户端 {} 存在重复端口名：{}", client, port)
            }
            Self::DuplicatePortUuid(uuid) => write!(f, "端口 UUID 重复：{}", uuid),
            Self::ClientLimitExceeded { limit } => {
                write!(f, "客户端数量超出上限：{}", limit)
            }
            Self::ConnectionLimitExceeded { limit } => {
                write!(f, "跳线连接数量超出上限：{}", limit)
            }
            Self::SelfConnectionNotAllowed(port) => {
                write!(f, "不允许端口自连：{}", port)
            }
            Self::FeedbackCycleDetected(path) => {
                write!(f, "检测到跳线拓扑反馈环：{}", path.join(" -> "))
            }
            Self::MissingEndpoint(endpoint) => write!(f, "未找到目标端点：{}", endpoint),
            Self::CommandLineTooLong { len, limit } => {
                write!(f, "客户端启动命令行过长：{} > {}", len, limit)
            }
            Self::SnapshotFormatError(msg) => write!(f, "会话快照格式错误：{}", msg),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "会话快照校验和不匹配：期望 {:08x}，实际 {:08x}",
                    expected, actual
                )
            }
            Self::ConnectionNotTracked(key) => write!(f, "未登记的重连任务：{}", key),
        }
    }
}

impl Error for JackSessionError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SessionUuid(String);

impl SessionUuid {
    pub fn parse(raw: &str) -> Result<Self, JackSessionError> {
        let trimmed = raw.trim();
        let bytes = trimmed.as_bytes();
        if bytes.len() != 36 {
            return Err(JackSessionError::InvalidUuid(trimmed.to_owned()));
        }
        let mut normalized = String::with_capacity(36);
        for (idx, b) in bytes.iter().enumerate() {
            if idx == 8 || idx == 13 || idx == 18 || idx == 23 {
                if *b != b'-' {
                    return Err(JackSessionError::InvalidUuid(trimmed.to_owned()));
                }
                normalized.push('-');
            } else if b.is_ascii_hexdigit() {
                normalized.push(b.to_ascii_lowercase() as char);
            } else {
                return Err(JackSessionError::InvalidUuid(trimmed.to_owned()));
            }
        }
        Ok(Self(normalized))
    }

    pub fn parse_non_nil(raw: &str) -> Result<Self, JackSessionError> {
        let parsed = Self::parse(raw)?;
        if parsed.is_nil() {
            return Err(JackSessionError::NilUuidForbidden);
        }
        Ok(parsed)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_nil(&self) -> bool {
        self.0 == "00000000-0000-0000-0000-000000000000"
    }
}

impl fmt::Display for SessionUuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JackPortKind {
    AudioInput,
    AudioOutput,
    MidiInput,
    MidiOutput,
}

impl JackPortKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::AudioInput => "audio_in",
            Self::AudioOutput => "audio_out",
            Self::MidiInput => "midi_in",
            Self::MidiOutput => "midi_out",
        }
    }

    pub fn parse_label(raw: &str) -> Result<Self, JackSessionError> {
        match raw.trim() {
            "audio_in" => Ok(Self::AudioInput),
            "audio_out" => Ok(Self::AudioOutput),
            "midi_in" => Ok(Self::MidiInput),
            "midi_out" => Ok(Self::MidiOutput),
            other => Err(JackSessionError::SnapshotFormatError(format!(
                "未知端口类型：{}",
                other
            ))),
        }
    }

    pub fn is_output(self) -> bool {
        matches!(self, Self::AudioOutput | Self::MidiOutput)
    }

    pub fn is_input(self) -> bool {
        matches!(self, Self::AudioInput | Self::MidiInput)
    }

    pub fn can_connect_to(self, target: Self) -> bool {
        matches!(
            (self, target),
            (Self::AudioOutput, Self::AudioInput) | (Self::MidiOutput, Self::MidiInput)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JackPortFlags {
    pub is_physical: bool,
    pub is_terminal: bool,
    pub can_monitor: bool,
}

impl Default for JackPortFlags {
    fn default() -> Self {
        Self {
            is_physical: false,
            is_terminal: false,
            can_monitor: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct JackPortId {
    pub client_name: String,
    pub port_name: String,
}

impl JackPortId {
    pub fn new(client_name: &str, port_name: &str) -> Result<Self, JackSessionError> {
        validate_identifier("client_name", client_name)?;
        validate_identifier("port_name", port_name)?;
        Ok(Self {
            client_name: client_name.to_owned(),
            port_name: port_name.to_owned(),
        })
    }

    pub fn parse_full_name(full_name: &str) -> Result<Self, JackSessionError> {
        let Some((client, port)) = full_name.split_once(':') else {
            return Err(JackSessionError::InvalidPortFullName(full_name.to_owned()));
        };
        if port.is_empty() || client.is_empty() || port.contains(':') {
            return Err(JackSessionError::InvalidPortFullName(full_name.to_owned()));
        }
        Self::new(client, port)
    }

    pub fn full_name(&self) -> String {
        format!("{}:{}", self.client_name, self.port_name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackPortDescriptor {
    pub id: JackPortId,
    pub kind: JackPortKind,
    pub uuid: Option<SessionUuid>,
    pub alias: Option<String>,
    pub flags: JackPortFlags,
    pub channel_index: Option<u16>,
}

impl JackPortDescriptor {
    pub fn new(
        id: JackPortId,
        kind: JackPortKind,
        uuid: Option<SessionUuid>,
        alias: Option<String>,
        flags: JackPortFlags,
        channel_index: Option<u16>,
    ) -> Result<Self, JackSessionError> {
        if let Some(ref alias_val) = alias {
            validate_identifier("alias", alias_val)?;
        }
        if let Some(ref port_uuid) = uuid
            && port_uuid.is_nil()
        {
            return Err(JackSessionError::NilUuidForbidden);
        }
        Ok(Self {
            id,
            kind,
            uuid,
            alias,
            flags,
            channel_index,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackClientRecord {
    pub uuid: SessionUuid,
    pub logical_name: String,
    pub active_name: String,
    pub command_line: Option<String>,
    pub save_dir: Option<String>,
    pub ports: BTreeMap<String, JackPortDescriptor>,
}

impl JackClientRecord {
    pub fn new(
        uuid: SessionUuid,
        logical_name: &str,
        active_name: &str,
        command_line: Option<String>,
        save_dir: Option<String>,
    ) -> Result<Self, JackSessionError> {
        if uuid.is_nil() {
            return Err(JackSessionError::NilUuidForbidden);
        }
        validate_identifier("logical_name", logical_name)?;
        validate_identifier("active_name", active_name)?;
        if let Some(ref cmd) = command_line
            && cmd.len() > MAX_COMMAND_LINE_LEN
        {
            return Err(JackSessionError::CommandLineTooLong {
                len: cmd.len(),
                limit: MAX_COMMAND_LINE_LEN,
            });
        }
        if let Some(ref dir) = save_dir
            && (dir.trim().is_empty() || dir.contains('\n') || dir.contains('\r'))
        {
            return Err(JackSessionError::InvalidIdentifier {
                field: "save_dir",
                value: dir.clone(),
            });
        }
        Ok(Self {
            uuid,
            logical_name: logical_name.to_owned(),
            active_name: active_name.to_owned(),
            command_line,
            save_dir,
            ports: BTreeMap::new(),
        })
    }

    pub fn add_port(&mut self, port: JackPortDescriptor) -> Result<(), JackSessionError> {
        if port.id.client_name != self.active_name {
            return Err(JackSessionError::InvalidIdentifier {
                field: "port.client_name",
                value: port.id.client_name,
            });
        }
        let key = port.id.port_name.clone();
        if self.ports.contains_key(&key) {
            return Err(JackSessionError::DuplicatePortName {
                client: self.active_name.clone(),
                port: key,
            });
        }
        if let Some(ref target_uuid) = port.uuid {
            for existing in self.ports.values() {
                if existing.uuid.as_ref() == Some(target_uuid) {
                    return Err(JackSessionError::DuplicatePortUuid(
                        target_uuid.as_str().to_owned(),
                    ));
                }
            }
        }
        self.ports.insert(key, port);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchbayConnection {
    pub source: JackPortId,
    pub target: JackPortId,
    pub source_client_uuid: Option<SessionUuid>,
    pub target_client_uuid: Option<SessionUuid>,
    pub source_port_uuid: Option<SessionUuid>,
    pub target_port_uuid: Option<SessionUuid>,
    pub kind: JackPortKind,
    pub priority: u16,
    pub optional: bool,
}

impl PatchbayConnection {
    pub fn canonical_key(&self) -> (String, String) {
        (self.source.full_name(), self.target.full_name())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePolicy {
    pub max_retries: u8,
    pub require_exact_port_kind: bool,
    pub allow_alias_fallback: bool,
    pub allow_name_fallback: bool,
    pub allow_suffix_client_remap: bool,
    pub reject_feedback_cycles: bool,
    pub max_connections: usize,
    pub max_clients: usize,
}

impl Default for RestorePolicy {
    fn default() -> Self {
        Self {
            max_retries: 3,
            require_exact_port_kind: true,
            allow_alias_fallback: true,
            allow_name_fallback: true,
            allow_suffix_client_remap: true,
            reject_feedback_cycles: true,
            max_connections: 4096,
            max_clients: 256,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSnapshot {
    pub schema_version: u16,
    pub session_uuid: SessionUuid,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub captured_at_epoch_ms: u64,
    pub clients: BTreeMap<SessionUuid, JackClientRecord>,
    pub connections: Vec<PatchbayConnection>,
}

impl SessionSnapshot {
    pub fn new(
        session_uuid: SessionUuid,
        sample_rate_hz: u32,
        buffer_frames: u32,
        captured_at_epoch_ms: u64,
    ) -> Result<Self, JackSessionError> {
        if session_uuid.is_nil() {
            return Err(JackSessionError::NilUuidForbidden);
        }
        validate_sample_rate(sample_rate_hz)?;
        validate_buffer_frames(buffer_frames)?;
        Ok(Self {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            session_uuid,
            sample_rate_hz,
            buffer_frames,
            captured_at_epoch_ms,
            clients: BTreeMap::new(),
            connections: Vec::new(),
        })
    }

    pub fn register_client(&mut self, client: JackClientRecord) -> Result<(), JackSessionError> {
        if self.clients.contains_key(&client.uuid) {
            return Err(JackSessionError::DuplicateClientUuid(
                client.uuid.as_str().to_owned(),
            ));
        }
        self.clients.insert(client.uuid.clone(), client);
        Ok(())
    }

    pub fn add_connection(&mut self, conn: PatchbayConnection) -> Result<(), JackSessionError> {
        let src_full = conn.source.full_name();
        let dst_full = conn.target.full_name();
        if src_full == dst_full {
            return Err(JackSessionError::SelfConnectionNotAllowed(src_full));
        }
        if !conn.kind.is_output() {
            return Err(JackSessionError::IncompatiblePortKinds {
                source: conn.kind,
                target: conn.kind,
            });
        }
        let exists = self
            .connections
            .iter()
            .any(|item| item.source == conn.source && item.target == conn.target);
        if !exists {
            self.connections.push(conn);
        }
        Ok(())
    }

    pub fn validate(&self, policy: &RestorePolicy) -> Result<(), JackSessionError> {
        if self.schema_version != SNAPSHOT_SCHEMA_VERSION {
            return Err(JackSessionError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        if self.session_uuid.is_nil() {
            return Err(JackSessionError::NilUuidForbidden);
        }
        validate_sample_rate(self.sample_rate_hz)?;
        validate_buffer_frames(self.buffer_frames)?;
        if self.clients.len() > policy.max_clients {
            return Err(JackSessionError::ClientLimitExceeded {
                limit: policy.max_clients,
            });
        }
        if self.connections.len() > policy.max_connections {
            return Err(JackSessionError::ConnectionLimitExceeded {
                limit: policy.max_connections,
            });
        }
        let mut seen_port_uuids = BTreeSet::new();
        let mut known_ports = BTreeMap::new();
        for client in self.clients.values() {
            for port in client.ports.values() {
                if let Some(ref p_uuid) = port.uuid
                    && !seen_port_uuids.insert(p_uuid.clone())
                {
                    return Err(JackSessionError::DuplicatePortUuid(
                        p_uuid.as_str().to_owned(),
                    ));
                }
                known_ports.insert(port.id.full_name(), port.kind);
            }
        }
        for conn in &self.connections {
            let src_full = conn.source.full_name();
            let dst_full = conn.target.full_name();
            if src_full == dst_full {
                return Err(JackSessionError::SelfConnectionNotAllowed(src_full));
            }
            if policy.require_exact_port_kind
                && let (Some(&src_kind), Some(&dst_kind)) =
                    (known_ports.get(&src_full), known_ports.get(&dst_full))
                && !src_kind.can_connect_to(dst_kind)
            {
                return Err(JackSessionError::IncompatiblePortKinds {
                    source: src_kind,
                    target: dst_kind,
                });
            }
        }
        if policy.reject_feedback_cycles
            && let Some(cycle) = self.detect_client_cycle()
        {
            return Err(JackSessionError::FeedbackCycleDetected(cycle));
        }
        Ok(())
    }

    pub fn detect_client_cycle(&self) -> Option<Vec<String>> {
        let mut adj: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for conn in &self.connections {
            adj.entry(conn.source.client_name.clone())
                .or_default()
                .insert(conn.target.client_name.clone());
        }
        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut on_stack: Vec<String> = Vec::new();
        let mut stack_set: BTreeSet<String> = BTreeSet::new();
        let nodes: Vec<String> = adj.keys().cloned().collect();
        for node in nodes {
            if visited.contains(&node) {
                continue;
            }
            if let Some(cycle) = dfs_cycle(&node, &adj, &mut visited, &mut on_stack, &mut stack_set)
            {
                return Some(cycle);
            }
        }
        None
    }

    pub fn to_canonical_lines(&self) -> String {
        let mut body = String::new();
        body.push_str(&format!(
            "HDR\t{}\t{}\t{}\t{}\t{}\t{}\n",
            SNAPSHOT_MAGIC,
            self.schema_version,
            self.session_uuid.as_str(),
            self.sample_rate_hz,
            self.buffer_frames,
            self.captured_at_epoch_ms
        ));
        for client in self.clients.values() {
            body.push_str(&format!(
                "CLI\t{}\t{}\t{}\t{}\t{}\n",
                client.uuid.as_str(),
                encode_field(&client.logical_name),
                encode_field(&client.active_name),
                encode_opt_field(&client.command_line),
                encode_opt_field(&client.save_dir)
            ));
            for port in client.ports.values() {
                let p_uuid = port.uuid.as_ref().map(|u| u.as_str().to_owned());
                let ch = port
                    .channel_index
                    .map(|idx| idx.to_string())
                    .unwrap_or_else(|| "-".to_owned());
                body.push_str(&format!(
                    "PRT\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                    client.uuid.as_str(),
                    encode_field(&port.id.port_name),
                    port.kind.label(),
                    encode_opt_field(&p_uuid),
                    encode_opt_field(&port.alias),
                    u8::from(port.flags.is_physical),
                    u8::from(port.flags.is_terminal),
                    u8::from(port.flags.can_monitor),
                    ch
                ));
            }
        }
        let mut sorted_conns = self.connections.clone();
        sorted_conns.sort_by(|a, b| {
            a.priority
                .cmp(&b.priority)
                .then_with(|| a.source.cmp(&b.source))
                .then_with(|| a.target.cmp(&b.target))
        });
        for conn in sorted_conns {
            let sc_uuid = conn
                .source_client_uuid
                .as_ref()
                .map(|u| u.as_str().to_owned());
            let tc_uuid = conn
                .target_client_uuid
                .as_ref()
                .map(|u| u.as_str().to_owned());
            let sp_uuid = conn
                .source_port_uuid
                .as_ref()
                .map(|u| u.as_str().to_owned());
            let tp_uuid = conn
                .target_port_uuid
                .as_ref()
                .map(|u| u.as_str().to_owned());
            body.push_str(&format!(
                "CON\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                encode_field(&conn.source.full_name()),
                encode_field(&conn.target.full_name()),
                conn.kind.label(),
                conn.priority,
                u8::from(conn.optional),
                encode_opt_field(&sc_uuid),
                encode_opt_field(&tc_uuid),
                encode_opt_field(&sp_uuid),
                encode_opt_field(&tp_uuid)
            ));
        }
        let checksum = fnv1a_32(body.as_bytes());
        format!("{}SUM\t{:08x}\n", body, checksum)
    }

    pub fn from_canonical_lines(raw: &str) -> Result<Self, JackSessionError> {
        let mut payload = String::new();
        let mut declared_sum: Option<u32> = None;
        let mut snapshot: Option<Self> = None;
        for line in raw.lines() {
            if line.is_empty() {
                continue;
            }
            if let Some(hex_sum) = line.strip_prefix("SUM\t") {
                let parsed = u32::from_str_radix(hex_sum.trim(), 16).map_err(|_| {
                    JackSessionError::SnapshotFormatError(format!("校验和格式非法：{}", hex_sum))
                })?;
                declared_sum = Some(parsed);
                continue;
            }
            payload.push_str(line);
            payload.push('\n');
            let parts: Vec<&str> = line.split('\t').collect();
            match parts.first().copied() {
                Some("HDR") => {
                    if parts.len() != 7 || parts[1] != SNAPSHOT_MAGIC {
                        return Err(JackSessionError::SnapshotFormatError(
                            "快照头字段不完整或魔数不匹配".to_owned(),
                        ));
                    }
                    let version = parse_u16(parts[2], "schema_version")?;
                    if version != SNAPSHOT_SCHEMA_VERSION {
                        return Err(JackSessionError::UnsupportedSchemaVersion(version));
                    }
                    let uuid = SessionUuid::parse_non_nil(parts[3])?;
                    let sample_rate = parse_u32(parts[4], "sample_rate_hz")?;
                    let buffer_frames = parse_u32(parts[5], "buffer_frames")?;
                    let captured_at = parse_u64(parts[6], "captured_at_epoch_ms")?;
                    snapshot = Some(Self::new(uuid, sample_rate, buffer_frames, captured_at)?);
                }
                Some("CLI") => {
                    if parts.len() != 6 {
                        return Err(JackSessionError::SnapshotFormatError(
                            "客户端记录字段数量非法".to_owned(),
                        ));
                    }
                    let snap = snapshot.as_mut().ok_or_else(|| {
                        JackSessionError::SnapshotFormatError(
                            "客户端记录出现在头信息之前".to_owned(),
                        )
                    })?;
                    let uuid = SessionUuid::parse_non_nil(parts[1])?;
                    let logical_name = decode_field(parts[2])?;
                    let active_name = decode_field(parts[3])?;
                    let command_line = decode_opt_field(parts[4])?;
                    let save_dir = decode_opt_field(parts[5])?;
                    let record = JackClientRecord::new(
                        uuid,
                        &logical_name,
                        &active_name,
                        command_line,
                        save_dir,
                    )?;
                    snap.register_client(record)?;
                }
                Some("PRT") => {
                    if parts.len() != 10 {
                        return Err(JackSessionError::SnapshotFormatError(
                            "端口记录字段数量非法".to_owned(),
                        ));
                    }
                    let snap = snapshot.as_mut().ok_or_else(|| {
                        JackSessionError::SnapshotFormatError("端口记录出现在头信息之前".to_owned())
                    })?;
                    let client_uuid = SessionUuid::parse_non_nil(parts[1])?;
                    let client = snap.clients.get_mut(&client_uuid).ok_or_else(|| {
                        JackSessionError::MissingEndpoint(client_uuid.as_str().to_owned())
                    })?;
                    let port_name = decode_field(parts[2])?;
                    let kind = JackPortKind::parse_label(parts[3])?;
                    let port_uuid = decode_opt_field(parts[4])?
                        .map(|s| SessionUuid::parse_non_nil(&s))
                        .transpose()?;
                    let alias = decode_opt_field(parts[5])?;
                    let flags = JackPortFlags {
                        is_physical: parse_flag(parts[6], "is_physical")?,
                        is_terminal: parse_flag(parts[7], "is_terminal")?,
                        can_monitor: parse_flag(parts[8], "can_monitor")?,
                    };
                    let channel_index = if parts[9] == "-" {
                        None
                    } else {
                        Some(parse_u16(parts[9], "channel_index")?)
                    };
                    let port_id = JackPortId::new(&client.active_name, &port_name)?;
                    let desc = JackPortDescriptor::new(
                        port_id,
                        kind,
                        port_uuid,
                        alias,
                        flags,
                        channel_index,
                    )?;
                    client.add_port(desc)?;
                }
                Some("CON") => {
                    if parts.len() != 10 {
                        return Err(JackSessionError::SnapshotFormatError(
                            "连接记录字段数量非法".to_owned(),
                        ));
                    }
                    let snap = snapshot.as_mut().ok_or_else(|| {
                        JackSessionError::SnapshotFormatError("连接记录出现在头信息之前".to_owned())
                    })?;
                    let source = JackPortId::parse_full_name(&decode_field(parts[1])?)?;
                    let target = JackPortId::parse_full_name(&decode_field(parts[2])?)?;
                    let kind = JackPortKind::parse_label(parts[3])?;
                    let priority = parse_u16(parts[4], "priority")?;
                    let optional = parse_flag(parts[5], "optional")?;
                    let source_client_uuid = decode_opt_field(parts[6])?
                        .map(|s| SessionUuid::parse_non_nil(&s))
                        .transpose()?;
                    let target_client_uuid = decode_opt_field(parts[7])?
                        .map(|s| SessionUuid::parse_non_nil(&s))
                        .transpose()?;
                    let source_port_uuid = decode_opt_field(parts[8])?
                        .map(|s| SessionUuid::parse_non_nil(&s))
                        .transpose()?;
                    let target_port_uuid = decode_opt_field(parts[9])?
                        .map(|s| SessionUuid::parse_non_nil(&s))
                        .transpose()?;
                    snap.add_connection(PatchbayConnection {
                        source,
                        target,
                        source_client_uuid,
                        target_client_uuid,
                        source_port_uuid,
                        target_port_uuid,
                        kind,
                        priority,
                        optional,
                    })?;
                }
                other => {
                    return Err(JackSessionError::SnapshotFormatError(format!(
                        "未知记录类型：{:?}",
                        other
                    )));
                }
            }
        }
        let expected = declared_sum.ok_or_else(|| {
            JackSessionError::SnapshotFormatError("缺少校验和 SUM 记录".to_owned())
        })?;
        let actual = fnv1a_32(payload.as_bytes());
        if expected != actual {
            return Err(JackSessionError::ChecksumMismatch { expected, actual });
        }
        snapshot.ok_or_else(|| JackSessionError::SnapshotFormatError("缺少快照头 HDR".to_owned()))
    }
}

#[derive(Debug, Clone, Default)]
pub struct LivePortGraph {
    pub clients_by_uuid: BTreeMap<SessionUuid, JackClientRecord>,
    pub ports_by_full_name: BTreeMap<String, JackPortDescriptor>,
    pub ports_by_uuid: BTreeMap<SessionUuid, String>,
    pub ports_by_alias: BTreeMap<String, BTreeSet<String>>,
    pub existing_connections: BTreeSet<(String, String)>,
}

impl LivePortGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_live_client(
        &mut self,
        client: JackClientRecord,
    ) -> Result<(), JackSessionError> {
        if self.clients_by_uuid.contains_key(&client.uuid) {
            return Err(JackSessionError::DuplicateClientUuid(
                client.uuid.as_str().to_owned(),
            ));
        }
        for port in client.ports.values() {
            let full = port.id.full_name();
            if let Some(ref p_uuid) = port.uuid {
                if self.ports_by_uuid.contains_key(p_uuid) {
                    return Err(JackSessionError::DuplicatePortUuid(
                        p_uuid.as_str().to_owned(),
                    ));
                }
                self.ports_by_uuid.insert(p_uuid.clone(), full.clone());
            }
            if let Some(ref alias) = port.alias {
                self.ports_by_alias
                    .entry(alias.clone())
                    .or_default()
                    .insert(full.clone());
            }
            self.ports_by_full_name.insert(full, port.clone());
        }
        self.clients_by_uuid.insert(client.uuid.clone(), client);
        Ok(())
    }

    pub fn register_existing_connection(
        &mut self,
        source: &JackPortId,
        target: &JackPortId,
    ) -> Result<(), JackSessionError> {
        let src_full = source.full_name();
        let dst_full = target.full_name();
        if src_full == dst_full {
            return Err(JackSessionError::SelfConnectionNotAllowed(src_full));
        }
        self.existing_connections.insert((src_full, dst_full));
        Ok(())
    }

    fn resolve_endpoint(
        &self,
        expected_port: &JackPortId,
        client_uuid: Option<&SessionUuid>,
        port_uuid: Option<&SessionUuid>,
        expected_alias: Option<&str>,
        policy: &RestorePolicy,
    ) -> Option<(JackPortDescriptor, PortResolutionMethod)> {
        if let Some(p_uuid) = port_uuid
            && let Some(full) = self.ports_by_uuid.get(p_uuid)
            && let Some(desc) = self.ports_by_full_name.get(full)
        {
            return Some((desc.clone(), PortResolutionMethod::PortUuid));
        }
        if let Some(c_uuid) = client_uuid
            && let Some(client) = self.clients_by_uuid.get(c_uuid)
            && let Some(desc) = client.ports.get(&expected_port.port_name)
        {
            return Some((desc.clone(), PortResolutionMethod::ClientUuidAndPortName));
        }
        if policy.allow_alias_fallback
            && let Some(alias) = expected_alias
            && let Some(matches) = self.ports_by_alias.get(alias)
            && matches.len() == 1
            && let Some(full) = matches.iter().next()
            && let Some(desc) = self.ports_by_full_name.get(full)
        {
            return Some((desc.clone(), PortResolutionMethod::PortAlias));
        }
        if policy.allow_name_fallback {
            let exact = expected_port.full_name();
            if let Some(desc) = self.ports_by_full_name.get(&exact) {
                return Some((desc.clone(), PortResolutionMethod::ExactFullName));
            }
        }
        if policy.allow_suffix_client_remap {
            let prefix = format!("{}-", expected_port.client_name);
            let mut candidates: Vec<&JackPortDescriptor> = self
                .ports_by_full_name
                .values()
                .filter(|desc| {
                    desc.id.port_name == expected_port.port_name
                        && desc.id.client_name.starts_with(&prefix)
                        && is_numeric_suffix(&desc.id.client_name[prefix.len()..])
                })
                .collect();
            candidates.sort_by(|a, b| a.id.client_name.cmp(&b.id.client_name));
            if let Some(first) = candidates.first() {
                return Some((
                    (*first).clone(),
                    PortResolutionMethod::SuffixedClientFallback,
                ));
            }
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortResolutionMethod {
    PortUuid,
    ClientUuidAndPortName,
    PortAlias,
    ExactFullName,
    SuffixedClientFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedConnectionPlan {
    pub original: PatchbayConnection,
    pub resolved_source: JackPortId,
    pub resolved_target: JackPortId,
    pub source_method: PortResolutionMethod,
    pub target_method: PortResolutionMethod,
    pub already_connected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedConnection {
    pub original: PatchbayConnection,
    pub reason: JackSessionError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoreAction {
    Connect {
        source: JackPortId,
        target: JackPortId,
        kind: JackPortKind,
    },
    SkipAlreadyConnected {
        source: JackPortId,
        target: JackPortId,
    },
    DisconnectStale {
        source: JackPortId,
        target: JackPortId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePlan {
    pub session_uuid: SessionUuid,
    pub actions: Vec<RestoreAction>,
    pub resolved: Vec<ResolvedConnectionPlan>,
    pub skipped: Vec<SkippedConnection>,
    pub sample_rate_mismatch: bool,
    pub buffer_frames_mismatch: bool,
    pub client_remaps: BTreeMap<SessionUuid, (String, String)>,
}

pub fn plan_restore(
    snapshot: &SessionSnapshot,
    live: &LivePortGraph,
    live_sample_rate_hz: u32,
    live_buffer_frames: u32,
    prune_stale: bool,
    policy: &RestorePolicy,
) -> Result<RestorePlan, JackSessionError> {
    snapshot.validate(policy)?;
    validate_sample_rate(live_sample_rate_hz)?;
    validate_buffer_frames(live_buffer_frames)?;

    let mut alias_lookup: BTreeMap<String, String> = BTreeMap::new();
    for client in snapshot.clients.values() {
        for port in client.ports.values() {
            if let Some(ref alias) = port.alias {
                alias_lookup.insert(port.id.full_name(), alias.clone());
            }
        }
    }

    let mut client_remaps = BTreeMap::new();
    for (uuid, snap_client) in &snapshot.clients {
        if let Some(live_client) = live.clients_by_uuid.get(uuid)
            && live_client.active_name != snap_client.active_name
        {
            client_remaps.insert(
                uuid.clone(),
                (
                    snap_client.active_name.clone(),
                    live_client.active_name.clone(),
                ),
            );
        }
    }

    let mut sorted_conns = snapshot.connections.clone();
    sorted_conns.sort_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| a.source.cmp(&b.source))
            .then_with(|| a.target.cmp(&b.target))
    });

    let mut desired_pairs = BTreeSet::new();
    let mut actions = Vec::new();
    let mut resolved = Vec::new();
    let mut skipped = Vec::new();

    for conn in sorted_conns {
        let src_alias = alias_lookup
            .get(&conn.source.full_name())
            .map(String::as_str);
        let dst_alias = alias_lookup
            .get(&conn.target.full_name())
            .map(String::as_str);

        let src_res = live.resolve_endpoint(
            &conn.source,
            conn.source_client_uuid.as_ref(),
            conn.source_port_uuid.as_ref(),
            src_alias,
            policy,
        );
        let Some((src_desc, src_method)) = src_res else {
            skipped.push(SkippedConnection {
                reason: JackSessionError::MissingEndpoint(conn.source.full_name()),
                original: conn,
            });
            continue;
        };

        let dst_res = live.resolve_endpoint(
            &conn.target,
            conn.target_client_uuid.as_ref(),
            conn.target_port_uuid.as_ref(),
            dst_alias,
            policy,
        );
        let Some((dst_desc, dst_method)) = dst_res else {
            skipped.push(SkippedConnection {
                reason: JackSessionError::MissingEndpoint(conn.target.full_name()),
                original: conn,
            });
            continue;
        };

        if src_desc.id == dst_desc.id {
            skipped.push(SkippedConnection {
                reason: JackSessionError::SelfConnectionNotAllowed(src_desc.id.full_name()),
                original: conn,
            });
            continue;
        }

        if policy.require_exact_port_kind && !src_desc.kind.can_connect_to(dst_desc.kind) {
            skipped.push(SkippedConnection {
                reason: JackSessionError::IncompatiblePortKinds {
                    source: src_desc.kind,
                    target: dst_desc.kind,
                },
                original: conn,
            });
            continue;
        }

        let pair = (src_desc.id.full_name(), dst_desc.id.full_name());
        if !desired_pairs.insert(pair.clone()) {
            continue;
        }
        let already_connected = live.existing_connections.contains(&pair);
        if already_connected {
            actions.push(RestoreAction::SkipAlreadyConnected {
                source: src_desc.id.clone(),
                target: dst_desc.id.clone(),
            });
        } else {
            actions.push(RestoreAction::Connect {
                source: src_desc.id.clone(),
                target: dst_desc.id.clone(),
                kind: src_desc.kind,
            });
        }
        resolved.push(ResolvedConnectionPlan {
            original: conn,
            resolved_source: src_desc.id,
            resolved_target: dst_desc.id,
            source_method: src_method,
            target_method: dst_method,
            already_connected,
        });
    }

    if prune_stale {
        for (src_full, dst_full) in &live.existing_connections {
            let pair = (src_full.clone(), dst_full.clone());
            if !desired_pairs.contains(&pair)
                && let (Ok(src), Ok(dst)) = (
                    JackPortId::parse_full_name(src_full),
                    JackPortId::parse_full_name(dst_full),
                )
            {
                actions.push(RestoreAction::DisconnectStale {
                    source: src,
                    target: dst,
                });
            }
        }
    }

    Ok(RestorePlan {
        session_uuid: snapshot.session_uuid.clone(),
        actions,
        resolved,
        skipped,
        sample_rate_mismatch: snapshot.sample_rate_hz != live_sample_rate_hz,
        buffer_frames_mismatch: snapshot.buffer_frames != live_buffer_frames,
        client_remaps,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryDisposition {
    RetryAfterMs(u64),
    Exhausted,
    Fatal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReconnectItemState {
    Pending,
    Retrying { attempts: u8, next_delay_ms: u64 },
    Connected,
    Failed(JackSessionError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconnectSummary {
    pub total: usize,
    pub connected: usize,
    pub pending_or_retrying: usize,
    pub failed: usize,
}

#[derive(Debug, Clone)]
pub struct ReconnectTracker {
    max_retries: u8,
    states: BTreeMap<(String, String), ReconnectItemState>,
}

impl ReconnectTracker {
    pub fn from_plan(plan: &RestorePlan, max_retries: u8) -> Self {
        let mut states = BTreeMap::new();
        for action in &plan.actions {
            match action {
                RestoreAction::Connect { source, target, .. } => {
                    states.insert(
                        (source.full_name(), target.full_name()),
                        ReconnectItemState::Pending,
                    );
                }
                RestoreAction::SkipAlreadyConnected { source, target } => {
                    states.insert(
                        (source.full_name(), target.full_name()),
                        ReconnectItemState::Connected,
                    );
                }
                RestoreAction::DisconnectStale { .. } => {}
            }
        }
        Self {
            max_retries,
            states,
        }
    }

    pub fn mark_connected(
        &mut self,
        source: &JackPortId,
        target: &JackPortId,
    ) -> Result<(), JackSessionError> {
        let key = (source.full_name(), target.full_name());
        let entry = self.states.get_mut(&key).ok_or_else(|| {
            JackSessionError::ConnectionNotTracked(format!("{} -> {}", key.0, key.1))
        })?;
        *entry = ReconnectItemState::Connected;
        Ok(())
    }

    pub fn record_failure(
        &mut self,
        source: &JackPortId,
        target: &JackPortId,
        error: JackSessionError,
    ) -> Result<RetryDisposition, JackSessionError> {
        let key = (source.full_name(), target.full_name());
        let entry = self.states.get_mut(&key).ok_or_else(|| {
            JackSessionError::ConnectionNotTracked(format!("{} -> {}", key.0, key.1))
        })?;
        if matches!(
            error,
            JackSessionError::IncompatiblePortKinds { .. }
                | JackSessionError::SelfConnectionNotAllowed(_)
                | JackSessionError::NilUuidForbidden
        ) {
            *entry = ReconnectItemState::Failed(error);
            return Ok(RetryDisposition::Fatal);
        }
        let prev_attempts = match entry {
            ReconnectItemState::Retrying { attempts, .. } => *attempts,
            _ => 0,
        };
        let next_attempts = prev_attempts.saturating_add(1);
        if next_attempts > self.max_retries {
            *entry = ReconnectItemState::Failed(error);
            return Ok(RetryDisposition::Exhausted);
        }
        let delay = compute_backoff_ms(next_attempts);
        *entry = ReconnectItemState::Retrying {
            attempts: next_attempts,
            next_delay_ms: delay,
        };
        Ok(RetryDisposition::RetryAfterMs(delay))
    }

    pub fn state_of(
        &self,
        source: &JackPortId,
        target: &JackPortId,
    ) -> Option<&ReconnectItemState> {
        self.states.get(&(source.full_name(), target.full_name()))
    }

    pub fn summary(&self) -> ReconnectSummary {
        let mut connected = 0usize;
        let mut pending_or_retrying = 0usize;
        let mut failed = 0usize;
        for state in self.states.values() {
            match state {
                ReconnectItemState::Connected => connected += 1,
                ReconnectItemState::Pending | ReconnectItemState::Retrying { .. } => {
                    pending_or_retrying += 1;
                }
                ReconnectItemState::Failed(_) => failed += 1,
            }
        }
        ReconnectSummary {
            total: self.states.len(),
            connected,
            pending_or_retrying,
            failed,
        }
    }
}

fn validate_identifier(field: &'static str, value: &str) -> Result<(), JackSessionError> {
    if value.is_empty() || value.len() > MAX_IDENTIFIER_LEN {
        return Err(JackSessionError::InvalidIdentifier {
            field,
            value: value.to_owned(),
        });
    }
    if value
        .chars()
        .any(|ch| ch.is_control() || ch == '\t' || ch == '\n' || ch == '\r')
    {
        return Err(JackSessionError::InvalidIdentifier {
            field,
            value: value.to_owned(),
        });
    }
    if field == "port_name" && value.contains(':') {
        return Err(JackSessionError::InvalidIdentifier {
            field,
            value: value.to_owned(),
        });
    }
    Ok(())
}

fn validate_sample_rate(rate: u32) -> Result<(), JackSessionError> {
    if !(8_000..=768_000).contains(&rate) {
        return Err(JackSessionError::InvalidSampleRate(rate));
    }
    Ok(())
}

fn validate_buffer_frames(frames: u32) -> Result<(), JackSessionError> {
    if frames == 0 || frames > 16_384 || !frames.is_power_of_two() {
        return Err(JackSessionError::InvalidBufferFrames(frames));
    }
    Ok(())
}

fn is_numeric_suffix(raw: &str) -> bool {
    !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit())
}

fn compute_backoff_ms(attempt: u8) -> u64 {
    let shift = u32::from(attempt.saturating_sub(1)).min(6);
    BASE_BACKOFF_MS
        .saturating_mul(1u64 << shift)
        .min(MAX_BACKOFF_MS)
}

fn dfs_cycle(
    node: &str,
    adj: &BTreeMap<String, BTreeSet<String>>,
    visited: &mut BTreeSet<String>,
    on_stack: &mut Vec<String>,
    stack_set: &mut BTreeSet<String>,
) -> Option<Vec<String>> {
    visited.insert(node.to_owned());
    on_stack.push(node.to_owned());
    stack_set.insert(node.to_owned());
    if let Some(neighbors) = adj.get(node) {
        for next in neighbors {
            if !visited.contains(next) {
                if let Some(cycle) = dfs_cycle(next, adj, visited, on_stack, stack_set) {
                    return Some(cycle);
                }
            } else if stack_set.contains(next) {
                let mut cycle = Vec::new();
                if let Some(pos) = on_stack.iter().position(|item| item == next) {
                    cycle.extend_from_slice(&on_stack[pos..]);
                }
                cycle.push(next.clone());
                return Some(cycle);
            }
        }
    }
    on_stack.pop();
    stack_set.remove(node);
    None
}

fn encode_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn decode_field(raw: &str) -> Result<String, JackSessionError> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                other => {
                    return Err(JackSessionError::SnapshotFormatError(format!(
                        "非法转义字符：{:?}",
                        other
                    )));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn encode_opt_field(value: &Option<String>) -> String {
    match value {
        Some(v) => format!("={}", encode_field(v)),
        None => "-".to_owned(),
    }
}

fn decode_opt_field(raw: &str) -> Result<Option<String>, JackSessionError> {
    if raw == "-" {
        Ok(None)
    } else if let Some(rest) = raw.strip_prefix('=') {
        Ok(Some(decode_field(rest)?))
    } else {
        Err(JackSessionError::SnapshotFormatError(format!(
            "可选字段前缀非法：{}",
            raw
        )))
    }
}

fn parse_flag(raw: &str, field: &'static str) -> Result<bool, JackSessionError> {
    match raw {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(JackSessionError::SnapshotFormatError(format!(
            "布尔字段 {} 非法：{}",
            field, raw
        ))),
    }
}

fn parse_u16(raw: &str, field: &'static str) -> Result<u16, JackSessionError> {
    raw.parse::<u16>().map_err(|_| {
        JackSessionError::SnapshotFormatError(format!("u16 字段 {} 非法：{}", field, raw))
    })
}

fn parse_u32(raw: &str, field: &'static str) -> Result<u32, JackSessionError> {
    raw.parse::<u32>().map_err(|_| {
        JackSessionError::SnapshotFormatError(format!("u32 字段 {} 非法：{}", field, raw))
    })
}

fn parse_u64(raw: &str, field: &'static str) -> Result<u64, JackSessionError> {
    raw.parse::<u64>().map_err(|_| {
        JackSessionError::SnapshotFormatError(format!("u64 字段 {} 非法：{}", field, raw))
    })
}

fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for b in bytes {
        hash ^= u32::from(*b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

#[cfg(test)]
mod tests;
