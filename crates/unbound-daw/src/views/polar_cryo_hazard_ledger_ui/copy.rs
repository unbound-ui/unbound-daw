pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "极地冰川冻土灾害预警与研判台账"),
    ("filter_all", "全部监测事件"),
    ("filter_watch", "融沉关注及以上"),
    ("filter_warning", "崩解预警及以上"),
    ("filter_emergency", "仅看紧急避险"),
    ("col_station", "监测台站"),
    ("col_category", "事件类别"),
    ("col_freq", "主频指标"),
    ("col_duration", "持续时长"),
    ("col_window", "响应时限"),
    ("action_confirm", "确认灾害预警"),
    ("action_dismiss", "标记风雪误报"),
    ("action_export_csv", "导出极地台账"),
    ("label_checksum", "台账校验摘要"),
    ("empty_rows", "当前筛选条件下无极地灾害监测记录"),
];

pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
