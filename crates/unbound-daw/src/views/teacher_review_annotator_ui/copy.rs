#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    panel_title: "师生批注复盘",
    tab_all_notes: "全部批注",
    tab_open_notes: "待处理",
    audition_student: "学生轨",
    audition_reference: "示范轨",
    audition_split: "分轨对比",
    deviation_timing_label: "节奏偏移",
    deviation_pitch_label: "音准偏差",
    deviation_dynamics_label: "力度动态差",
    mark_resolved_btn: "标记已解决",
    reopen_btn: "重新打开",
    reply_placeholder: "输入批注回复内容",
    stamp_timing_rush: "略抢拍",
    stamp_timing_drag: "略拖拍",
    stamp_pitch_sharp: "音偏高",
    stamp_pitch_flat: "音偏低",
    stamp_great_take: "演奏出色",
};

pub const QUICK_STAMPS: [&str; 5] = [
    UI_COPY_CATALOG.stamp_timing_rush,
    UI_COPY_CATALOG.stamp_timing_drag,
    UI_COPY_CATALOG.stamp_pitch_sharp,
    UI_COPY_CATALOG.stamp_pitch_flat,
    UI_COPY_CATALOG.stamp_great_take,
];
