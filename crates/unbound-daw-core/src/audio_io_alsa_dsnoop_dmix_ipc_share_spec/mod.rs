use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaShareMode {
    Dmix,
    Dsnoop,
}

impl AlsaShareMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Dmix => "dmix",
            Self::Dsnoop => "dsnoop",
        }
    }
}

impl fmt::Display for AlsaShareMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaSampleFormat {
    S16Le,
    S24Le,
    S24_3Le,
    S32Le,
    Float32Le,
    Float64Le,
}

impl AlsaSampleFormat {
    pub fn bytes_per_sample(&self) -> u32 {
        match self {
            Self::S16Le => 2,
            Self::S24_3Le => 3,
            Self::S24Le | Self::S32Le | Self::Float32Le => 4,
            Self::Float64Le => 8,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::S16Le => "S16_LE",
            Self::S24Le => "S24_LE",
            Self::S24_3Le => "S24_3LE",
            Self::S32Le => "S32_LE",
            Self::Float32Le => "FLOAT_LE",
            Self::Float64Le => "FLOAT64_LE",
        }
    }
}

impl fmt::Display for AlsaSampleFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IssueSeverity {
    Error,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IssueCode {
    InvalidIpcKey,
    InvalidIpcPermRange,
    MissingOwnerRw,
    WorldWritableForbidden,
    WorldReadableForbidden,
    ExecBitForbidden,
    MissingSharedGroupId,
    GroupRwRequired,
    IpcKeyAddUidBreaksSharing,
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidPeriodFrames,
    InvalidBufferFrames,
    BufferNotMultipleOfPeriod,
    InsufficientPeriods,
    TooManyPeriods,
    PeriodNotPowerOfTwo,
    InvalidMmapAlignment,
    PeriodBytesUnaligned,
    PeriodTimeDriftExceeded,
    BufferTimeDriftExceeded,
    LatencyOutOfRange,
    EmptyClientId,
    InvalidClientPid,
    TooManyClients,
    DuplicateClientId,
    ClientIpcKeyMismatch,
    ClientModeMismatch,
    ClientPermissionDenied,
    ClientSampleRateMismatch,
    ClientChannelMismatch,
    ClientFormatMismatch,
    ClientPeriodMismatch,
    ClientBufferMismatch,
    ClientMmapRequired,
    SlowptrForbidden,
    ImplicitResamplingWarning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationIssue {
    pub code: IssueCode,
    pub severity: IssueSeverity,
    pub client_id: Option<String>,
    pub message: String,
}

impl ValidationIssue {
    pub fn error(code: IssueCode, client_id: Option<String>, message: String) -> Self {
        Self {
            code,
            severity: IssueSeverity::Error,
            client_id,
            message,
        }
    }

    pub fn warning(code: IssueCode, client_id: Option<String>, message: String) -> Self {
        Self {
            code,
            severity: IssueSeverity::Warning,
            client_id,
            message,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IpcPermissionSpec {
    pub ipc_key: u32,
    pub ipc_perm: u16,
    pub ipc_gid: Option<u32>,
    pub owner_uid: u32,
    pub require_group_isolated: bool,
    pub allow_world_read: bool,
    pub allow_exec_bits: bool,
    pub ipc_key_add_uid: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlaveHardwareSpec {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub format: AlsaSampleFormat,
    pub period_size_frames: u32,
    pub buffer_size_frames: u32,
    pub period_time_us: Option<u32>,
    pub buffer_time_us: Option<u32>,
    pub mmap_aligned_bytes: u32,
    pub rate_convert_disabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareClientSpec {
    pub client_id: String,
    pub pid: u32,
    pub uid: u32,
    pub gid: u32,
    pub supplementary_gids: BTreeSet<u32>,
    pub mode: AlsaShareMode,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub format: AlsaSampleFormat,
    pub period_size_frames: u32,
    pub buffer_size_frames: u32,
    pub requested_ipc_key: u32,
    pub nonblock: bool,
    pub mmap_requested: bool,
    pub is_slowptr_enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationPolicy {
    pub max_clients: usize,
    pub min_periods: u32,
    pub max_periods: u32,
    pub max_time_drift_us: u32,
    pub require_power_of_two_period: bool,
    pub require_mmap_alignment: bool,
    pub require_mmap_requested: bool,
    pub forbid_slowptr_for_daw: bool,
    pub warn_on_implicit_resampling: bool,
    pub min_period_frames: u32,
    pub max_period_frames: u32,
    pub min_buffer_latency_us: u64,
    pub max_buffer_latency_us: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeometryMetrics {
    pub frame_bytes: u64,
    pub period_bytes: u64,
    pub buffer_bytes: u64,
    pub periods: u32,
    pub period_latency_us: u64,
    pub buffer_latency_us: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareBufferReport {
    pub valid: bool,
    pub mode: AlsaShareMode,
    pub ipc_key_effective: u32,
    pub ipc_perm_octal: String,
    pub metrics: Option<GeometryMetrics>,
    pub authorized_clients: BTreeSet<String>,
    pub rejected_clients: BTreeMap<String, Vec<IssueCode>>,
    pub mode_counts: BTreeMap<AlsaShareMode, usize>,
    pub issues: Vec<ValidationIssue>,
}

pub fn default_daw_policy() -> ValidationPolicy {
    ValidationPolicy {
        max_clients: 16,
        min_periods: 2,
        max_periods: 8,
        max_time_drift_us: 100,
        require_power_of_two_period: true,
        require_mmap_alignment: true,
        require_mmap_requested: false,
        forbid_slowptr_for_daw: true,
        warn_on_implicit_resampling: true,
        min_period_frames: 32,
        max_period_frames: 4096,
        min_buffer_latency_us: 500,
        max_buffer_latency_us: 100_000,
    }
}

pub fn default_ipc_spec(ipc_key: u32, ipc_gid: u32, owner_uid: u32) -> IpcPermissionSpec {
    IpcPermissionSpec {
        ipc_key,
        ipc_perm: 0o660,
        ipc_gid: Some(ipc_gid),
        owner_uid,
        require_group_isolated: true,
        allow_world_read: false,
        allow_exec_bits: false,
        ipc_key_add_uid: false,
    }
}

pub fn default_slave_spec(
    sample_rate_hz: u32,
    channels: u16,
    format: AlsaSampleFormat,
    period_frames: u32,
    periods: u32,
) -> Result<SlaveHardwareSpec, String> {
    if sample_rate_hz == 0 {
        return Err("采样率必须大于 0。".to_string());
    }
    if channels == 0 {
        return Err("声道数必须大于 0。".to_string());
    }
    if period_frames == 0 {
        return Err("周期帧数必须大于 0。".to_string());
    }
    if periods < 2 {
        return Err("周期数量至少为 2 以满足双缓冲要求。".to_string());
    }
    let buffer_size_frames = period_frames
        .checked_mul(periods)
        .ok_or_else(|| "缓冲帧数计算发生整数溢出。".to_string())?;
    Ok(SlaveHardwareSpec {
        sample_rate_hz,
        channels,
        format,
        period_size_frames: period_frames,
        buffer_size_frames,
        period_time_us: None,
        buffer_time_us: None,
        mmap_aligned_bytes: 64,
        rate_convert_disabled: true,
    })
}

pub fn format_ipc_perm_octal(perm: u16) -> String {
    format!("{perm:04o}")
}

pub fn derive_effective_ipc_key(base_key: u32, uid: u32, add_uid: bool) -> u32 {
    if add_uid {
        base_key.wrapping_add(uid)
    } else {
        base_key
    }
}

pub fn compute_aligned_period_frames(
    sample_rate_hz: u32,
    target_us: u32,
    prefer_power_of_two: bool,
) -> Result<u32, String> {
    if sample_rate_hz == 0 {
        return Err("采样率必须大于 0。".to_string());
    }
    if target_us == 0 {
        return Err("目标周期时长必须大于 0 微秒。".to_string());
    }
    let numerator = u64::from(sample_rate_hz)
        .checked_mul(u64::from(target_us))
        .ok_or_else(|| "计算周期帧数时发生整数溢出。".to_string())?;
    let raw_frames = numerator.div_ceil(1_000_000);
    if raw_frames == 0 || raw_frames > u64::from(u32::MAX) {
        return Err("计算得到的周期帧数超出有效范围。".to_string());
    }
    let frames_u32 = u32::try_from(raw_frames).map_err(|_| "周期帧数转换失败。".to_string())?;
    if !prefer_power_of_two {
        return Ok(frames_u32);
    }
    frames_u32
        .checked_next_power_of_two()
        .ok_or_else(|| "向上对齐至 2 的幂时发生整数溢出。".to_string())
}

pub fn validate_ipc_permissions(spec: &IpcPermissionSpec) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if spec.ipc_key == 0 {
        issues.push(ValidationIssue::error(
            IssueCode::InvalidIpcKey,
            None,
            "共享内存 IPC 键必须为非零正整数。".to_string(),
        ));
    }
    if spec.ipc_perm > 0o777 {
        issues.push(ValidationIssue::error(
            IssueCode::InvalidIpcPermRange,
            None,
            format!(
                "IPC 权限位 {} 超出标准八进制范围 0000..=0777。",
                format_ipc_perm_octal(spec.ipc_perm)
            ),
        ));
    }
    if spec.ipc_perm & 0o600 != 0o600 {
        issues.push(ValidationIssue::error(
            IssueCode::MissingOwnerRw,
            None,
            format!(
                "IPC 权限位 {} 缺少属主读写权限（至少需要 0600）。",
                format_ipc_perm_octal(spec.ipc_perm)
            ),
        ));
    }
    if spec.ipc_perm & 0o002 != 0 {
        issues.push(ValidationIssue::error(
            IssueCode::WorldWritableForbidden,
            None,
            format!(
                "IPC 权限位 {} 禁止开启其他用户写权限。",
                format_ipc_perm_octal(spec.ipc_perm)
            ),
        ));
    }
    if !spec.allow_world_read && spec.ipc_perm & 0o004 != 0 {
        issues.push(ValidationIssue::error(
            IssueCode::WorldReadableForbidden,
            None,
            format!(
                "IPC 权限位 {} 不允许向其他用户开放读权限。",
                format_ipc_perm_octal(spec.ipc_perm)
            ),
        ));
    }
    if !spec.allow_exec_bits && spec.ipc_perm & 0o111 != 0 {
        issues.push(ValidationIssue::error(
            IssueCode::ExecBitForbidden,
            None,
            format!(
                "IPC 权限位 {} 禁止为共享缓冲设置执行位。",
                format_ipc_perm_octal(spec.ipc_perm)
            ),
        ));
    }
    if spec.require_group_isolated {
        if spec.ipc_perm & 0o060 != 0o060 {
            issues.push(ValidationIssue::error(
                IssueCode::GroupRwRequired,
                None,
                "启用用户组隔离策略时必须授予组内读写权限（0060）。".to_string(),
            ));
        }
        if spec.ipc_gid.is_none() {
            issues.push(ValidationIssue::error(
                IssueCode::MissingSharedGroupId,
                None,
                "启用用户组隔离策略时必须显式指定共享音频组 GID。".to_string(),
            ));
        }
        if spec.ipc_key_add_uid {
            issues.push(ValidationIssue::error(
                IssueCode::IpcKeyAddUidBreaksSharing,
                None,
                "启用 ipc_key_add_uid 会按 UID 隔离键值，导致跨用户组共享失败。".to_string(),
            ));
        }
    }
    issues
}

pub fn validate_slave_geometry(
    spec: &SlaveHardwareSpec,
    policy: &ValidationPolicy,
) -> Result<GeometryMetrics, Vec<ValidationIssue>> {
    let mut issues = Vec::new();
    if spec.sample_rate_hz == 0 {
        issues.push(ValidationIssue::error(
            IssueCode::InvalidSampleRate,
            None,
            "从设备采样率必须大于 0。".to_string(),
        ));
    }
    if spec.channels == 0 {
        issues.push(ValidationIssue::error(
            IssueCode::InvalidChannelCount,
            None,
            "从设备声道数必须大于 0。".to_string(),
        ));
    }
    if spec.period_size_frames == 0
        || spec.period_size_frames < policy.min_period_frames
        || spec.period_size_frames > policy.max_period_frames
    {
        issues.push(ValidationIssue::error(
            IssueCode::InvalidPeriodFrames,
            None,
            format!(
                "周期帧数 {} 超出允许范围 {}..={}。",
                spec.period_size_frames, policy.min_period_frames, policy.max_period_frames
            ),
        ));
    }
    if policy.require_power_of_two_period
        && spec.period_size_frames != 0
        && !spec.period_size_frames.is_power_of_two()
    {
        issues.push(ValidationIssue::error(
            IssueCode::PeriodNotPowerOfTwo,
            None,
            format!("周期帧数 {} 必须为 2 的整数次幂。", spec.period_size_frames),
        ));
    }
    if spec.buffer_size_frames == 0 || spec.buffer_size_frames < spec.period_size_frames {
        issues.push(ValidationIssue::error(
            IssueCode::InvalidBufferFrames,
            None,
            format!(
                "缓冲总帧数 {} 必须大于等于周期帧数 {}。",
                spec.buffer_size_frames, spec.period_size_frames
            ),
        ));
    }
    let mut periods = 0_u32;
    if spec.period_size_frames > 0 && spec.buffer_size_frames >= spec.period_size_frames {
        if spec.buffer_size_frames % spec.period_size_frames != 0 {
            issues.push(ValidationIssue::error(
                IssueCode::BufferNotMultipleOfPeriod,
                None,
                format!(
                    "缓冲总帧数 {} 必须为周期帧数 {} 的整数倍。",
                    spec.buffer_size_frames, spec.period_size_frames
                ),
            ));
        } else {
            periods = spec.buffer_size_frames / spec.period_size_frames;
            if periods < policy.min_periods {
                issues.push(ValidationIssue::error(
                    IssueCode::InsufficientPeriods,
                    None,
                    format!("周期数量 {} 小于最小要求 {}。", periods, policy.min_periods),
                ));
            }
            if periods > policy.max_periods {
                issues.push(ValidationIssue::error(
                    IssueCode::TooManyPeriods,
                    None,
                    format!("周期数量 {} 超过最大限制 {}。", periods, policy.max_periods),
                ));
            }
        }
    }
    if policy.require_mmap_alignment
        && (spec.mmap_aligned_bytes == 0 || !spec.mmap_aligned_bytes.is_power_of_two())
    {
        issues.push(ValidationIssue::error(
            IssueCode::InvalidMmapAlignment,
            None,
            format!(
                "内存映射对齐字节数 {} 必须为大于 0 的 2 的幂。",
                spec.mmap_aligned_bytes
            ),
        ));
    }
    if policy.warn_on_implicit_resampling && !spec.rate_convert_disabled {
        issues.push(ValidationIssue::warning(
            IssueCode::ImplicitResamplingWarning,
            None,
            "未禁用隐式重采样，可能引入额外时钟抖动与延迟。".to_string(),
        ));
    }

    let frame_bytes =
        u64::from(spec.channels).saturating_mul(u64::from(spec.format.bytes_per_sample()));
    let period_bytes = frame_bytes.saturating_mul(u64::from(spec.period_size_frames));
    let buffer_bytes = frame_bytes.saturating_mul(u64::from(spec.buffer_size_frames));

    if policy.require_mmap_alignment
        && spec.mmap_aligned_bytes > 0
        && spec.mmap_aligned_bytes.is_power_of_two()
        && period_bytes > 0
        && period_bytes % u64::from(spec.mmap_aligned_bytes) != 0
    {
        issues.push(ValidationIssue::error(
            IssueCode::PeriodBytesUnaligned,
            None,
            format!(
                "单周期字节数 {} 未按 {} 字节对齐。",
                period_bytes, spec.mmap_aligned_bytes
            ),
        ));
    }

    let (period_latency_us, buffer_latency_us) = if spec.sample_rate_hz > 0 {
        let p_us = u64::from(spec.period_size_frames)
            .saturating_mul(1_000_000)
            .checked_div(u64::from(spec.sample_rate_hz))
            .unwrap_or(0);
        let b_us = u64::from(spec.buffer_size_frames)
            .saturating_mul(1_000_000)
            .checked_div(u64::from(spec.sample_rate_hz))
            .unwrap_or(0);
        (p_us, b_us)
    } else {
        (0, 0)
    };

    if spec.sample_rate_hz > 0 {
        if let Some(expected_p_us) = spec.period_time_us {
            let drift = u64::from(expected_p_us).abs_diff(period_latency_us);
            if drift > u64::from(policy.max_time_drift_us) {
                issues.push(ValidationIssue::error(
                    IssueCode::PeriodTimeDriftExceeded,
                    None,
                    format!(
                        "配置周期时长 {} 微秒与实际值 {} 微秒偏差超过上限 {} 微秒。",
                        expected_p_us, period_latency_us, policy.max_time_drift_us
                    ),
                ));
            }
        }
        if let Some(expected_b_us) = spec.buffer_time_us {
            let drift = u64::from(expected_b_us).abs_diff(buffer_latency_us);
            if drift > u64::from(policy.max_time_drift_us) {
                issues.push(ValidationIssue::error(
                    IssueCode::BufferTimeDriftExceeded,
                    None,
                    format!(
                        "配置缓冲时长 {} 微秒与实际值 {} 微秒偏差超过上限 {} 微秒。",
                        expected_b_us, buffer_latency_us, policy.max_time_drift_us
                    ),
                ));
            }
        }
        if buffer_latency_us < policy.min_buffer_latency_us
            || buffer_latency_us > policy.max_buffer_latency_us
        {
            issues.push(ValidationIssue::error(
                IssueCode::LatencyOutOfRange,
                None,
                format!(
                    "缓冲总延迟 {} 微秒超出允许范围 {}..={} 微秒。",
                    buffer_latency_us, policy.min_buffer_latency_us, policy.max_buffer_latency_us
                ),
            ));
        }
    }

    if issues.iter().any(|i| i.severity == IssueSeverity::Error) {
        Err(issues)
    } else {
        Ok(GeometryMetrics {
            frame_bytes,
            period_bytes,
            buffer_bytes,
            periods,
            period_latency_us,
            buffer_latency_us,
        })
    }
}

pub fn check_client_access(client: &ShareClientSpec, ipc: &IpcPermissionSpec) -> bool {
    if client.uid == ipc.owner_uid {
        return ipc.ipc_perm & 0o600 == 0o600;
    }
    if let Some(shared_gid) = ipc.ipc_gid
        && (client.gid == shared_gid || client.supplementary_gids.contains(&shared_gid))
        && ipc.ipc_perm & 0o060 == 0o060
    {
        return true;
    }
    ipc.allow_world_read && ipc.ipc_perm & 0o006 == 0o006
}

pub fn check_period_alignment(
    slave: &SlaveHardwareSpec,
    client: &ShareClientSpec,
) -> Result<(), Vec<ValidationIssue>> {
    let mut issues = Vec::new();
    let cid = Some(client.client_id.clone());
    if client.sample_rate_hz != slave.sample_rate_hz {
        issues.push(ValidationIssue::error(
            IssueCode::ClientSampleRateMismatch,
            cid.clone(),
            format!(
                "客户端 {} 采样率 {} 与从设备 {} 不一致。",
                client.client_id, client.sample_rate_hz, slave.sample_rate_hz
            ),
        ));
    }
    if client.channels != slave.channels {
        issues.push(ValidationIssue::error(
            IssueCode::ClientChannelMismatch,
            cid.clone(),
            format!(
                "客户端 {} 声道数 {} 与从设备 {} 不一致。",
                client.client_id, client.channels, slave.channels
            ),
        ));
    }
    if client.format != slave.format {
        issues.push(ValidationIssue::error(
            IssueCode::ClientFormatMismatch,
            cid.clone(),
            format!(
                "客户端 {} 采样格式 {} 与从设备 {} 不一致。",
                client.client_id, client.format, slave.format
            ),
        ));
    }
    if client.period_size_frames != slave.period_size_frames {
        issues.push(ValidationIssue::error(
            IssueCode::ClientPeriodMismatch,
            cid.clone(),
            format!(
                "客户端 {} 周期帧数 {} 与从设备 {} 未对齐。",
                client.client_id, client.period_size_frames, slave.period_size_frames
            ),
        ));
    }
    if client.buffer_size_frames != slave.buffer_size_frames {
        issues.push(ValidationIssue::error(
            IssueCode::ClientBufferMismatch,
            cid,
            format!(
                "客户端 {} 缓冲帧数 {} 与从设备 {} 未对齐。",
                client.client_id, client.buffer_size_frames, slave.buffer_size_frames
            ),
        ));
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
}

pub fn evaluate_share_session(
    mode: AlsaShareMode,
    ipc: &IpcPermissionSpec,
    slave: &SlaveHardwareSpec,
    clients: &[ShareClientSpec],
    policy: &ValidationPolicy,
) -> ShareBufferReport {
    let mut issues = validate_ipc_permissions(ipc);
    let metrics = match validate_slave_geometry(slave, policy) {
        Ok(m) => Some(m),
        Err(mut geo_issues) => {
            issues.append(&mut geo_issues);
            None
        }
    };

    if clients.len() > policy.max_clients {
        issues.push(ValidationIssue::error(
            IssueCode::TooManyClients,
            None,
            format!(
                "接入客户端数量 {} 超过最大上限 {}。",
                clients.len(),
                policy.max_clients
            ),
        ));
    }

    let mut seen_ids = BTreeSet::new();
    let mut authorized_clients = BTreeSet::new();
    let mut rejected_clients: BTreeMap<String, Vec<IssueCode>> = BTreeMap::new();
    let mut mode_counts: BTreeMap<AlsaShareMode, usize> = BTreeMap::new();

    for client in clients {
        let mut client_error_codes = Vec::new();
        *mode_counts.entry(client.mode).or_insert(0) += 1;

        if client.client_id.trim().is_empty() {
            issues.push(ValidationIssue::error(
                IssueCode::EmptyClientId,
                None,
                "客户端标识不能为空。".to_string(),
            ));
            client_error_codes.push(IssueCode::EmptyClientId);
        } else if !seen_ids.insert(client.client_id.clone()) {
            issues.push(ValidationIssue::error(
                IssueCode::DuplicateClientId,
                Some(client.client_id.clone()),
                format!("检测到重复客户端标识 {}。", client.client_id),
            ));
            client_error_codes.push(IssueCode::DuplicateClientId);
        }

        if client.pid == 0 {
            issues.push(ValidationIssue::error(
                IssueCode::InvalidClientPid,
                Some(client.client_id.clone()),
                format!("客户端 {} 的进程 PID 必须大于 0。", client.client_id),
            ));
            client_error_codes.push(IssueCode::InvalidClientPid);
        }

        if client.mode != mode {
            issues.push(ValidationIssue::error(
                IssueCode::ClientModeMismatch,
                Some(client.client_id.clone()),
                format!(
                    "客户端 {} 模式 {} 与共享会话模式 {} 不一致。",
                    client.client_id, client.mode, mode
                ),
            ));
            client_error_codes.push(IssueCode::ClientModeMismatch);
        }

        let effective_key =
            derive_effective_ipc_key(ipc.ipc_key, ipc.owner_uid, ipc.ipc_key_add_uid);
        if client.requested_ipc_key != effective_key {
            issues.push(ValidationIssue::error(
                IssueCode::ClientIpcKeyMismatch,
                Some(client.client_id.clone()),
                format!(
                    "客户端 {} 请求的 IPC 键 {} 与有效键 {} 不一致。",
                    client.client_id, client.requested_ipc_key, effective_key
                ),
            ));
            client_error_codes.push(IssueCode::ClientIpcKeyMismatch);
        }

        if !check_client_access(client, ipc) {
            issues.push(ValidationIssue::error(
                IssueCode::ClientPermissionDenied,
                Some(client.client_id.clone()),
                format!(
                    "客户端 {}（UID={}，GID={}）无权访问共享缓冲。",
                    client.client_id, client.uid, client.gid
                ),
            ));
            client_error_codes.push(IssueCode::ClientPermissionDenied);
        }

        if let Err(mut align_issues) = check_period_alignment(slave, client) {
            for item in &align_issues {
                client_error_codes.push(item.code);
            }
            issues.append(&mut align_issues);
        }

        if policy.require_mmap_requested && !client.mmap_requested {
            issues.push(ValidationIssue::error(
                IssueCode::ClientMmapRequired,
                Some(client.client_id.clone()),
                format!("客户端 {} 必须启用内存映射访问模式。", client.client_id),
            ));
            client_error_codes.push(IssueCode::ClientMmapRequired);
        }

        if policy.forbid_slowptr_for_daw && client.is_slowptr_enabled {
            issues.push(ValidationIssue::error(
                IssueCode::SlowptrForbidden,
                Some(client.client_id.clone()),
                format!(
                    "客户端 {} 在专业音频会话中禁止启用 slowptr 慢指针模式。",
                    client.client_id
                ),
            ));
            client_error_codes.push(IssueCode::SlowptrForbidden);
        }

        if client_error_codes.is_empty() {
            authorized_clients.insert(client.client_id.clone());
        } else {
            rejected_clients.insert(client.client_id.clone(), client_error_codes);
        }
    }

    let valid = !issues.iter().any(|i| i.severity == IssueSeverity::Error);
    let ipc_key_effective =
        derive_effective_ipc_key(ipc.ipc_key, ipc.owner_uid, ipc.ipc_key_add_uid);

    ShareBufferReport {
        valid,
        mode,
        ipc_key_effective,
        ipc_perm_octal: format_ipc_perm_octal(ipc.ipc_perm),
        metrics,
        authorized_clients,
        rejected_clients,
        mode_counts,
        issues,
    }
}

pub fn validate_share_session(
    mode: AlsaShareMode,
    ipc: &IpcPermissionSpec,
    slave: &SlaveHardwareSpec,
    clients: &[ShareClientSpec],
    policy: &ValidationPolicy,
) -> Result<ShareBufferReport, Vec<ValidationIssue>> {
    let report = evaluate_share_session(mode, ipc, slave, clients, policy);
    if report.valid {
        Ok(report)
    } else {
        Err(report.issues)
    }
}

#[cfg(test)]
mod tests;
