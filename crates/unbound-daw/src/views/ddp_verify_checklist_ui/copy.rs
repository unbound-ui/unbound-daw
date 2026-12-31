pub const COPY_PANEL_TITLE: &str = "DDP 2.00 校验与多平台合规清单";
pub const COPY_PANEL_SUBTITLE: &str = "文件完整性、CRC-32 / SHA-256 校验摘要与 8 平台响度门禁";

pub const COPY_KPI_DDP_FILES: &str = "DDP 文件完好";
pub const COPY_KPI_HASH_SEAL: &str = "双校验封印";
pub const COPY_KPI_PLATFORM_PASS: &str = "平台预检通过";
pub const COPY_KPI_BLOCKERS: &str = "硬阻断问题";

pub const COPY_SECTION_DDP_FILES: &str = "DDP 2.00 权威文件清单";
pub const COPY_SECTION_PLATFORMS: &str = "8 平台响度与真峰值预检";
pub const COPY_SECTION_FINDINGS: &str = "问题与阻断定位清单";

pub const COPY_COL_FILE_NAME: &str = "文件名";
pub const COPY_COL_FILE_ROLE: &str = "角色说明";
pub const COPY_COL_FILE_SIZE: &str = "大小";
pub const COPY_COL_CRC32: &str = "CRC-32 校验";
pub const COPY_COL_SHA256: &str = "SHA-256 摘要";
pub const COPY_COL_STATUS: &str = "状态";

pub const COPY_FILE_ROLE_DDPID: &str = "光盘标识头（128 字节）";
pub const COPY_FILE_ROLE_DDPMS: &str = "介质映射记录表";
pub const COPY_FILE_ROLE_PQDESCR: &str = "PQ 子码描述表";
pub const COPY_FILE_ROLE_CDTEXT: &str = "CD-Text 文本数据包";
pub const COPY_FILE_ROLE_IMAGE: &str = "音频主镜像数据";

pub const COPY_STATUS_VERIFIED: &str = "校验通过";
pub const COPY_STATUS_MISMATCH: &str = "校验失配";
pub const COPY_STATUS_MISSING: &str = "文件缺失";
pub const COPY_STATUS_PENDING: &str = "待校验";

pub const COPY_VERDICT_PASS: &str = "通过";
pub const COPY_VERDICT_WARN: &str = "预警";
pub const COPY_VERDICT_FAIL: &str = "不通过";

pub const COPY_GATE_PASS: &str = "放行";
pub const COPY_GATE_WARNING: &str = "人工复核";
pub const COPY_GATE_REJECT: &str = "阻断拒收";

pub const COPY_SEVERITY_INFO: &str = "提示";
pub const COPY_SEVERITY_WARNING: &str = "预警";
pub const COPY_SEVERITY_BLOCKER: &str = "阻断";

pub const COPY_FILTER_ALL: &str = "全部问题";
pub const COPY_FILTER_WARN_AND_BLOCKER: &str = "仅预警与阻断";
pub const COPY_FILTER_BLOCKER_ONLY: &str = "仅阻断项";

pub const COPY_PLATFORM_SPOTIFY_STANDARD: &str = "Spotify 标准";
pub const COPY_PLATFORM_SPOTIFY_LOUD: &str = "Spotify 响亮";
pub const COPY_PLATFORM_APPLE_MUSIC: &str = "Apple Music 均衡";
pub const COPY_PLATFORM_YOUTUBE: &str = "YouTube 归一化";
pub const COPY_PLATFORM_TIDAL_HIFI: &str = "Tidal HiFi 无损";
pub const COPY_PLATFORM_AMAZON_MUSIC: &str = "Amazon Music 音乐";
pub const COPY_PLATFORM_EBU_R128: &str = "EBU R128 广电";
pub const COPY_PLATFORM_ATSC_A85: &str = "ATSC A/85 电视";

pub const COPY_ACTION_VERIFY_ALL: &str = "重新执行全部校验";
pub const COPY_ACTION_TOGGLE_MD5: &str = "附属 MD5 清单";
pub const COPY_ACTION_APPROVE_RELEASE: &str = "签核放行";
pub const COPY_ACTION_SEAL_PACKAGE: &str = "封印交付包";

pub const COPY_MD5_SIDECAR_ON: &str = "已启用附属 checksum.md5（不替代主 SHA-256）";
pub const COPY_MD5_SIDECAR_OFF: &str = "未启用附属 checksum.md5";

pub const COPY_GATE_READY: &str = "全部门禁已通过，可签核并封印交付包";
pub const COPY_GATE_BLOCKED: &str = "存在硬阻断项或校验异常，禁止签核放行与封印";
pub const COPY_EMPTY_FINDINGS: &str = "当前筛选条件下无异常记录";
pub const COPY_READY_SEAL: &str = "已封印";
pub const COPY_UNSEALED: &str = "未封印";
pub const COPY_UNIT_BYTES: &str = "字节";
pub const COPY_UNIT_ITEM: &str = "项";
pub const COPY_UNIT_TRACK: &str = "音轨";
pub const COPY_NO_HASH: &str = "暂无";
pub const COPY_HASH_OK: &str = "一致";
pub const COPY_HASH_BAD: &str = "不一致";
pub const COPY_APPROVED_STATE: &str = "已签核放行";
pub const COPY_WAITING_SIGN_OFF: &str = "待签核确认";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_KPI_DDP_FILES,
    COPY_KPI_HASH_SEAL,
    COPY_KPI_PLATFORM_PASS,
    COPY_KPI_BLOCKERS,
    COPY_SECTION_DDP_FILES,
    COPY_SECTION_PLATFORMS,
    COPY_SECTION_FINDINGS,
    COPY_COL_FILE_NAME,
    COPY_COL_FILE_ROLE,
    COPY_COL_FILE_SIZE,
    COPY_COL_CRC32,
    COPY_COL_SHA256,
    COPY_COL_STATUS,
    COPY_FILE_ROLE_DDPID,
    COPY_FILE_ROLE_DDPMS,
    COPY_FILE_ROLE_PQDESCR,
    COPY_FILE_ROLE_CDTEXT,
    COPY_FILE_ROLE_IMAGE,
    COPY_STATUS_VERIFIED,
    COPY_STATUS_MISMATCH,
    COPY_STATUS_MISSING,
    COPY_STATUS_PENDING,
    COPY_VERDICT_PASS,
    COPY_VERDICT_WARN,
    COPY_VERDICT_FAIL,
    COPY_GATE_PASS,
    COPY_GATE_WARNING,
    COPY_GATE_REJECT,
    COPY_SEVERITY_INFO,
    COPY_SEVERITY_WARNING,
    COPY_SEVERITY_BLOCKER,
    COPY_FILTER_ALL,
    COPY_FILTER_WARN_AND_BLOCKER,
    COPY_FILTER_BLOCKER_ONLY,
    COPY_PLATFORM_SPOTIFY_STANDARD,
    COPY_PLATFORM_SPOTIFY_LOUD,
    COPY_PLATFORM_APPLE_MUSIC,
    COPY_PLATFORM_YOUTUBE,
    COPY_PLATFORM_TIDAL_HIFI,
    COPY_PLATFORM_AMAZON_MUSIC,
    COPY_PLATFORM_EBU_R128,
    COPY_PLATFORM_ATSC_A85,
    COPY_ACTION_VERIFY_ALL,
    COPY_ACTION_TOGGLE_MD5,
    COPY_ACTION_APPROVE_RELEASE,
    COPY_ACTION_SEAL_PACKAGE,
    COPY_MD5_SIDECAR_ON,
    COPY_MD5_SIDECAR_OFF,
    COPY_GATE_READY,
    COPY_GATE_BLOCKED,
    COPY_EMPTY_FINDINGS,
    COPY_READY_SEAL,
    COPY_UNSEALED,
    COPY_UNIT_BYTES,
    COPY_UNIT_ITEM,
    COPY_UNIT_TRACK,
    COPY_NO_HASH,
    COPY_HASH_OK,
    COPY_HASH_BAD,
    COPY_APPROVED_STATE,
    COPY_WAITING_SIGN_OFF,
];

#[must_use]
pub fn format_lufs_tp_zh(integrated_lufs: f32, true_peak_dbtp: f32) -> String {
    let lufs = if integrated_lufs.is_finite() {
        integrated_lufs
    } else {
        0.0
    };
    let tp = if true_peak_dbtp.is_finite() {
        true_peak_dbtp
    } else {
        0.0
    };
    format!("{lufs:.1} LUFS / {tp:.1} dBTP")
}

#[must_use]
pub fn format_ratio_zh(passed: usize, total: usize) -> String {
    format!("{passed}/{total}")
}

#[must_use]
pub fn format_size_bytes_zh(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        let mib = bytes as f64 / 1_048_576.0;
        format!("{mib:.1} MiB")
    } else if bytes >= 1024 {
        let kib = bytes as f64 / 1024.0;
        format!("{kib:.1} KiB")
    } else {
        format!("{bytes} {COPY_UNIT_BYTES}")
    }
}

#[must_use]
pub fn format_crc32_zh(crc: Option<u32>) -> String {
    match crc {
        Some(value) => format!("{value:08X}"),
        None => COPY_NO_HASH.to_string(),
    }
}

#[must_use]
pub fn format_sha256_short_zh(digest: &str) -> String {
    let trimmed = digest.trim();
    if trimmed.is_empty() {
        return COPY_NO_HASH.to_string();
    }
    if trimmed.len() <= 16 {
        return trimmed.to_string();
    }
    let head: String = trimmed.chars().take(8).collect();
    let tail: String = trimmed
        .chars()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{head}..{tail}")
}

#[must_use]
pub fn format_finding_location_zh(track_index: usize, position_msf: &str) -> String {
    if track_index == 0 {
        format!("全局 · {position_msf}")
    } else {
        format!("{COPY_UNIT_TRACK} {track_index:02} · {position_msf}")
    }
}

#[must_use]
pub fn format_blocker_count_zh(count: usize) -> String {
    format!("{count} {COPY_UNIT_ITEM}")
}
