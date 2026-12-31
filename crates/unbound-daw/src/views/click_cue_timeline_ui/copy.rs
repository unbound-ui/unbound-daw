pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("click_cue.title", "节拍图与提示时间线"),
    ("click_cue.lane.tempo_map", "速度与拍号轨"),
    ("click_cue.lane.subdivision", "细分与重音轨"),
    ("click_cue.lane.drop_click", "静音小节警示"),
    ("click_cue.lane.cue_voice", "语音提示标旗"),
    ("click_cue.lane.count_in", "预备拍倒计时"),
    ("click_cue.unit.bpm", "拍每分"),
    ("click_cue.unit.bar", "小节"),
    ("click_cue.unit.beat", "拍"),
    ("click_cue.status.playing", "播放中"),
    ("click_cue.status.stopped", "已停止"),
    ("click_cue.status.count_in", "预备拍中"),
    ("click_cue.status.drop_active", "静音小节生效"),
    ("click_cue.badge.drop_bar", "静音小节"),
    ("click_cue.badge.pre_roll", "提前提示"),
    ("click_cue.badge.ducking", "伴奏闪避"),
    ("click_cue.subdivision.quarter", "四分音符"),
    ("click_cue.subdivision.eighth", "八分音符"),
    ("click_cue.subdivision.triplet", "三连音"),
    ("click_cue.subdivision.sixteenth", "十六分音符"),
    ("click_cue.subdivision.sextuplet", "六连音"),
    ("click_cue.subdivision.dotted_eighth", "附点八分"),
    ("click_cue.accent.silent", "休止"),
    ("click_cue.accent.ghost", "鬼音"),
    ("click_cue.accent.normal", "常规"),
    ("click_cue.accent.primary", "次强拍"),
    ("click_cue.accent.downbeat", "强拍"),
    ("click_cue.cue.section_intro", "段落进入"),
    ("click_cue.cue.count_in_1234", "一二三四预备"),
    ("click_cue.cue.repeat_section", "段落反复"),
    ("click_cue.cue.transition_warning", "转段预警"),
    ("click_cue.cue.breakdown_quiet", "静音减配"),
    ("click_cue.cue.ending_hold", "尾奏保持"),
    ("click_cue.cue.custom_voice", "自定义语音"),
    ("click_cue.empty.sections", "尚未编排节拍段落"),
    ("click_cue.empty.cues", "暂无语音提示事件"),
    ("click_cue.theme.dark", "深色演播室"),
    ("click_cue.theme.light", "浅色演播室"),
    ("click_cue.theme.warm_analog", "暖色模拟"),
    ("click_cue.theme.high_contrast", "高对比度"),
];

#[must_use]
pub fn lookup_copy(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
