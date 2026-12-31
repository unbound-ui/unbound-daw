use crate::views::plugin_sandbox_host_ui::state::HostSlotStatusBadge;
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_TITLE: &str = "插件沙箱浏览器与槽位宿主";
pub const COPY_SUBTITLE: &str = "实时权限隔离、算力延迟遥测与干声安全回退";
pub const COPY_ACC_ROOT: &str = "插件沙箱宿主视图根容器";
pub const COPY_ACC_CANVAS: &str = "插件沙箱宿主视图画布";

pub const COPY_FILTER_FAULTS_ALL: &str = "筛选：全部槽位";
pub const COPY_FILTER_FAULTS_ONLY: &str = "筛选：仅看故障";
pub const COPY_EMPTY_FILTERED: &str = "当前筛选条件下暂无插件槽位";
pub const COPY_EMPTY_HINT: &str = "可关闭仅看故障筛选以查看全部已挂载槽位";

pub const COPY_STATUS_ACTIVE: &str = "运行中";
pub const COPY_STATUS_SAFE_BYPASS: &str = "安全旁路";
pub const COPY_STATUS_FAULT_ISOLATED: &str = "故障隔离";
pub const COPY_STATUS_INCOMPATIBLE_ABI: &str = "接口不兼容";

pub const COPY_BTN_SAFE_BYPASS_ON: &str = "启用旁路";
pub const COPY_BTN_SAFE_BYPASS_OFF: &str = "解除旁路";
pub const COPY_BTN_RECOVER_FAULT: &str = "恢复运行";
pub const COPY_BTN_SELECTED: &str = "已选中";

pub const COPY_LABEL_VENDOR: &str = "厂商";
pub const COPY_LABEL_CPU: &str = "算力占比";
pub const COPY_LABEL_LATENCY: &str = "延迟采样";
pub const COPY_LABEL_FAULTS: &str = "故障次数";
pub const COPY_LABEL_PERMISSIONS: &str = "权限能力";
pub const COPY_LABEL_NO_PERMISSIONS: &str = "无额外权限";

pub const COPY_SUMMARY_TOTAL: &str = "槽位总数";
pub const COPY_SUMMARY_ACTIVE: &str = "运行中";
pub const COPY_SUMMARY_BYPASSED: &str = "安全旁路";
pub const COPY_SUMMARY_FAULTED: &str = "故障或异常";
pub const COPY_SUMMARY_BUDGET: &str = "图元预算";

pub const COPY_PERM_AUDIO_STEREO: &str = "立体声音频";
pub const COPY_PERM_SIDECHAIN: &str = "侧链输入";
pub const COPY_PERM_MIDI_IN: &str = "琴键输入";
pub const COPY_PERM_MIDI_OUT: &str = "琴键输出";
pub const COPY_PERM_TEMPO_SYNC: &str = "速度同步";
pub const COPY_PERM_PRESET_STATE: &str = "确定性预设";
pub const COPY_PERM_OFFLINE_ONLY: &str = "仅离线渲染";

pub const COPY_THEME_DARK: &str = "深色工作室";
pub const COPY_THEME_LIGHT: &str = "明亮日光";
pub const COPY_THEME_WARM_ANALOG: &str = "暖色模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", COPY_TITLE),
    ("subtitle", COPY_SUBTITLE),
    ("acc_root", COPY_ACC_ROOT),
    ("acc_canvas", COPY_ACC_CANVAS),
    ("filter_faults_all", COPY_FILTER_FAULTS_ALL),
    ("filter_faults_only", COPY_FILTER_FAULTS_ONLY),
    ("empty_filtered", COPY_EMPTY_FILTERED),
    ("empty_hint", COPY_EMPTY_HINT),
    ("status_active", COPY_STATUS_ACTIVE),
    ("status_safe_bypass", COPY_STATUS_SAFE_BYPASS),
    ("status_fault_isolated", COPY_STATUS_FAULT_ISOLATED),
    ("status_incompatible_abi", COPY_STATUS_INCOMPATIBLE_ABI),
    ("btn_safe_bypass_on", COPY_BTN_SAFE_BYPASS_ON),
    ("btn_safe_bypass_off", COPY_BTN_SAFE_BYPASS_OFF),
    ("btn_recover_fault", COPY_BTN_RECOVER_FAULT),
    ("btn_selected", COPY_BTN_SELECTED),
    ("label_vendor", COPY_LABEL_VENDOR),
    ("label_cpu", COPY_LABEL_CPU),
    ("label_latency", COPY_LABEL_LATENCY),
    ("label_faults", COPY_LABEL_FAULTS),
    ("label_permissions", COPY_LABEL_PERMISSIONS),
    ("label_no_permissions", COPY_LABEL_NO_PERMISSIONS),
    ("summary_total", COPY_SUMMARY_TOTAL),
    ("summary_active", COPY_SUMMARY_ACTIVE),
    ("summary_bypassed", COPY_SUMMARY_BYPASSED),
    ("summary_faulted", COPY_SUMMARY_FAULTED),
    ("summary_budget", COPY_SUMMARY_BUDGET),
    ("perm_audio_stereo", COPY_PERM_AUDIO_STEREO),
    ("perm_sidechain", COPY_PERM_SIDECHAIN),
    ("perm_midi_in", COPY_PERM_MIDI_IN),
    ("perm_midi_out", COPY_PERM_MIDI_OUT),
    ("perm_tempo_sync", COPY_PERM_TEMPO_SYNC),
    ("perm_preset_state", COPY_PERM_PRESET_STATE),
    ("perm_offline_only", COPY_PERM_OFFLINE_ONLY),
    ("theme_dark", COPY_THEME_DARK),
    ("theme_light", COPY_THEME_LIGHT),
    ("theme_warm_analog", COPY_THEME_WARM_ANALOG),
    ("theme_high_contrast", COPY_THEME_HIGH_CONTRAST),
];

#[must_use]
pub fn copy_text(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("", |(_, v)| *v)
}

#[must_use]
pub const fn status_badge_label_zh(status: HostSlotStatusBadge) -> &'static str {
    match status {
        HostSlotStatusBadge::Active => COPY_STATUS_ACTIVE,
        HostSlotStatusBadge::SafeBypass => COPY_STATUS_SAFE_BYPASS,
        HostSlotStatusBadge::FaultIsolated => COPY_STATUS_FAULT_ISOLATED,
        HostSlotStatusBadge::IncompatibleAbi => COPY_STATUS_INCOMPATIBLE_ABI,
    }
}

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM_ANALOG,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

#[must_use]
pub fn format_slot_header_zh(slot_index: u16, name: &str) -> String {
    format!("槽位 {} · {}", slot_index + 1, name)
}

#[must_use]
pub fn format_vendor_zh(vendor: &str) -> String {
    format!("{}：{}", COPY_LABEL_VENDOR, vendor)
}

#[must_use]
pub fn format_cpu_zh(cpu_percent: f32) -> String {
    let clamped = if cpu_percent.is_finite() {
        cpu_percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{}：{:.1}%", COPY_LABEL_CPU, clamped)
}

#[must_use]
pub fn format_telemetry_line_zh(latency_samples: u32, fault_count: u32) -> String {
    format!(
        "{}：{} 采样 · {}：{}",
        COPY_LABEL_LATENCY, latency_samples, COPY_LABEL_FAULTS, fault_count
    )
}

#[must_use]
pub fn format_summary_line_zh(
    total: usize,
    active: usize,
    bypassed: usize,
    faulted: usize,
    theme_id: DawThemeId,
) -> String {
    format!(
        "{} {} · {} {} · {} {} · {} {} · {}",
        COPY_SUMMARY_TOTAL,
        total,
        COPY_SUMMARY_ACTIVE,
        active,
        COPY_SUMMARY_BYPASSED,
        bypassed,
        COPY_SUMMARY_FAULTED,
        faulted,
        theme_name_zh(theme_id)
    )
}

#[must_use]
pub fn format_budget_line_zh(used: usize, limit: usize) -> String {
    format!("{}：{} / {}", COPY_SUMMARY_BUDGET, used, limit)
}
