pub struct UiCopyCatalog {
    pub panel_title: &'static str,
    pub tab_all_notes: &'static str,
    pub tab_open_notes: &'static str,
    pub audition_student: &'static str,
    pub audition_reference: &'static str,
    pub audition_split: &'static str,
    pub deviation_timing_label: &'static str,
    pub deviation_pitch_label: &'static str,
    pub deviation_dynamics_label: &'static str,
    pub mark_resolved_btn: &'static str,
    pub reopen_btn: &'static str,
    pub reply_placeholder: &'static str,
    pub stamp_timing_rush: &'static str,
    pub stamp_timing_drag: &'static str,
    pub stamp_pitch_sharp: &'static str,
    pub stamp_pitch_flat: &'static str,
    pub stamp_great_take: &'static str,
}

pub const UI_COPY_CATALOG: UiCopyCatalog = UiCopyCatalog {
    panel_title: "师生批注复盘台",
    tab_all_notes: "全部批注",
    tab_open_notes: "待处理批注",
    audition_student: "学生演奏",
    audition_reference: "示范参考",
    audition_split: "分耳对比",
    deviation_timing_label: "节奏偏移",
    deviation_pitch_label: "音准偏差",
    deviation_dynamics_label: "力度动态",
    mark_resolved_btn: "标记已解决",
    reopen_btn: "重新打开",
    reply_placeholder: "输入批注回复内容",
    stamp_timing_rush: "略微抢拍",
    stamp_timing_drag: "略微拖拍",
    stamp_pitch_sharp: "音准偏高",
    stamp_pitch_flat: "音准偏低",
    stamp_great_take: "演绎出色",
};

pub const LABEL_TIMELINE_TITLE: &str = "批注时间轴";
pub const LABEL_DEVIATION_TITLE: &str = "练习偏差评估";
pub const LABEL_COMPOSITE_SCORE: &str = "综合评分";
pub const LABEL_IN_TOLERANCE: &str = "达标";
pub const LABEL_OUT_TOLERANCE: &str = "超差";
pub const LABEL_ACTIVE_NOTE: &str = "当前批注详情";
pub const LABEL_NO_SELECTION: &str = "暂未选中批注";
pub const LABEL_EMPTY_MARKERS: &str = "暂无匹配批注标记";
pub const LABEL_QUICK_STAMPS: &str = "快捷评语";
pub const LABEL_STATUS_OPEN: &str = "待处理";
pub const LABEL_STATUS_RESOLVED: &str = "已解决";
pub const LABEL_REPLY_COUNT_PREFIX: &str = "回复";
pub const LABEL_UNIT_MS: &str = "毫秒";
pub const LABEL_UNIT_CENTS: &str = "音分";
pub const LABEL_UNIT_DB: &str = "分贝";
