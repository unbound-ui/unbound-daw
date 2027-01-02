use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;

type E = OscQuerySyncError;

#[derive(Debug, Clone, PartialEq)]
pub enum OscQuerySyncError {
    InvalidPath(String),
    NodeError(String),
    ClientError(String),
    AccessDenied(String, OscAccessMode),
    InvalidValue(String),
    SnapshotError(String),
}

impl fmt::Display for OscQuerySyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPath(m) => write!(f, "无效 OSC 路径：{m}"),
            Self::NodeError(m) => write!(f, "参数树节点错误：{m}"),
            Self::ClientError(m) => write!(f, "客户端状态错误：{m}"),
            Self::AccessDenied(p, a) => write!(f, "节点「{p}」权限（{a:?}）拒绝写入"),
            Self::InvalidValue(m) => write!(f, "参数值非法：{m}"),
            Self::SnapshotError(m) => write!(f, "快照重连错误：{m}"),
        }
    }
}

impl std::error::Error for OscQuerySyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscQueryAttributeKind {
    Type,
    Access,
    Value,
    Range,
    Unit,
    Clipmode,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscTypeTag {
    Int32,
    Float32,
    String,
    Bool,
}

impl OscTypeTag {
    pub fn code(self) -> &'static str {
        match self {
            Self::Int32 => "i",
            Self::Float32 => "f",
            Self::String => "s",
            Self::Bool => "T",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscAccessMode {
    NoValue,
    ReadOnly,
    WriteOnly,
    ReadWrite,
}

impl OscAccessMode {
    pub fn wire_code(self) -> u8 {
        match self {
            Self::NoValue => 0,
            Self::ReadOnly => 1,
            Self::WriteOnly => 2,
            Self::ReadWrite => 3,
        }
    }
    pub fn is_readable(self) -> bool {
        matches!(self, Self::ReadOnly | Self::ReadWrite)
    }
    pub fn is_writable(self) -> bool {
        matches!(self, Self::WriteOnly | Self::ReadWrite)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscClipMode {
    None,
    Low,
    High,
    Both,
}

impl OscClipMode {
    pub fn wire_name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Low => "low",
            Self::High => "high",
            Self::Both => "both",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscParamUnit {
    Normalized,
    Decibel,
    Hertz,
    Milliseconds,
    Pan,
    Custom(String),
}

impl OscParamUnit {
    pub fn wire_name(&self) -> &str {
        match self {
            Self::Normalized => "normalized",
            Self::Decibel => "dB",
            Self::Hertz => "Hz",
            Self::Milliseconds => "ms",
            Self::Pan => "pan",
            Self::Custom(s) => s.as_str(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscScalarValue {
    Int32(i32),
    Float32(f32),
    Text(String),
    Bool(bool),
}

impl OscScalarValue {
    pub fn type_tag(&self) -> OscTypeTag {
        match self {
            Self::Int32(_) => OscTypeTag::Int32,
            Self::Float32(_) => OscTypeTag::Float32,
            Self::Text(_) => OscTypeTag::String,
            Self::Bool(_) => OscTypeTag::Bool,
        }
    }

    pub fn is_finite(&self) -> bool {
        !matches!(self, Self::Float32(v) if !v.is_finite())
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Int32(v) => Some(f64::from(*v)),
            Self::Float32(v) => Some(f64::from(*v)),
            _ => None,
        }
    }

    pub fn within_deadband(&self, other: &Self, db: f64) -> bool {
        match (self, other) {
            (Self::Float32(a), Self::Float32(b)) => (f64::from(*a) - f64::from(*b)).abs() <= db,
            (Self::Int32(a), Self::Int32(b)) => (f64::from(*a) - f64::from(*b)).abs() <= db,
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            _ => false,
        }
    }

    fn feed_hash(&self, h: &mut u64) {
        fnv1a(h, self.type_tag().code().as_bytes());
        match self {
            Self::Int32(v) => fnv1a(h, &v.to_le_bytes()),
            Self::Float32(v) => fnv1a(h, &v.to_bits().to_le_bytes()),
            Self::Text(s) => fnv1a(h, s.as_bytes()),
            Self::Bool(b) => fnv1a(h, &[u8::from(*b)]),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscRangeConstraint {
    Numeric(Option<f64>, Option<f64>, Option<f64>),
    DiscreteValues(Vec<String>),
}

impl OscRangeConstraint {
    pub fn validate(&self, p: &str) -> Result<(), E> {
        match self {
            Self::Numeric(min, max, step) => {
                let bad = min.is_some_and(|v| !v.is_finite())
                    || max.is_some_and(|v| !v.is_finite())
                    || matches!((min, max), (Some(lo), Some(hi)) if lo > hi)
                    || step.is_some_and(|s| !s.is_finite() || s <= 0.0);
                if bad {
                    Err(E::InvalidValue(format!("「{p}」数值范围配置非法")))
                } else {
                    Ok(())
                }
            }
            Self::DiscreteValues(v) if v.is_empty() => {
                Err(E::InvalidValue(format!("「{p}」离散列表为空")))
            }
            Self::DiscreteValues(_) => Ok(()),
        }
    }

    pub fn at_boundary(&self, val: &OscScalarValue, eps: f64) -> bool {
        matches!((self, val.as_f64()), (Self::Numeric(min, max, _), Some(v))
            if min.is_some_and(|lo| (v - lo).abs() <= eps) || max.is_some_and(|hi| (v - hi).abs() <= eps))
    }

    pub fn apply_clip(
        &self,
        p: &str,
        val: &OscScalarValue,
        mode: OscClipMode,
    ) -> Result<(OscScalarValue, bool), E> {
        if !val.is_finite() {
            return Err(E::InvalidValue(format!("「{p}」拒绝非有限浮点值")));
        }
        match self {
            Self::Numeric(min, max, step) => {
                let Some(mut cur) = val.as_f64() else {
                    return Ok((val.clone(), false));
                };
                let mut clipped = false;
                if let Some(lo) = *min
                    && cur < lo
                {
                    if !matches!(mode, OscClipMode::Low | OscClipMode::Both) {
                        return Err(E::InvalidValue(format!("「{p}」低于下界 {lo:.4}")));
                    }
                    (cur, clipped) = (lo, true);
                }
                if let Some(hi) = *max
                    && cur > hi
                {
                    if !matches!(mode, OscClipMode::High | OscClipMode::Both) {
                        return Err(E::InvalidValue(format!("「{p}」高于上界 {hi:.4}")));
                    }
                    (cur, clipped) = (hi, true);
                }
                if let Some(st) = *step {
                    let base = min.map_or(0.0, |lo| lo);
                    let q = (base + ((cur - base) / st).round() * st).clamp(
                        min.map_or(f64::NEG_INFINITY, |v| v),
                        max.map_or(f64::INFINITY, |v| v),
                    );
                    if (q - cur).abs() > f64::EPSILON {
                        (cur, clipped) = (q, true);
                    }
                }
                let out = match val {
                    OscScalarValue::Int32(_) => OscScalarValue::Int32(
                        cur.round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32,
                    ),
                    OscScalarValue::Float32(_) => OscScalarValue::Float32(cur as f32),
                    _ => val.clone(),
                };
                Ok((out, clipped))
            }
            Self::DiscreteValues(vals) => match val {
                OscScalarValue::Text(s) if !vals.iter().any(|x| x == s) => {
                    Err(E::InvalidValue(format!("「{p}」非法离散值「{s}」")))
                }
                _ => Ok((val.clone(), false)),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscParamNodeMeta {
    pub full_path: String,
    pub type_tag: Option<OscTypeTag>,
    pub access: OscAccessMode,
    pub range: Option<OscRangeConstraint>,
    pub unit: OscParamUnit,
    pub clip_mode: OscClipMode,
    pub critical: bool,
    pub default_value: Option<OscScalarValue>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum UpdateOrigin {
    LocalDaw,
    RemoteClient(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscTreeNode {
    pub meta: OscParamNodeMeta,
    pub current_value: Option<OscScalarValue>,
    pub version: u64,
    pub last_origin: UpdateOrigin,
    pub last_updated_ms: u64,
    pub children: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscHostInfo {
    pub name: String,
    pub osc_ip: String,
    pub osc_port: u16,
    pub ws_port: u16,
    pub extensions: BTreeSet<String>,
}

impl OscHostInfo {
    pub fn standard_daw(
        name: impl Into<String>,
        ip: impl Into<String>,
        osc_port: u16,
        ws_port: u16,
    ) -> Self {
        let exts = [
            "ACCESS", "VALUE", "RANGE", "UNIT", "CLIPMODE", "CRITICAL", "LISTEN", "IGNORE",
        ];
        Self {
            name: name.into(),
            osc_ip: ip.into(),
            osc_port,
            ws_port,
            extensions: exts.into_iter().map(String::from).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscQueryDiscoveryRequest {
    HostInfo,
    Tree(String),
    Attribute {
        path: String,
        attribute: OscQueryAttributeKind,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscQueryAttributeValue {
    Text(String),
    Code(u8),
    Bool(bool),
    Scalar(OscScalarValue),
    Range(OscRangeConstraint),
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscQueryDiscoveryResponse {
    HostInfo(OscHostInfo),
    TreeSnapshot {
        root_path: String,
        tree_epoch: u64,
        nodes: BTreeMap<String, OscTreeNode>,
    },
    SingleAttribute {
        path: String,
        attribute: OscQueryAttributeKind,
        value: OscQueryAttributeValue,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubscriptionOp {
    ListenPath,
    ListenPrefix,
    IgnorePath,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClientSubscriptionState {
    pub explicit_listen: BTreeSet<String>,
    pub prefix_listen: BTreeSet<String>,
    pub explicit_ignore: BTreeSet<String>,
}

impl ClientSubscriptionState {
    pub fn total_rules(&self) -> usize {
        self.explicit_listen.len() + self.prefix_listen.len() + self.explicit_ignore.len()
    }

    pub fn matches_path(&self, path: &str) -> bool {
        !self.explicit_ignore.contains(path)
            && (self.explicit_listen.contains(path)
                || self.prefix_listen.iter().any(|p| {
                    p == "/"
                        || path == p
                        || path
                            .strip_prefix(p.as_str())
                            .is_some_and(|r| r.starts_with('/'))
                }))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscThrottleConfig {
    pub min_emit_interval_ms: u64,
    pub max_burst_per_client: usize,
    pub float_deadband: f64,
    pub echo_window_ms: u64,
    pub max_pending_coalesced: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReconnectSnapshotConfig {
    pub max_subscriptions_per_client: usize,
    pub max_entries_per_chunk: usize,
    pub max_buffered_deltas_during_sync: usize,
    pub delta_journal_capacity: usize,
    pub heartbeat_timeout_ms: u64,
    pub touch_lease_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutboundOscFrame {
    pub target_client_id: String,
    pub path: String,
    pub value: OscScalarValue,
    pub version: u64,
    pub global_seq: u64,
    pub critical: bool,
    pub coalesced_count: u64,
    pub emitted_at_ms: u64,
}

type PendingItem = (String, OscScalarValue, u64, u64, bool, u64, u64);
type EchoGuard = (OscScalarValue, u64, u64);
type LastSent = (OscScalarValue, u64);
type JournalRec = (u64, String, OscScalarValue, u64, bool);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolutionPolicy {
    OptimisticVersionRequired,
    DawAuthoritative,
    LastWriteWinsByTimestamp,
    TouchPriority,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamWriteRequest {
    pub path: String,
    pub value: OscScalarValue,
    pub origin: UpdateOrigin,
    pub base_version: Option<u64>,
    pub client_timestamp_ms: u64,
    pub touch_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConflictArbitrationOutcome {
    Accepted {
        path: String,
        new_version: u64,
        global_seq: u64,
        applied_value: OscScalarValue,
        clipped: bool,
    },
    RejectedStaleVersion {
        path: String,
        server_version: u64,
        server_value: Option<OscScalarValue>,
    },
    RejectedTouchLocked {
        path: String,
        touch_owner: UpdateOrigin,
        expires_at_ms: u64,
    },
    RejectedPolicySuperseded {
        path: String,
        server_version: u64,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotEntry {
    pub path: String,
    pub type_tag: OscTypeTag,
    pub access: OscAccessMode,
    pub unit: OscParamUnit,
    pub clip_mode: OscClipMode,
    pub value: OscScalarValue,
    pub version: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotChunk {
    pub session_id: u64,
    pub chunk_index: usize,
    pub total_chunks: usize,
    pub tree_epoch: u64,
    pub snapshot_global_seq: u64,
    pub entries: Vec<SnapshotEntry>,
    pub checksum_fnv64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReconnectPlan {
    IncrementalCatchup {
        from_seq: u64,
        to_seq: u64,
        frames: Vec<OutboundOscFrame>,
    },
    FullSnapshotRequired {
        session_id: u64,
        tree_epoch: u64,
        snapshot_global_seq: u64,
        total_entries: usize,
        chunks: Vec<SnapshotChunk>,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClientLinkState {
    Connected(u64, u64, u64),
    Disconnected(u64, u64, u64),
    ResyncingSnapshot {
        sid: u64,
        epoch: u64,
        snap_seq: u64,
        total_chunks: usize,
        next_idx: usize,
        buffered: BTreeMap<String, OutboundOscFrame>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OscSyncCounters {
    pub emitted: u64,
    pub coalesced: u64,
    pub echo_suppressed: u64,
    pub deadband_dropped: u64,
    pub writes_accepted: u64,
    pub writes_rejected: u64,
    pub reconnects_incremental: u64,
    pub reconnects_full_snapshot: u64,
    pub snapshot_chunks_acked: u64,
    pub heartbeat_timeouts: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscSyncDiagnostics {
    pub tree_epoch: u64,
    pub global_seq: u64,
    pub node_count: usize,
    pub client_counts: (usize, usize, usize),
    pub pending_frames: usize,
    pub state_checksum_fnv64: u64,
    pub counters: OscSyncCounters,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscQueryParamTreeSyncEngine {
    pub host_info: OscHostInfo,
    nodes: BTreeMap<String, OscTreeNode>,
    tree_epoch: u64,
    subscriptions: BTreeMap<String, ClientSubscriptionState>,
    throttle: OscThrottleConfig,
    pending: BTreeMap<(String, String), PendingItem>,
    last_sent: BTreeMap<(String, String), LastSent>,
    echo_guards: BTreeMap<(String, String), EchoGuard>,
    policy: ConflictResolutionPolicy,
    reconnect: ReconnectSnapshotConfig,
    links: BTreeMap<String, ClientLinkState>,
    touch_leases: BTreeMap<String, (UpdateOrigin, u64)>,
    journal: VecDeque<JournalRec>,
    global_seq: u64,
    next_sid: u64,
    counters: OscSyncCounters,
}

impl OscQueryParamTreeSyncEngine {
    pub fn new(
        host_info: OscHostInfo,
        policy: ConflictResolutionPolicy,
        throttle: OscThrottleConfig,
        reconnect: ReconnectSnapshotConfig,
    ) -> Result<Self, E> {
        let bad = [
            throttle.max_burst_per_client,
            throttle.max_pending_coalesced,
            reconnect.max_subscriptions_per_client,
            reconnect.max_entries_per_chunk,
            reconnect.max_buffered_deltas_during_sync,
            reconnect.delta_journal_capacity,
        ]
        .contains(&0)
            || !throttle.float_deadband.is_finite()
            || throttle.float_deadband < 0.0
            || reconnect.heartbeat_timeout_ms == 0
            || reconnect.touch_lease_ms == 0;
        if bad {
            return Err(E::InvalidValue("同步引擎配置参数非法".into()));
        }
        let nodes = BTreeMap::from([("/".into(), make_container("/", 0, 0))]);
        Ok(Self {
            host_info,
            nodes,
            tree_epoch: 1,
            subscriptions: BTreeMap::new(),
            throttle,
            pending: BTreeMap::new(),
            last_sent: BTreeMap::new(),
            echo_guards: BTreeMap::new(),
            policy,
            reconnect,
            links: BTreeMap::new(),
            touch_leases: BTreeMap::new(),
            journal: VecDeque::new(),
            global_seq: 0,
            next_sid: 1,
            counters: OscSyncCounters::default(),
        })
    }

    pub fn tree_epoch(&self) -> u64 {
        self.tree_epoch
    }

    pub fn set_policy(&mut self, policy: ConflictResolutionPolicy) {
        self.policy = policy;
    }

    pub fn client_link_state(&self, cid: &str) -> Option<&ClientLinkState> {
        self.links.get(cid)
    }

    pub fn is_subscribed(&self, cid: &str, path: &str) -> bool {
        self.subscriptions
            .get(cid)
            .is_some_and(|s| s.matches_path(path))
    }

    pub fn register_parameter(
        &mut self,
        meta: OscParamNodeMeta,
        init: Option<OscScalarValue>,
        now_ms: u64,
    ) -> Result<u64, E> {
        validate_osc_path(&meta.full_path)?;
        if let Some(r) = &meta.range {
            r.validate(&meta.full_path)?;
        }
        if self.nodes.contains_key(&meta.full_path) {
            return Err(E::NodeError(format!("节点「{}」已存在", meta.full_path)));
        }
        let val = match init.or_else(|| meta.default_value.clone()) {
            Some(v) => {
                let Some(tag) = meta.type_tag else {
                    return Err(E::InvalidValue("容器节点无直接值".into()));
                };
                if v.type_tag() != tag || !v.is_finite() {
                    return Err(E::InvalidValue("类型不匹配或非有限浮点值".into()));
                }
                match &meta.range {
                    Some(r) => Some(r.apply_clip(&meta.full_path, &v, meta.clip_mode)?.0),
                    None => Some(v),
                }
            }
            None => None,
        };
        let mut parent = String::from("/");
        let segs: Vec<&str> = meta.full_path[1..].split('/').collect();
        for seg in &segs[..segs.len().saturating_sub(1)] {
            let cur = if parent == "/" {
                format!("/{seg}")
            } else {
                format!("{parent}/{seg}")
            };
            if !self.nodes.contains_key(&cur) {
                if let Some(pn) = self.nodes.get_mut(&parent) {
                    pn.children.insert(cur.clone());
                }
                self.nodes
                    .insert(cur.clone(), make_container(&cur, 1, now_ms));
            }
            parent = cur;
        }
        if let Some(pn) = self.nodes.get_mut(&parent) {
            pn.children.insert(meta.full_path.clone());
        }
        self.nodes
            .insert(meta.full_path.clone(), make_node(meta, val, 1, now_ms));
        inc(&mut self.tree_epoch);
        Ok(self.tree_epoch)
    }

    pub fn handle_discovery(
        &self,
        req: &OscQueryDiscoveryRequest,
    ) -> Result<OscQueryDiscoveryResponse, E> {
        use OscQueryAttributeKind as A;
        use OscQueryAttributeValue as V;
        use OscQueryDiscoveryRequest as Q;
        use OscQueryDiscoveryResponse as R;
        match req {
            Q::HostInfo => Ok(R::HostInfo(self.host_info.clone())),
            Q::Tree(root) => {
                validate_osc_path(root)?;
                if !self.nodes.contains_key(root) {
                    return Err(E::NodeError(format!("未找到节点「{root}」")));
                }
                let pfx = if root == "/" {
                    "/".into()
                } else {
                    format!("{root}/")
                };
                let nodes = self
                    .nodes
                    .iter()
                    .filter(|(p, _)| *p == root || root == "/" || p.starts_with(&pfx))
                    .map(|(p, n)| (p.clone(), n.clone()))
                    .collect();
                Ok(R::TreeSnapshot {
                    root_path: root.clone(),
                    tree_epoch: self.tree_epoch,
                    nodes,
                })
            }
            Q::Attribute { path, attribute } => {
                validate_osc_path(path)?;
                let Some(n) = self.nodes.get(path) else {
                    return Err(E::NodeError(format!("未找到节点「{path}」")));
                };
                let miss = || {
                    E::NodeError(format!(
                        "节点「{path}」无属性「{}」",
                        format!("{attribute:?}")
                    ))
                };
                let value = match attribute {
                    A::Type => V::Text(n.meta.type_tag.ok_or_else(miss)?.code().into()),
                    A::Access => V::Code(n.meta.access.wire_code()),
                    A::Value => V::Scalar(n.current_value.clone().ok_or_else(miss)?),
                    A::Range => V::Range(n.meta.range.clone().ok_or_else(miss)?),
                    A::Unit => V::Text(n.meta.unit.wire_name().into()),
                    A::Clipmode => V::Text(n.meta.clip_mode.wire_name().into()),
                    A::Critical => V::Bool(n.meta.critical),
                };
                Ok(R::SingleAttribute {
                    path: path.clone(),
                    attribute: *attribute,
                    value,
                })
            }
        }
    }

    pub fn connect_client(&mut self, cid: impl Into<String>, now_ms: u64) -> Result<(), E> {
        let id = cid.into();
        if id.trim().is_empty() || self.subscriptions.contains_key(&id) {
            return Err(E::ClientError(format!("客户端「{id}」非法或已注册")));
        }
        self.subscriptions
            .insert(id.clone(), ClientSubscriptionState::default());
        self.links.insert(
            id,
            ClientLinkState::Connected(now_ms, self.tree_epoch, self.global_seq),
        );
        Ok(())
    }

    pub fn update_subscription(
        &mut self,
        cid: &str,
        path: &str,
        op: SubscriptionOp,
    ) -> Result<(), E> {
        use SubscriptionOp as Op;
        validate_osc_path(path)?;
        let limit = self.reconnect.max_subscriptions_per_client;
        let Some(s) = self.subscriptions.get_mut(cid) else {
            return Err(E::ClientError(format!("未找到客户端「{cid}」")));
        };
        let exists = match op {
            Op::ListenPath => {
                s.explicit_ignore.remove(path);
                s.explicit_listen.contains(path)
            }
            Op::ListenPrefix => s.prefix_listen.contains(path),
            Op::IgnorePath => {
                s.explicit_listen.remove(path);
                s.explicit_ignore.contains(path)
            }
        };
        if !exists && s.total_rules() >= limit {
            return Err(E::ClientError(format!(
                "客户端「{cid}」订阅数超过上限 {limit}"
            )));
        }
        let set = match op {
            Op::ListenPath => &mut s.explicit_listen,
            Op::ListenPrefix => &mut s.prefix_listen,
            Op::IgnorePath => &mut s.explicit_ignore,
        };
        set.insert(path.into());
        Ok(())
    }

    pub fn sweep_stale_heartbeats(&mut self, now_ms: u64) -> Vec<String> {
        let to = self.reconnect.heartbeat_timeout_ms;
        let stale: Vec<String> = self
            .links
            .iter()
            .filter_map(|(c, s)| {
                matches!(s, ClientLinkState::Connected(t, _, _) if now_ms.saturating_sub(*t) >= to)
                    .then(|| c.clone())
            })
            .collect();
        for c in &stale {
            let _ = self.mark_client_disconnected(c, now_ms);
            inc(&mut self.counters.heartbeat_timeouts);
        }
        stale
    }

    pub fn mark_client_disconnected(&mut self, cid: &str, now_ms: u64) -> Result<(), E> {
        let Some(cur) = self.links.get(cid).cloned() else {
            return Err(E::ClientError(format!("未找到客户端「{cid}」")));
        };
        let (ep, sq) = match cur {
            ClientLinkState::Connected(_, e, s)
            | ClientLinkState::Disconnected(_, e, s)
            | ClientLinkState::ResyncingSnapshot {
                epoch: e,
                snap_seq: s,
                ..
            } => (e, s),
        };
        self.links
            .insert(cid.into(), ClientLinkState::Disconnected(now_ms, ep, sq));
        self.clear_client_throttle(cid);
        self.touch_leases
            .retain(|_, (o, _)| !matches!(o, UpdateOrigin::RemoteClient(c) if c == cid));
        Ok(())
    }

    pub fn release_touch(&mut self, path: &str, origin: &UpdateOrigin) -> Result<bool, E> {
        validate_osc_path(path)?;
        Ok(self
            .touch_leases
            .get(path)
            .is_some_and(|(o, _)| o == origin)
            && self.touch_leases.remove(path).is_some())
    }

    pub fn apply_write(
        &mut self,
        req: ParamWriteRequest,
        now_ms: u64,
    ) -> Result<ConflictArbitrationOutcome, E> {
        validate_osc_path(&req.path)?;
        if let UpdateOrigin::RemoteClient(cid) = &req.origin {
            let Some(st) = self.links.get_mut(cid) else {
                return Err(E::ClientError(format!("未找到客户端「{cid}」")));
            };
            if let ClientLinkState::Connected(seen, _, _) = st {
                *seen = now_ms;
            }
        }
        let Some(node) = self.nodes.get(&req.path).cloned() else {
            return Err(E::NodeError(format!("未找到节点「{}」", req.path)));
        };
        if matches!(req.origin, UpdateOrigin::RemoteClient(_)) && !node.meta.access.is_writable() {
            return Err(E::AccessDenied(req.path, node.meta.access));
        }
        if node.meta.type_tag != Some(req.value.type_tag()) || !req.value.is_finite() {
            return Err(E::InvalidValue("节点无值、类型不匹配或非有限浮点值".into()));
        }
        if let Some(rej) = self.check_conflict(&req, &node, now_ms) {
            inc(&mut self.counters.writes_rejected);
            return Ok(rej);
        }
        let (applied, clipped) = match &node.meta.range {
            Some(r) => r.apply_clip(&req.path, &req.value, node.meta.clip_mode)?,
            None => (req.value.clone(), false),
        };
        let at_edge = node
            .meta
            .range
            .as_ref()
            .is_some_and(|r| r.at_boundary(&applied, self.throttle.float_deadband));
        if req.touch_active {
            self.touch_leases.insert(
                req.path.clone(),
                (
                    req.origin.clone(),
                    now_ms.saturating_add(self.reconnect.touch_lease_ms),
                ),
            );
        }
        let new_ver = node.version.saturating_add(1);
        inc(&mut self.global_seq);
        let seq = self.global_seq;
        if let Some(n) = self.nodes.get_mut(&req.path) {
            (n.current_value, n.version, n.last_origin, n.last_updated_ms) = (
                Some(applied.clone()),
                new_ver,
                req.origin.clone(),
                req.client_timestamp_ms.max(now_ms),
            );
        }
        if let UpdateOrigin::RemoteClient(cid) = &req.origin {
            self.echo_guards.insert(
                (cid.clone(), req.path.clone()),
                (
                    applied.clone(),
                    new_ver,
                    now_ms.saturating_add(self.throttle.echo_window_ms),
                ),
            );
        }
        if node.meta.access.is_readable() {
            if self.journal.len() >= self.reconnect.delta_journal_capacity {
                self.journal.pop_front();
            }
            self.journal.push_back((
                seq,
                req.path.clone(),
                applied.clone(),
                new_ver,
                node.meta.critical,
            ));
            self.fanout(
                &req.path,
                &applied,
                new_ver,
                seq,
                node.meta.critical,
                at_edge,
                &req.origin,
                now_ms,
            )?;
        }
        inc(&mut self.counters.writes_accepted);
        Ok(ConflictArbitrationOutcome::Accepted {
            path: req.path,
            new_version: new_ver,
            global_seq: seq,
            applied_value: applied,
            clipped,
        })
    }

    fn check_conflict(
        &mut self,
        req: &ParamWriteRequest,
        node: &OscTreeNode,
        now_ms: u64,
    ) -> Option<ConflictArbitrationOutcome> {
        use ConflictArbitrationOutcome as O;
        use ConflictResolutionPolicy as P;
        let path = req.path.clone();
        if let Some((owner, exp)) = self.touch_leases.get(&path).cloned() {
            if now_ms > exp {
                self.touch_leases.remove(&path);
            } else if self.policy == P::TouchPriority && owner != req.origin {
                return Some(O::RejectedTouchLocked {
                    path,
                    touch_owner: owner,
                    expires_at_ms: exp,
                });
            }
        }
        match self.policy {
            P::OptimisticVersionRequired if req.base_version != Some(node.version) => {
                Some(O::RejectedStaleVersion {
                    path,
                    server_version: node.version,
                    server_value: node.current_value.clone(),
                })
            }
            P::DawAuthoritative
                if matches!(req.origin, UpdateOrigin::RemoteClient(_))
                    && req.base_version.is_some_and(|v| v < node.version)
                    && node.last_origin == UpdateOrigin::LocalDaw =>
            {
                Some(O::RejectedPolicySuperseded {
                    path,
                    server_version: node.version,
                    reason: "本地 DAW 权威版本优先".into(),
                })
            }
            P::LastWriteWinsByTimestamp
                if req.client_timestamp_ms < node.last_updated_ms
                    || (req.client_timestamp_ms == node.last_updated_ms
                        && matches!(
                            (&req.origin, &node.last_origin),
                            (UpdateOrigin::RemoteClient(_), UpdateOrigin::LocalDaw)
                        )) =>
            {
                Some(O::RejectedPolicySuperseded {
                    path,
                    server_version: node.version,
                    reason: "时间戳早于服务端最新状态".into(),
                })
            }
            _ => None,
        }
    }

    pub fn flush_outbound(&mut self, now_ms: u64) -> Vec<OutboundOscFrame> {
        self.echo_guards.retain(|_, e| now_ms <= e.2);
        let mut by_client: BTreeMap<String, Vec<(String, bool, u64)>> = BTreeMap::new();
        for ((cid, path), it) in &self.pending {
            let due = it.4
                || self
                    .last_sent
                    .get(&(cid.clone(), path.clone()))
                    .map_or(true, |p| {
                        now_ms.saturating_sub(p.1) >= self.throttle.min_emit_interval_ms
                    });
            if due {
                by_client
                    .entry(cid.clone())
                    .or_default()
                    .push((path.clone(), it.4, it.5));
            }
        }
        let mut out = Vec::new();
        for (cid, mut list) in by_client {
            list.sort_by(|a, b| {
                b.1.cmp(&a.1)
                    .then_with(|| a.2.cmp(&b.2))
                    .then_with(|| a.0.cmp(&b.0))
            });
            for (path, _, _) in list.into_iter().take(self.throttle.max_burst_per_client) {
                if let Some(it) = self.pending.remove(&(cid.clone(), path.clone())) {
                    self.last_sent
                        .insert((cid.clone(), path), (it.1.clone(), now_ms));
                    inc(&mut self.counters.emitted);
                    if let Some(ClientLinkState::Connected(_, ep, sq)) = self.links.get_mut(&cid) {
                        *sq = (*sq).max(it.3);
                        *ep = self.tree_epoch;
                    }
                    out.push(mk_frame(&cid, it.0, it.1, it.2, it.3, it.4, it.6, now_ms));
                }
            }
        }
        out
    }

    pub fn reconnect_client(
        &mut self,
        cid: &str,
        last_epoch: u64,
        last_seq: u64,
        force_full: bool,
        now_ms: u64,
    ) -> Result<ReconnectPlan, E> {
        if !self.links.contains_key(cid) {
            return Err(E::ClientError(format!("未找到客户端「{cid}」")));
        }
        self.clear_client_throttle(cid);
        let can_inc = !force_full
            && last_epoch == self.tree_epoch
            && last_seq <= self.global_seq
            && self
                .journal
                .front()
                .map_or(last_seq == self.global_seq, |r| {
                    last_seq.saturating_add(1) >= r.0
                });
        if can_inc {
            let frames = self
                .journal
                .iter()
                .filter(|r| r.0 > last_seq && self.is_subscribed(cid, &r.1))
                .map(|r| mk_frame(cid, r.1.clone(), r.2.clone(), r.3, r.0, r.4, 0, now_ms))
                .collect();
            self.links.insert(
                cid.into(),
                ClientLinkState::Connected(now_ms, self.tree_epoch, self.global_seq),
            );
            inc(&mut self.counters.reconnects_incremental);
            return Ok(ReconnectPlan::IncrementalCatchup {
                from_seq: last_seq,
                to_seq: self.global_seq,
                frames,
            });
        }
        let reason = if force_full {
            "客户端显式请求全量快照".into()
        } else if last_epoch != self.tree_epoch {
            format!("参数树代次变更（{last_epoch} -> {}）", self.tree_epoch)
        } else {
            "增量日志窗口已回卷".into()
        };
        let entries: Vec<SnapshotEntry> = self
            .nodes
            .iter()
            .filter(|(p, n)| {
                n.meta.access.is_readable()
                    && n.current_value.is_some()
                    && self.is_subscribed(cid, p)
            })
            .filter_map(|(_, n)| {
                Some(SnapshotEntry {
                    path: n.meta.full_path.clone(),
                    type_tag: n.meta.type_tag?,
                    access: n.meta.access,
                    unit: n.meta.unit.clone(),
                    clip_mode: n.meta.clip_mode,
                    value: n.current_value.clone()?,
                    version: n.version,
                })
            })
            .collect();
        let (sid, ep, sq, total_entries) = (
            self.next_sid,
            self.tree_epoch,
            self.global_seq,
            entries.len(),
        );
        inc(&mut self.next_sid);
        let groups: Vec<Vec<SnapshotEntry>> = if total_entries == 0 {
            vec![Vec::new()]
        } else {
            entries
                .chunks(self.reconnect.max_entries_per_chunk)
                .map(|s| s.to_vec())
                .collect()
        };
        let total_chunks = groups.len();
        let chunks = groups
            .into_iter()
            .enumerate()
            .map(|(idx, ce)| SnapshotChunk {
                session_id: sid,
                chunk_index: idx,
                total_chunks,
                tree_epoch: ep,
                snapshot_global_seq: sq,
                checksum_fnv64: compute_snapshot_chunk_checksum(sid, idx, ep, sq, &ce),
                entries: ce,
            })
            .collect();
        self.links.insert(
            cid.into(),
            ClientLinkState::ResyncingSnapshot {
                sid,
                epoch: ep,
                snap_seq: sq,
                total_chunks,
                next_idx: 0,
                buffered: BTreeMap::new(),
            },
        );
        inc(&mut self.counters.reconnects_full_snapshot);
        Ok(ReconnectPlan::FullSnapshotRequired {
            session_id: sid,
            tree_epoch: ep,
            snapshot_global_seq: sq,
            total_entries,
            chunks,
            reason,
        })
    }

    pub fn ack_snapshot_chunk(
        &mut self,
        cid: &str,
        sid: u64,
        idx: usize,
        now_ms: u64,
    ) -> Result<Option<Vec<OutboundOscFrame>>, E> {
        let Some(ClientLinkState::ResyncingSnapshot {
            sid: csid,
            epoch,
            snap_seq,
            total_chunks,
            next_idx,
            buffered,
        }) = self.links.get_mut(cid)
        else {
            return Err(E::SnapshotError(format!(
                "客户端「{cid}」无进行中的快照会话"
            )));
        };
        if *csid != sid || idx != *next_idx {
            return Err(E::SnapshotError(format!(
                "会话 {sid} 或分片索引 {idx} 不匹配"
            )));
        }
        *next_idx = next_idx.saturating_add(1);
        inc(&mut self.counters.snapshot_chunks_acked);
        if *next_idx < *total_chunks {
            return Ok(None);
        }
        let mut deltas: Vec<OutboundOscFrame> = buffered.values().cloned().collect();
        deltas.sort_by(|a, b| {
            a.global_seq
                .cmp(&b.global_seq)
                .then_with(|| a.path.cmp(&b.path))
        });
        let (ep, sq) = (
            *epoch,
            deltas
                .iter()
                .map(|f| f.global_seq)
                .max()
                .map_or(*snap_seq, |v| v),
        );
        self.links
            .insert(cid.into(), ClientLinkState::Connected(now_ms, ep, sq));
        Ok(Some(deltas))
    }

    pub fn diagnostics(&self) -> OscSyncDiagnostics {
        let (mut c, mut d, mut r, mut h) = (0, 0, 0, FNV_OFFSET);
        for st in self.links.values() {
            match st {
                ClientLinkState::Connected(..) => c += 1,
                ClientLinkState::Disconnected(..) => d += 1,
                _ => r += 1,
            }
        }
        for b in [self.tree_epoch.to_le_bytes(), self.global_seq.to_le_bytes()] {
            fnv1a(&mut h, &b);
        }
        for (p, n) in &self.nodes {
            fnv1a(&mut h, p.as_bytes());
            fnv1a(&mut h, &n.version.to_le_bytes());
            if let Some(v) = &n.current_value {
                v.feed_hash(&mut h);
            }
        }
        OscSyncDiagnostics {
            tree_epoch: self.tree_epoch,
            global_seq: self.global_seq,
            node_count: self.nodes.len(),
            client_counts: (c, d, r),
            pending_frames: self.pending.len(),
            state_checksum_fnv64: h,
            counters: self.counters.clone(),
        }
    }

    fn clear_client_throttle(&mut self, cid: &str) {
        self.pending.retain(|(c, _), _| c != cid);
        self.last_sent.retain(|(c, _), _| c != cid);
        self.echo_guards.retain(|(c, _), _| c != cid);
    }

    #[allow(clippy::too_many_arguments)]
    fn fanout(
        &mut self,
        path: &str,
        val: &OscScalarValue,
        ver: u64,
        seq: u64,
        critical: bool,
        at_edge: bool,
        origin: &UpdateOrigin,
        now_ms: u64,
    ) -> Result<(), E> {
        let subs: Vec<String> = self
            .subscriptions
            .iter()
            .filter(|(_, s)| s.matches_path(path))
            .map(|(id, _)| id.clone())
            .collect();
        let (max_buf, db) = (
            self.reconnect.max_buffered_deltas_during_sync,
            self.throttle.float_deadband,
        );
        for cid in subs {
            match self.links.get_mut(&cid) {
                Some(ClientLinkState::Connected(..)) => {
                    let key = (cid.clone(), path.into());
                    if matches!(origin, UpdateOrigin::RemoteClient(oc) if oc == &cid)
                        && self.echo_guards.get(&key).is_some_and(|g| {
                            now_ms <= g.2 && g.1 == ver && g.0.within_deadband(val, db)
                        })
                    {
                        inc(&mut self.counters.echo_suppressed);
                        continue;
                    }
                    if !critical
                        && !at_edge
                        && !self.pending.contains_key(&key)
                        && self
                            .last_sent
                            .get(&key)
                            .is_some_and(|p| p.0.within_deadband(val, db))
                    {
                        inc(&mut self.counters.deadband_dropped);
                        continue;
                    }
                    if let Some(ex) = self.pending.get_mut(&key) {
                        (ex.1, ex.2, ex.3, ex.4) = (val.clone(), ver, seq, ex.4 || critical);
                        inc(&mut ex.6);
                        inc(&mut self.counters.coalesced);
                        continue;
                    }
                    if self.pending.len() >= self.throttle.max_pending_coalesced {
                        if let Some(vk) = self
                            .pending
                            .iter()
                            .filter(|(_, i)| !i.4)
                            .min_by_key(|(_, i)| i.5)
                            .map(|(k, _)| k.clone())
                        {
                            self.pending.remove(&vk);
                        }
                    }
                    self.pending.insert(
                        key,
                        (path.into(), val.clone(), ver, seq, critical, now_ms, 0),
                    );
                }
                Some(ClientLinkState::ResyncingSnapshot {
                    snap_seq, buffered, ..
                }) if seq > *snap_seq => {
                    if !buffered.contains_key(path) && buffered.len() >= max_buf {
                        return Err(E::SnapshotError(format!("重连增量缓冲超限（{max_buf}）")));
                    }
                    buffered.insert(
                        path.into(),
                        mk_frame(
                            &cid,
                            path.into(),
                            val.clone(),
                            ver,
                            seq,
                            critical,
                            0,
                            now_ms,
                        ),
                    );
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn mk_frame(
    cid: &str,
    path: String,
    value: OscScalarValue,
    version: u64,
    global_seq: u64,
    critical: bool,
    coalesced_count: u64,
    emitted_at_ms: u64,
) -> OutboundOscFrame {
    OutboundOscFrame {
        target_client_id: cid.into(),
        path,
        value,
        version,
        global_seq,
        critical,
        coalesced_count,
        emitted_at_ms,
    }
}

fn inc(v: &mut u64) {
    *v = v.saturating_add(1);
}

fn make_container(path: &str, ver: u64, ts: u64) -> OscTreeNode {
    let meta = OscParamNodeMeta {
        full_path: path.into(),
        type_tag: None,
        access: OscAccessMode::NoValue,
        range: None,
        unit: OscParamUnit::Normalized,
        clip_mode: OscClipMode::None,
        critical: false,
        default_value: None,
    };
    make_node(meta, None, ver, ts)
}

fn make_node(
    meta: OscParamNodeMeta,
    val: Option<OscScalarValue>,
    ver: u64,
    ts: u64,
) -> OscTreeNode {
    OscTreeNode {
        meta,
        current_value: val,
        version: ver,
        last_origin: UpdateOrigin::LocalDaw,
        last_updated_ms: ts,
        children: BTreeSet::new(),
    }
}

pub fn validate_osc_path(path: &str) -> Result<(), E> {
    if path == "/" {
        return Ok(());
    }
    let bad = path.is_empty()
        || !path.starts_with('/')
        || path.ends_with('/')
        || path[1..].split('/').any(|s| {
            s.is_empty()
                || !s
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        });
    if bad {
        Err(E::InvalidPath(format!("「{path}」不符合 OSC 地址规范")))
    } else {
        Ok(())
    }
}

fn fnv1a(state: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *state = (*state ^ u64::from(b)).wrapping_mul(FNV_PRIME);
    }
}

pub fn compute_snapshot_chunk_checksum(
    sid: u64,
    idx: usize,
    epoch: u64,
    seq: u64,
    entries: &[SnapshotEntry],
) -> u64 {
    let mut h = FNV_OFFSET;
    for v in [sid, idx as u64, epoch, seq] {
        fnv1a(&mut h, &v.to_le_bytes());
    }
    for e in entries {
        fnv1a(&mut h, e.path.as_bytes());
        fnv1a(&mut h, &e.version.to_le_bytes());
        e.value.feed_hash(&mut h);
    }
    h
}

#[cfg(test)]
mod tests;
