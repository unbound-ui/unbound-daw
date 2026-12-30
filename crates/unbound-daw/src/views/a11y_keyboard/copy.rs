pub const COPY_A11Y_TITLE: &str = "无障碍键盘导航";
pub const COPY_A11Y_SUBTITLE: &str = "全键盘焦点环与中文读屏播报";
pub const COPY_A11Y_ZONE_TRANSPORT: &str = "走带栏";
pub const COPY_A11Y_ZONE_TRACK_LIST: &str = "轨道列表";
pub const COPY_A11Y_ZONE_TIMELINE: &str = "时间轴";
pub const COPY_A11Y_ZONE_MIXER: &str = "混音台";
pub const COPY_A11Y_ZONE_BOTTOM_DRAWER: &str = "底部抽屉";
pub const COPY_A11Y_ZONE_INSPECTOR: &str = "检查器";

pub const COPY_A11Y_CONTRAST_DARK: &str = "深色高对比焦点环";
pub const COPY_A11Y_CONTRAST_LIGHT: &str = "浅色高对比焦点环";
pub const COPY_A11Y_CONTRAST_HIGH: &str = "超高对比度焦点环";

pub const COPY_A11Y_HINT_F6: &str = "按 F6 切换主工作区";
pub const COPY_A11Y_HINT_TAB: &str = "按 Tab 或方向键移动焦点";
pub const COPY_A11Y_HINT_ESC: &str = "按 Esc 退出弹窗并还原焦点";
pub const COPY_A11Y_HINT_ACTIVATE: &str = "按空格或回车激活当前控件";

pub const COPY_A11Y_BTN_NEXT_ZONE: &str = "下一工作区";
pub const COPY_A11Y_BTN_PREV_ZONE: &str = "上一工作区";
pub const COPY_A11Y_BTN_NEXT_NODE: &str = "下一控件";
pub const COPY_A11Y_BTN_PREV_NODE: &str = "上一控件";
pub const COPY_A11Y_BTN_TOGGLE_TRAP: &str = "弹窗焦点锁定";
pub const COPY_A11Y_BTN_EXIT_TRAP: &str = "退出锁定";
pub const COPY_A11Y_BTN_CYCLE_CONTRAST: &str = "切换对比度模式";

pub const COPY_A11Y_STATUS_SHORTCUT_ACTIVE: &str = "单键走带快捷键可用";
pub const COPY_A11Y_STATUS_SHORTCUT_SUPPRESSED: &str = "文本输入已聚焦，单键走带快捷键已暂停";
pub const COPY_A11Y_STATUS_TRAP_ACTIVE: &str = "弹窗焦点已锁定";
pub const COPY_A11Y_STATUS_TRAP_INACTIVE: &str = "主工作区自由导航";
pub const COPY_A11Y_LIVE_REGION_HEADING: &str = "中文语音播报队列";
pub const COPY_A11Y_LIVE_REGION_EMPTY: &str = "当前暂无待播报状态";
pub const COPY_A11Y_AUDIT_PASS: &str = "语义树完整度校验通过";
pub const COPY_A11Y_AUDIT_FAIL: &str = "语义树校验发现待修正项";

pub const COPY_A11Y_ACC_ROOT: &str = "全站无障碍键盘导航与焦点环浮层";
pub const COPY_A11Y_ACC_ZONE_BAR: &str = "工作区快速跳转栏";
pub const COPY_A11Y_ACC_CANVAS: &str = "双层高对比焦点环与工作区导航示意图";
pub const COPY_A11Y_ACC_LIVE_REGION: &str = "无障碍中文状态播报队列区域";

pub const COPY_A11Y_MODAL_EXPORT_TITLE: &str = "导出音频设置弹窗";
pub const COPY_A11Y_MODAL_EXPORT_FORMAT: &str = "导出音频格式选择";
pub const COPY_A11Y_MODAL_EXPORT_CONFIRM: &str = "确认开始导出";
pub const COPY_A11Y_MODAL_EXPORT_CANCEL: &str = "取消并返回工作区";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_A11Y_TITLE,
    COPY_A11Y_SUBTITLE,
    COPY_A11Y_ZONE_TRANSPORT,
    COPY_A11Y_ZONE_TRACK_LIST,
    COPY_A11Y_ZONE_TIMELINE,
    COPY_A11Y_ZONE_MIXER,
    COPY_A11Y_ZONE_BOTTOM_DRAWER,
    COPY_A11Y_ZONE_INSPECTOR,
    COPY_A11Y_CONTRAST_DARK,
    COPY_A11Y_CONTRAST_LIGHT,
    COPY_A11Y_CONTRAST_HIGH,
    COPY_A11Y_HINT_F6,
    COPY_A11Y_HINT_TAB,
    COPY_A11Y_HINT_ESC,
    COPY_A11Y_HINT_ACTIVATE,
    COPY_A11Y_BTN_NEXT_ZONE,
    COPY_A11Y_BTN_PREV_ZONE,
    COPY_A11Y_BTN_NEXT_NODE,
    COPY_A11Y_BTN_PREV_NODE,
    COPY_A11Y_BTN_TOGGLE_TRAP,
    COPY_A11Y_BTN_EXIT_TRAP,
    COPY_A11Y_BTN_CYCLE_CONTRAST,
    COPY_A11Y_STATUS_SHORTCUT_ACTIVE,
    COPY_A11Y_STATUS_SHORTCUT_SUPPRESSED,
    COPY_A11Y_STATUS_TRAP_ACTIVE,
    COPY_A11Y_STATUS_TRAP_INACTIVE,
    COPY_A11Y_LIVE_REGION_HEADING,
    COPY_A11Y_LIVE_REGION_EMPTY,
    COPY_A11Y_AUDIT_PASS,
    COPY_A11Y_AUDIT_FAIL,
    COPY_A11Y_ACC_ROOT,
    COPY_A11Y_ACC_ZONE_BAR,
    COPY_A11Y_ACC_CANVAS,
    COPY_A11Y_ACC_LIVE_REGION,
    COPY_A11Y_MODAL_EXPORT_TITLE,
    COPY_A11Y_MODAL_EXPORT_FORMAT,
    COPY_A11Y_MODAL_EXPORT_CONFIRM,
    COPY_A11Y_MODAL_EXPORT_CANCEL,
];

pub fn format_focus_announcement(name: &str, value_text: Option<&str>) -> String {
    match value_text {
        Some(value) if !value.trim().is_empty() => {
            format!("已聚焦：{name}，当前 {value}")
        }
        _ => format!("已聚焦：{name}"),
    }
}

pub fn format_zone_announcement(zone_label: &str, focused_name: Option<&str>) -> String {
    match focused_name {
        Some(name) if !name.trim().is_empty() => {
            format!("已切换至工作区：{zone_label}，当前聚焦：{name}")
        }
        _ => format!("已切换至工作区：{zone_label}"),
    }
}

pub fn format_modal_enter_announcement(modal_title: &str) -> String {
    format!("已进入弹窗焦点锁定：{modal_title}，按 Esc 返回原位置")
}

pub fn format_modal_exit_announcement(restored_name: Option<&str>) -> String {
    match restored_name {
        Some(name) if !name.trim().is_empty() => {
            format!("已关闭弹窗，焦点已返回：{name}")
        }
        _ => "已关闭弹窗，已返回主工作区".to_string(),
    }
}

pub fn format_db_value(db: f32) -> String {
    if db <= -96.0 {
        "静音负无穷分贝".to_string()
    } else if db.abs() < 0.05 {
        "0.0 分贝".to_string()
    } else if db > 0.0 {
        format!("+{db:.1} 分贝")
    } else {
        format!("{db:.1} 分贝")
    }
}

pub fn format_bpm_value(bpm: f32) -> String {
    format!("{bpm:.1} BPM")
}

pub fn format_pan_value(pan: f32) -> String {
    let clamped = pan.clamp(-1.0, 1.0);
    let percent = (clamped.abs() * 100.0).round() as i32;
    if percent == 0 {
        "居中".to_string()
    } else if clamped < 0.0 {
        format!("左 {percent}%")
    } else {
        format!("右 {percent}%")
    }
}

pub fn format_time_signature_value(numerator: u8, denominator: u8) -> String {
    format!("{numerator}/{denominator} 拍")
}

pub fn format_primitive_budget_badge(count: usize, limit: usize) -> String {
    format!("图元 {count}/{limit}")
}
