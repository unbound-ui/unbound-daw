pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "无线射频频谱协调器"),
    ("region_label", "法规区域"),
    ("region_cn", "中国无线电管理频段"),
    ("region_us", "北美广播频段"),
    ("region_eu", "欧洲通用频段"),
    ("scan_floor_label", "实测环境底噪曲线"),
    ("tv_exclusion_label", "数字电视避让频道"),
    ("imd_zone_label", "三阶互调干扰禁区"),
    ("carrier_marker_label", "已分配载波频点"),
    ("backup_marker_label", "热备应急频点"),
    ("action_solve", "一键协调全部频点"),
    ("action_import_scan", "导入频谱底噪扫描"),
    ("status_clean", "频谱零冲突，互调保护带全部满足"),
    ("status_conflict", "检测到互调或避让带冲突，请重新求解"),
];

pub const COPY_THRESHOLD_LINE_LABEL: &str = "底噪门限";
pub const COPY_FREQ_AXIS_UNIT: &str = "兆赫";
pub const COPY_POWER_AXIS_UNIT: &str = "分贝毫瓦";
pub const COPY_EMPTY_TRACE_HINT: &str = "暂无实测扫描数据";
pub const COPY_SELECTED_BADGE: &str = "已选中";
pub const COPY_CONFLICT_BADGE: &str = "冲突";
pub const COPY_BACKUP_BADGE: &str = "热备";
pub const COPY_TV_CHANNEL_PREFIX: &str = "电视";
pub const COPY_IMD_SUMMARY_PREFIX: &str = "互调禁区";

#[must_use]
pub fn lookup_copy(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}

#[must_use]
pub fn format_freq_mhz_zh(freq_khz: u32) -> String {
    let mhz = freq_khz as f64 / 1000.0;
    format!("{mhz:.1} 兆赫")
}

#[must_use]
pub fn format_dbm_zh(dbm: f32) -> String {
    let safe = if dbm.is_finite() { dbm } else { -120.0 };
    format!("{safe:.0} 分贝毫瓦")
}

#[must_use]
pub fn format_tv_channel_zh(channel_number: u16) -> String {
    format!("{COPY_TV_CHANNEL_PREFIX} {channel_number}")
}

#[must_use]
pub fn format_carrier_summary_zh(total: usize, backups: usize, conflicts: usize) -> String {
    format!("载波 {total} 路 · 热备 {backups} 路 · 冲突 {conflicts} 路")
}
