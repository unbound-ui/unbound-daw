pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "多房间对讲矩阵与按键台"),
    ("section_keypanel", "快捷通话按键面板"),
    ("section_partyline", "群呼对讲总线"),
    ("section_matrix", "交叉点路由矩阵"),
    ("badge_talk", "通话中"),
    ("badge_listen", "监听中"),
    ("badge_latch", "已锁存"),
    ("badge_mix_minus", "防自回声已启用"),
    ("badge_offline", "设备离线"),
    ("action_all_call", "全员广播"),
    ("action_clear_latch", "释放全部锁存"),
    ("status_ready", "对讲矩阵路由正常，零自环冲突"),
    ("status_loop_warn", "检测到潜在回环路径，已自动隔离"),
];

#[must_use]
pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
