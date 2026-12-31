use crate::views::binaural_monitor_hud_ui::state::{
    BinauralDistanceMode, BinauralMonitorMode, ComplianceLevel, ReflectionQualityTier,
    RtBudgetTierSpec, UnifiedBedLayout,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_ACC_ROOT: &str = "双耳耳机渲染合规与延迟预算监控面板";
pub const COPY_ACC_CANVAS: &str = "双耳渲染延迟预算与合规状态实时画布";
pub const COPY_PANEL_TITLE: &str = "双耳耳机渲染合规与延迟预算";
pub const COPY_PANEL_SUBTITLE: &str =
    "实时校核空间声场通道预算、实时回调延迟占比、交叉馈电互锁与交付响度";

pub const COPY_KPI_INTERLOCK_TITLE: &str = "监听互锁状态";
pub const COPY_KPI_CHANNELS_TITLE: &str = "通道总数预算";
pub const COPY_KPI_BUDGET_TITLE: &str = "空间延迟占比";
pub const COPY_KPI_LOUDNESS_TITLE: &str = "响度与真峰值";

pub const COPY_SECTION_TIERS: &str = "实时回调预算档位（上限 35%）";
pub const COPY_SECTION_STAGES: &str = "管线分阶段耗时分解";
pub const COPY_SECTION_CHECKLIST: &str = "合规互锁与降级门禁";
pub const COPY_SECTION_SPEAKERS: &str = "十六声道虚拟扬声器能量";

pub const COPY_STAGE_HRTF: &str = "双耳延迟与耳廓滤波核";
pub const COPY_STAGE_PANNER: &str = "高阶球谐与矢量声像聚合";
pub const COPY_STAGE_REFLECTION: &str = "早期反射与低频分频";

pub const COPY_CHECK_INTERLOCK: &str = "双耳监听时交叉馈电自动旁路";
pub const COPY_CHECK_XRUN: &str = "实时回调零欠载硬门禁";
pub const COPY_CHECK_EQ_SLOT: &str = "耳机频响补偿预留槽位";
pub const COPY_CHECK_REFLECTION: &str = "早期反射自适应降阶状态";

pub const COPY_COMPLIANCE_PASS: &str = "合规通过";
pub const COPY_COMPLIANCE_WARNING: &str = "接近上限";
pub const COPY_COMPLIANCE_FAIL: &str = "超出门禁";

pub const COPY_MONITOR_DOWNMIX: &str = "立体声下混";
pub const COPY_MONITOR_BINAURAL: &str = "双耳头相关监听";

pub const COPY_DIST_OFF: &str = "关闭";
pub const COPY_DIST_NEAR: &str = "近距";
pub const COPY_DIST_MID: &str = "中距";
pub const COPY_DIST_FAR: &str = "远距";

pub const COPY_REFLECTION_FULL: &str = "六面墙完整反射";
pub const COPY_REFLECTION_DEGRADED: &str = "简化双侧反射";

pub const COPY_INTERLOCK_BYPASSED: &str = "已自动旁路";
pub const COPY_INTERLOCK_ACTIVE: &str = "未旁路（冲突）";
pub const COPY_EQ_SLOT_ON: &str = "已挂载";
pub const COPY_EQ_SLOT_OFF: &str = "待挂载";

pub const COPY_FOOTER_PREFIX: &str = "确定性指纹校验";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_KPI_INTERLOCK_TITLE,
    COPY_KPI_CHANNELS_TITLE,
    COPY_KPI_BUDGET_TITLE,
    COPY_KPI_LOUDNESS_TITLE,
    COPY_SECTION_TIERS,
    COPY_SECTION_STAGES,
    COPY_SECTION_CHECKLIST,
    COPY_SECTION_SPEAKERS,
    COPY_STAGE_HRTF,
    COPY_STAGE_PANNER,
    COPY_STAGE_REFLECTION,
    COPY_CHECK_INTERLOCK,
    COPY_CHECK_XRUN,
    COPY_CHECK_EQ_SLOT,
    COPY_CHECK_REFLECTION,
    COPY_COMPLIANCE_PASS,
    COPY_COMPLIANCE_WARNING,
    COPY_COMPLIANCE_FAIL,
    COPY_MONITOR_DOWNMIX,
    COPY_MONITOR_BINAURAL,
    COPY_DIST_OFF,
    COPY_DIST_NEAR,
    COPY_DIST_MID,
    COPY_DIST_FAR,
    COPY_REFLECTION_FULL,
    COPY_REFLECTION_DEGRADED,
    COPY_INTERLOCK_BYPASSED,
    COPY_INTERLOCK_ACTIVE,
    COPY_EQ_SLOT_ON,
    COPY_EQ_SLOT_OFF,
    COPY_FOOTER_PREFIX,
];

#[must_use]
pub const fn compliance_label(level: ComplianceLevel) -> &'static str {
    match level {
        ComplianceLevel::Pass => COPY_COMPLIANCE_PASS,
        ComplianceLevel::Warning => COPY_COMPLIANCE_WARNING,
        ComplianceLevel::Fail => COPY_COMPLIANCE_FAIL,
    }
}

#[must_use]
pub const fn monitor_mode_label(mode: BinauralMonitorMode) -> &'static str {
    match mode {
        BinauralMonitorMode::StereoDownmix => COPY_MONITOR_DOWNMIX,
        BinauralMonitorMode::BinauralHrtf => COPY_MONITOR_BINAURAL,
    }
}

#[must_use]
pub const fn distance_mode_label(mode: BinauralDistanceMode) -> &'static str {
    match mode {
        BinauralDistanceMode::Off => COPY_DIST_OFF,
        BinauralDistanceMode::Near => COPY_DIST_NEAR,
        BinauralDistanceMode::Mid => COPY_DIST_MID,
        BinauralDistanceMode::Far => COPY_DIST_FAR,
    }
}

#[must_use]
pub const fn reflection_tier_label(tier: ReflectionQualityTier) -> &'static str {
    match tier {
        ReflectionQualityTier::FullSixWall => COPY_REFLECTION_FULL,
        ReflectionQualityTier::SimplifiedBilateral => COPY_REFLECTION_DEGRADED,
    }
}

#[must_use]
pub const fn bed_layout_label(layout: UnifiedBedLayout) -> &'static str {
    match layout {
        UnifiedBedLayout::Stereo20 => "双声道 2.0",
        UnifiedBedLayout::Surround51 => "环绕声 5.1",
        UnifiedBedLayout::Atmos712 => "全景声 7.1.2",
        UnifiedBedLayout::Atmos714 => "全景声 7.1.4",
        UnifiedBedLayout::Atmos914 => "全景声 9.1.4",
        UnifiedBedLayout::Atmos916 => "全景声 9.1.6",
    }
}

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "深色工作室",
        DawThemeId::Light => "浅色日间",
        DawThemeId::WarmAnalog => "暖色模拟",
        DawThemeId::HighContrast => "高对比度",
    }
}

#[must_use]
pub fn format_tier_label(spec: RtBudgetTierSpec) -> String {
    let khz = spec.sample_rate_hz / 1_000;
    format!(
        "{khz} 千赫 / {} 帧  预算 {} 微秒",
        spec.buffer_frames, spec.spatial_budget_us
    )
}

#[must_use]
pub fn format_stage_us(used_us: u32, budget_us: u32) -> String {
    format!("{used_us} / {budget_us} 微秒")
}

#[must_use]
pub fn format_budget_percent(ratio: f32) -> String {
    let pct = if ratio.is_finite() {
        (ratio.max(0.0) * 100.0).min(999.9)
    } else {
        0.0
    };
    format!("{pct:.1}%")
}

#[must_use]
pub fn format_loudness_pair(lkfs: f32, dbtp: f32) -> String {
    let l = if lkfs.is_finite() { lkfs } else { 0.0 };
    let t = if dbtp.is_finite() { dbtp } else { 0.0 };
    format!("{l:.1} / {t:.1}")
}

#[must_use]
pub fn format_channel_budget(used: usize, max_total: usize) -> String {
    format!("{used} / {max_total} 声道")
}

#[must_use]
pub fn format_footer_summary(
    state_theme: DawThemeId,
    fingerprint: u64,
    hoa: f64,
    spk: f64,
) -> String {
    let h = if hoa.is_finite() { hoa } else { 0.0 };
    let s = if spk.is_finite() { spk } else { 0.0 };
    format!(
        "{COPY_FOOTER_PREFIX}: {:016X}  |  球谐能量 {h:.2}  扬声器能量 {s:.2}  |  主题: {}",
        fingerprint,
        theme_name_zh(state_theme)
    )
}
