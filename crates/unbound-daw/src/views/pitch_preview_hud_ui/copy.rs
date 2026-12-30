use super::{AuditionSlot, BudgetStatus};

pub const COPY_ACC_ROOT: &str = "变调与共振峰实时预览面板";
pub const COPY_ACC_CANVAS: &str = "音高微调与负载预算实时画布";
pub const COPY_PANEL_TITLE: &str = "变调与共振峰实时预览";
pub const COPY_PANEL_SUBTITLE: &str = "实时监测半音与音分偏移、共振峰补偿、原声试听切换及运算延迟预算";
pub const COPY_CARD_SEMITONE: &str = "半音偏移";
pub const COPY_CARD_CENTS: &str = "音分微调";
pub const COPY_SEMITONE_RANGE: &str = "范围：负二十四至正二十四半音";
pub const COPY_CENTS_RANGE: &str = "范围：负一百至正一百音分";
pub const COPY_SECTION_CONTROLS: &str = "实时预览控制";
pub const COPY_FORMANT_LABEL: &str = "共振峰补偿";
pub const COPY_FORMANT_ON: &str = "已开启";
pub const COPY_FORMANT_OFF: &str = "已关闭";
pub const COPY_AUDITION_LABEL: &str = "试听切换";
pub const COPY_AUDITION_ORIGINAL: &str = "原声";
pub const COPY_AUDITION_PROCESSED: &str = "预览";
pub const COPY_TRANSIENT_LABEL: &str = "瞬态保护";
pub const COPY_TRANSIENT_ON: &str = "保护中";
pub const COPY_TRANSIENT_OFF: &str = "未启用";
pub const COPY_BYPASS_LABEL: &str = "整体旁通";
pub const COPY_BYPASS_ACTIVE: &str = "已旁通";
pub const COPY_BYPASS_INACTIVE: &str = "处理中";
pub const COPY_SECTION_BUDGET: &str = "运算负载与延迟预算";
pub const COPY_BAR_COMPUTE_LOAD: &str = "处理器负载";
pub const COPY_BAR_LATENCY: &str = "处理延迟预算";
pub const COPY_STATUS_HEALTHY: &str = "预算充足";
pub const COPY_STATUS_ELEVATED: &str = "接近上限";
pub const COPY_STATUS_OVER_BUDGET: &str = "超出预算";
pub const COPY_STATUS_BYPASSED: &str = "旁通待机";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_CARD_SEMITONE,
    COPY_CARD_CENTS,
    COPY_SEMITONE_RANGE,
    COPY_CENTS_RANGE,
    COPY_SECTION_CONTROLS,
    COPY_FORMANT_LABEL,
    COPY_FORMANT_ON,
    COPY_FORMANT_OFF,
    COPY_AUDITION_LABEL,
    COPY_AUDITION_ORIGINAL,
    COPY_AUDITION_PROCESSED,
    COPY_TRANSIENT_LABEL,
    COPY_TRANSIENT_ON,
    COPY_TRANSIENT_OFF,
    COPY_BYPASS_LABEL,
    COPY_BYPASS_ACTIVE,
    COPY_BYPASS_INACTIVE,
    COPY_SECTION_BUDGET,
    COPY_BAR_COMPUTE_LOAD,
    COPY_BAR_LATENCY,
    COPY_STATUS_HEALTHY,
    COPY_STATUS_ELEVATED,
    COPY_STATUS_OVER_BUDGET,
    COPY_STATUS_BYPASSED,
];

#[must_use]
pub const fn audition_slot_label(slot: AuditionSlot) -> &'static str {
    match slot {
        AuditionSlot::OriginalA => COPY_AUDITION_ORIGINAL,
        AuditionSlot::ProcessedB => COPY_AUDITION_PROCESSED,
    }
}

#[must_use]
pub const fn formant_state_label(enabled: bool) -> &'static str {
    if enabled {
        COPY_FORMANT_ON
    } else {
        COPY_FORMANT_OFF
    }
}

#[must_use]
pub const fn transient_state_label(enabled: bool) -> &'static str {
    if enabled {
        COPY_TRANSIENT_ON
    } else {
        COPY_TRANSIENT_OFF
    }
}

#[must_use]
pub const fn bypass_state_label(bypass: bool) -> &'static str {
    if bypass {
        COPY_BYPASS_ACTIVE
    } else {
        COPY_BYPASS_INACTIVE
    }
}

#[must_use]
pub const fn budget_status_label(status: BudgetStatus, bypass: bool) -> &'static str {
    if bypass {
        return COPY_STATUS_BYPASSED;
    }
    match status {
        BudgetStatus::Healthy => COPY_STATUS_HEALTHY,
        BudgetStatus::Elevated => COPY_STATUS_ELEVATED,
        BudgetStatus::OverBudget => COPY_STATUS_OVER_BUDGET,
    }
}

#[must_use]
pub fn format_semitones(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    if clamped >= 0.0 {
        format!("+{clamped:.1} 半音")
    } else {
        format!("{clamped:.1} 半音")
    }
}

#[must_use]
pub fn format_cents(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(-100.0, 100.0)
    } else {
        0.0
    };
    if clamped >= 0.0 {
        format!("+{clamped:.0} 音分")
    } else {
        format!("{clamped:.0} 音分")
    }
}

#[must_use]
pub fn format_formant_shift(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(-12.0, 12.0)
    } else {
        0.0
    };
    if clamped >= 0.0 {
        format!("+{clamped:.1} 半音")
    } else {
        format!("{clamped:.1} 半音")
    }
}

#[must_use]
pub fn format_percent(ratio: f32) -> String {
    let pct = if ratio.is_finite() {
        (ratio.clamp(0.0, 1.0) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{pct:.1}%")
}

#[must_use]
pub fn format_latency_budget(latency_ms: f32, budget_ms: f32) -> String {
    let latency = if latency_ms.is_finite() {
        latency_ms.max(0.0)
    } else {
        0.0
    };
    let budget = if budget_ms.is_finite() {
        budget_ms.max(1.0)
    } else {
        16.0
    };
    format!("{latency:.1} / {budget:.1} 毫秒")
}
