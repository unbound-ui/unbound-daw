pub const COPY_WORKBENCH_TITLE: &str = "混音人体工学工作台";
pub const COPY_WORKBENCH_SUBTITLE: &str = "推子联组 · 响度匹配快照 · 批量路由";

pub const COPY_SECTION_SNAPSHOTS: &str = "混音快照";
pub const COPY_SECTION_LINK_GROUPS: &str = "推子联组";
pub const COPY_SECTION_CHANNEL_STRIPS: &str = "通道条混音区";
pub const COPY_SECTION_BATCH_ROUTING: &str = "批量路由与全局清零";
pub const COPY_SECTION_SNAPSHOT_DETAIL: &str = "对比状态";

pub const COPY_SLOT_A: &str = "快照甲";
pub const COPY_SLOT_B: &str = "快照乙";
pub const COPY_SLOT_C: &str = "快照丙";
pub const COPY_SLOT_D: &str = "快照丁";

pub const COPY_BTN_AB_TOGGLE: &str = "快速对比切换";
pub const COPY_BTN_CAPTURE: &str = "存入当前";
pub const COPY_BTN_LOUDNESS_ON: &str = "响度匹配：开";
pub const COPY_BTN_LOUDNESS_OFF: &str = "响度匹配：关";
pub const COPY_BTN_CLUTCH_ON: &str = "临时解绑：已开启";
pub const COPY_BTN_CLUTCH_OFF: &str = "临时解绑微调";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_BTN_THEME_DARK: &str = "深色棚景";
pub const COPY_BTN_THEME_LIGHT: &str = "浅色明室";

pub const COPY_SCOPE_ALL: &str = "召回范围：全部";
pub const COPY_SCOPE_LEVELS_PAN: &str = "召回范围：电平与声像";
pub const COPY_SCOPE_SENDS: &str = "召回范围：仅发送";
pub const COPY_SCOPE_SELECTED: &str = "召回范围：仅选中轨";

pub const COPY_BTN_ROUTE_MASTER: &str = "路由至主输出";
pub const COPY_BTN_ROUTE_FIRST_GROUP: &str = "路由至编组总线";
pub const COPY_BTN_CREATE_GROUP_BUS: &str = "新建编组总线";
pub const COPY_BTN_BATCH_ADD_SEND: &str = "批量添加混响发送";
pub const COPY_BTN_CLEAR_ALL_SOLO: &str = "清除全部独奏";
pub const COPY_BTN_RESTORE_SOLO: &str = "恢复原独奏";
pub const COPY_BTN_CLEAR_ALL_MUTE: &str = "清除全部静音";
pub const COPY_BTN_RESTORE_MUTE: &str = "恢复原静音";

pub const COPY_BADGE_CLUTCH_BANNER: &str = "临时解绑微调中：仅移动当前单轨推子";
pub const COPY_BADGE_REORDER_ACTIVE: &str = "通道条拖放排序预览";
pub const COPY_BADGE_HOVER_LINK: &str = "悬停联动高亮";
pub const COPY_BADGE_NO_COMPENSATION: &str = "响度补偿 0.0 dB";
pub const COPY_BADGE_MASTER_OUT: &str = "主输出";
pub const COPY_ATTR_SUMMARY_FULL: &str = "推子 · 声像 · 静音 · 独奏 · 发送";
pub const COPY_ATTR_SUMMARY_MIRROR: &str = "推子 · 镜像声像 · 静音 · 相位锁定";
pub const COPY_ATTR_SUMMARY_FADER: &str = "仅相对推子联动";

pub const COPY_NOTICE_READY: &str = "就绪：拖动联动推子或切换响度匹配快照";
pub const COPY_NOTICE_SNAPSHOT_RECALLED: &str = "已平滑切换混音快照并应用响度补偿";
pub const COPY_NOTICE_SNAPSHOT_CAPTURED: &str = "已保存当前混音状态至所选槽位";
pub const COPY_NOTICE_CLUTCH_ON: &str = "已开启临时解绑：可独立微调单条通道";
pub const COPY_NOTICE_CLUTCH_OFF: &str = "已恢复推子联组相对增益联动";
pub const COPY_NOTICE_REORDERED: &str = "已完成通道条拖放排序";
pub const COPY_NOTICE_ROUTED: &str = "已完成选中轨道批量输出路由";
pub const COPY_NOTICE_GROUP_CREATED: &str = "已新建编组总线并接入选中轨道";
pub const COPY_NOTICE_SEND_ADDED: &str = "已为选中轨道批量挂载效果发送";
pub const COPY_NOTICE_SOLO_CLEARED: &str = "已一键清除全部独奏，再按可恢复";
pub const COPY_NOTICE_SOLO_RESTORED: &str = "已恢复清除前的独奏组合";
pub const COPY_NOTICE_MUTE_CLEARED: &str = "已一键清除全部静音，再按可恢复";
pub const COPY_NOTICE_MUTE_RESTORED: &str = "已恢复清除前的静音组合";
pub const COPY_NOTICE_UNDONE: &str = "已单步撤销上一次混音操作";
pub const COPY_NOTICE_REDONE: &str = "已重做上一次混音操作";

pub const COPY_ACC_ROOT: &str = "混音人体工学工作台主区域";
pub const COPY_ACC_SNAPSHOT_BAR: &str = "顶部混音快照与响度匹配切换栏";
pub const COPY_ACC_STRIP_CANVAS: &str = "推子联组与通道条拖放排序画布";
pub const COPY_ACC_INSPECTOR: &str = "联组色标与快照对比侧边栏";
pub const COPY_ACC_BATCH_BAR: &str = "多选批量路由与全局清零工具栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WORKBENCH_TITLE,
    COPY_WORKBENCH_SUBTITLE,
    COPY_SECTION_SNAPSHOTS,
    COPY_SECTION_LINK_GROUPS,
    COPY_SECTION_CHANNEL_STRIPS,
    COPY_SECTION_BATCH_ROUTING,
    COPY_SECTION_SNAPSHOT_DETAIL,
    COPY_SLOT_A,
    COPY_SLOT_B,
    COPY_SLOT_C,
    COPY_SLOT_D,
    COPY_BTN_AB_TOGGLE,
    COPY_BTN_CAPTURE,
    COPY_BTN_LOUDNESS_ON,
    COPY_BTN_LOUDNESS_OFF,
    COPY_BTN_CLUTCH_ON,
    COPY_BTN_CLUTCH_OFF,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_BTN_THEME_DARK,
    COPY_BTN_THEME_LIGHT,
    COPY_SCOPE_ALL,
    COPY_SCOPE_LEVELS_PAN,
    COPY_SCOPE_SENDS,
    COPY_SCOPE_SELECTED,
    COPY_BTN_ROUTE_MASTER,
    COPY_BTN_ROUTE_FIRST_GROUP,
    COPY_BTN_CREATE_GROUP_BUS,
    COPY_BTN_BATCH_ADD_SEND,
    COPY_BTN_CLEAR_ALL_SOLO,
    COPY_BTN_RESTORE_SOLO,
    COPY_BTN_CLEAR_ALL_MUTE,
    COPY_BTN_RESTORE_MUTE,
    COPY_BADGE_CLUTCH_BANNER,
    COPY_BADGE_REORDER_ACTIVE,
    COPY_BADGE_HOVER_LINK,
    COPY_BADGE_NO_COMPENSATION,
    COPY_BADGE_MASTER_OUT,
    COPY_ATTR_SUMMARY_FULL,
    COPY_ATTR_SUMMARY_MIRROR,
    COPY_ATTR_SUMMARY_FADER,
    COPY_NOTICE_READY,
    COPY_NOTICE_SNAPSHOT_RECALLED,
    COPY_NOTICE_SNAPSHOT_CAPTURED,
    COPY_NOTICE_CLUTCH_ON,
    COPY_NOTICE_CLUTCH_OFF,
    COPY_NOTICE_REORDERED,
    COPY_NOTICE_ROUTED,
    COPY_NOTICE_GROUP_CREATED,
    COPY_NOTICE_SEND_ADDED,
    COPY_NOTICE_SOLO_CLEARED,
    COPY_NOTICE_SOLO_RESTORED,
    COPY_NOTICE_MUTE_CLEARED,
    COPY_NOTICE_MUTE_RESTORED,
    COPY_NOTICE_UNDONE,
    COPY_NOTICE_REDONE,
    COPY_ACC_ROOT,
    COPY_ACC_SNAPSHOT_BAR,
    COPY_ACC_STRIP_CANVAS,
    COPY_ACC_INSPECTOR,
    COPY_ACC_BATCH_BAR,
];

pub fn snapshot_slot_short_label(slot: u8) -> &'static str {
    match slot {
        0 => COPY_SLOT_A,
        1 => COPY_SLOT_B,
        2 => COPY_SLOT_C,
        3 => COPY_SLOT_D,
        _ => COPY_SECTION_SNAPSHOTS,
    }
}

pub fn format_db_readout(db: f64) -> String {
    if db <= -95.5 {
        "-∞ dB".to_string()
    } else if db >= 0.05 {
        format!("+{db:.1} dB")
    } else {
        format!("{db:.1} dB")
    }
}

pub fn format_compensation_readout(db: f64) -> String {
    if db.abs() < 0.05 {
        COPY_BADGE_NO_COMPENSATION.to_string()
    } else if db > 0.0 {
        format!("响度补偿 +{db:.1} dB")
    } else {
        format!("响度补偿 {db:.1} dB")
    }
}

pub fn format_pan_readout(pan: f64) -> String {
    if pan.abs() < 0.02 {
        "中置".to_string()
    } else if pan < 0.0 {
        format!("左 {:.0}%", (-pan) * 100.0)
    } else {
        format!("右 {:.0}%", pan * 100.0)
    }
}

pub fn format_selected_count(count: usize) -> String {
    format!("已选 {count} 轨")
}

pub fn format_member_count(count: usize) -> String {
    format!("{count} 条音轨")
}

pub fn format_solo_button_label(active_count: usize, has_saved: bool) -> String {
    if active_count > 0 {
        format!("{COPY_BTN_CLEAR_ALL_SOLO} ({active_count})")
    } else if has_saved {
        COPY_BTN_RESTORE_SOLO.to_string()
    } else {
        COPY_BTN_CLEAR_ALL_SOLO.to_string()
    }
}

pub fn format_mute_button_label(active_count: usize, has_saved: bool) -> String {
    if active_count > 0 {
        format!("{COPY_BTN_CLEAR_ALL_MUTE} ({active_count})")
    } else if has_saved {
        COPY_BTN_RESTORE_MUTE.to_string()
    } else {
        COPY_BTN_CLEAR_ALL_MUTE.to_string()
    }
}

pub fn format_ramp_summary(ramp_ms: f64) -> String {
    format!("平滑过渡 {ramp_ms:.0} 毫秒 · 零咔嗒切换")
}
