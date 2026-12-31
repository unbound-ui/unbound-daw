pub const COPY_HUD_TITLE: &str = "多轨拼轨与组锁控制台";
pub const COPY_HUD_SUBTITLE: &str = "快速切换录音版本、锁定编辑组并微调接缝交叉淡化";

pub const COPY_ACC_ROOT: &str = "多轨拼轨与组锁悬浮控制台";
pub const COPY_ACC_CANVAS: &str = "多轨拼轨泳道画布";
pub const COPY_ACC_SCHEME_BAR: &str = "拼轨方案切换栏";
pub const COPY_ACC_SEAM_BAR: &str = "接缝交叉淡化控制栏";

pub const COPY_MODE_SLIP: &str = "自由滑动";
pub const COPY_MODE_SHUFFLE: &str = "紧缩重排";
pub const COPY_MODE_RIPPLE: &str = "波纹联动";
pub const COPY_MODE_GRID: &str = "网格吸附";

pub const COPY_GROUP_UNLOCKED: &str = "组锁已解除";
pub const COPY_GROUP_ALL_UNLOCKED: &str = "联动全部未锁轨";

pub const COPY_CURVE_EQUAL_POWER: &str = "等功率";
pub const COPY_CURVE_LINEAR: &str = "线性";
pub const COPY_CURVE_S_CURVE: &str = "S形曲线";
pub const COPY_CURVE_LOGARITHMIC: &str = "对数曲线";

pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_BTN_AUDITION_ON: &str = "试听中";
pub const COPY_BTN_AUDITION_OFF: &str = "试听";
pub const COPY_BTN_MUTE_ON: &str = "已静音";
pub const COPY_BTN_MUTE_OFF: &str = "静音";
pub const COPY_BTN_FAVORITE_ON: &str = "已收藏";
pub const COPY_BTN_FAVORITE_OFF: &str = "收藏";
pub const COPY_BTN_ZERO_CROSS_ON: &str = "零交叉已启用";
pub const COPY_BTN_ZERO_CROSS_OFF: &str = "零交叉未启用";
pub const COPY_BTN_PROTECTED: &str = "轨道已保护";
pub const COPY_BTN_EDITABLE: &str = "可编辑";
pub const COPY_BTN_PINNED: &str = "已固定快照";
pub const COPY_BTN_CLONE_SCHEME: &str = "复制方案";
pub const COPY_BTN_CYCLE_GROUP: &str = "切换组锁";

pub const COPY_SECTION_SCHEMES: &str = "拼轨方案";
pub const COPY_SECTION_LANES: &str = "录音泳道";
pub const COPY_SECTION_SEAM: &str = "接缝淡化";
pub const COPY_EMPTY_LANES: &str = "当前暂无可用录音泳道，请先录制或导入多遍录音";

pub const COPY_STATUS_READY: &str = "拼轨控制台已就绪";
pub const COPY_STATUS_TAKE_SWITCHED: &str = "已切换当前激活录音泳道";
pub const COPY_STATUS_SWIPE_APPLIED: &str = "已更新划选拼轨区间";
pub const COPY_STATUS_SCHEME_SWITCHED: &str = "已切换拼轨对比方案";
pub const COPY_STATUS_SCHEME_CLONED: &str = "已复制并创建新的拼轨方案";
pub const COPY_STATUS_GROUP_CHANGED: &str = "已更新编辑组锁定范围";
pub const COPY_STATUS_MODE_CHANGED: &str = "已切换时间线编辑模式";
pub const COPY_STATUS_SEAM_UPDATED: &str = "已更新接缝交叉淡化参数";
pub const COPY_STATUS_AUDITION_UPDATED: &str = "已更新单轨试听状态";
pub const COPY_STATUS_MUTE_UPDATED: &str = "已更新录音泳道静音状态";
pub const COPY_STATUS_FAVORITE_UPDATED: &str = "已更新录音泳道收藏标记";
pub const COPY_STATUS_PROTECTION_UPDATED: &str = "已更新轨道保护状态";
pub const COPY_STATUS_UNDONE: &str = "已撤销上一步拼轨操作";
pub const COPY_STATUS_REDONE: &str = "已重做拼轨操作";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("hud_title", COPY_HUD_TITLE),
    ("hud_subtitle", COPY_HUD_SUBTITLE),
    ("acc_root", COPY_ACC_ROOT),
    ("acc_canvas", COPY_ACC_CANVAS),
    ("acc_scheme_bar", COPY_ACC_SCHEME_BAR),
    ("acc_seam_bar", COPY_ACC_SEAM_BAR),
    ("mode_slip", COPY_MODE_SLIP),
    ("mode_shuffle", COPY_MODE_SHUFFLE),
    ("mode_ripple", COPY_MODE_RIPPLE),
    ("mode_grid", COPY_MODE_GRID),
    ("group_unlocked", COPY_GROUP_UNLOCKED),
    ("group_all_unlocked", COPY_GROUP_ALL_UNLOCKED),
    ("curve_equal_power", COPY_CURVE_EQUAL_POWER),
    ("curve_linear", COPY_CURVE_LINEAR),
    ("curve_s_curve", COPY_CURVE_S_CURVE),
    ("curve_logarithmic", COPY_CURVE_LOGARITHMIC),
    ("btn_undo", COPY_BTN_UNDO),
    ("btn_redo", COPY_BTN_REDO),
    ("btn_audition_on", COPY_BTN_AUDITION_ON),
    ("btn_audition_off", COPY_BTN_AUDITION_OFF),
    ("btn_mute_on", COPY_BTN_MUTE_ON),
    ("btn_mute_off", COPY_BTN_MUTE_OFF),
    ("btn_favorite_on", COPY_BTN_FAVORITE_ON),
    ("btn_favorite_off", COPY_BTN_FAVORITE_OFF),
    ("btn_zero_cross_on", COPY_BTN_ZERO_CROSS_ON),
    ("btn_zero_cross_off", COPY_BTN_ZERO_CROSS_OFF),
    ("btn_protected", COPY_BTN_PROTECTED),
    ("btn_editable", COPY_BTN_EDITABLE),
    ("btn_pinned", COPY_BTN_PINNED),
    ("btn_clone_scheme", COPY_BTN_CLONE_SCHEME),
    ("btn_cycle_group", COPY_BTN_CYCLE_GROUP),
    ("section_schemes", COPY_SECTION_SCHEMES),
    ("section_lanes", COPY_SECTION_LANES),
    ("section_seam", COPY_SECTION_SEAM),
    ("empty_lanes", COPY_EMPTY_LANES),
    ("status_ready", COPY_STATUS_READY),
    ("status_take_switched", COPY_STATUS_TAKE_SWITCHED),
    ("status_swipe_applied", COPY_STATUS_SWIPE_APPLIED),
    ("status_scheme_switched", COPY_STATUS_SCHEME_SWITCHED),
    ("status_scheme_cloned", COPY_STATUS_SCHEME_CLONED),
    ("status_group_changed", COPY_STATUS_GROUP_CHANGED),
    ("status_mode_changed", COPY_STATUS_MODE_CHANGED),
    ("status_seam_updated", COPY_STATUS_SEAM_UPDATED),
    ("status_audition_updated", COPY_STATUS_AUDITION_UPDATED),
    ("status_mute_updated", COPY_STATUS_MUTE_UPDATED),
    ("status_favorite_updated", COPY_STATUS_FAVORITE_UPDATED),
    ("status_protection_updated", COPY_STATUS_PROTECTION_UPDATED),
    ("status_undone", COPY_STATUS_UNDONE),
    ("status_redone", COPY_STATUS_REDONE),
];

pub fn format_take_title(take_number: u32, peak_dbfs: f64) -> String {
    format!("第 {take_number} 遍录音 · {peak_dbfs:.1} 分贝")
}

pub fn format_scheme_label(index: usize, active_take_count: usize) -> String {
    let slot = index.saturating_add(1);
    format!("方案 {slot}（{active_take_count} 段）")
}

pub fn format_group_lock_label(group_id: u32) -> String {
    format!("锁定组 #{group_id}")
}

pub fn format_seam_readout(duration_ms: f64, curve_label: &str, zero_cross_snap: bool) -> String {
    let snap_text = if zero_cross_snap {
        COPY_BTN_ZERO_CROSS_ON
    } else {
        COPY_BTN_ZERO_CROSS_OFF
    };
    format!("接缝 {duration_ms:.0} 毫秒 · {curve_label} · {snap_text}")
}

pub fn format_version_badge(version_index: u32, version_count: usize, pinned: bool) -> String {
    if pinned {
        format!("版本 {version_index}/{version_count} · {COPY_BTN_PINNED}")
    } else {
        format!("版本 {version_index}/{version_count}")
    }
}

pub fn format_undo_depth_badge(undo_count: usize, redo_count: usize) -> String {
    format!("可撤销 {undo_count} · 可重做 {redo_count}")
}

pub fn format_lane_slice_ratio(start_ratio: f32, end_ratio: f32) -> String {
    let pct = ((end_ratio - start_ratio).clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("选中 {pct}%")
}
