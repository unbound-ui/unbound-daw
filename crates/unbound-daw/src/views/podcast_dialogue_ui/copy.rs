pub const TITLE_WORKBENCH: &str = "多说话人对白编辑台";
pub const LABEL_ROLE_HOST: &str = "主持人";
pub const LABEL_ROLE_CO_HOST: &str = "联合主持";
pub const LABEL_ROLE_GUEST: &str = "嘉宾";
pub const LABEL_ROLE_NARRATOR: &str = "旁白";
pub const LABEL_ROLE_MUSIC_BED: &str = "背景配乐";
pub const LABEL_ROLE_SFX: &str = "音效";

pub const ACTION_PREVIEW_SILENCE_TRIM: &str = "一键预览静音裁剪";
pub const ACTION_UNDO_SILENCE_TRIM: &str = "撤销静音裁剪";
pub const LABEL_DUCKING_CURVE_TITLE: &str = "背景配乐避让曲线";
pub const LABEL_DUCKING_TOTAL: &str = "总避让包络";
pub const LABEL_DUCKING_VOICE_BAND: &str = "人声频段避让";
pub const LABEL_DUCKING_DEPTH: &str = "避让深度";
pub const LABEL_ESTIMATED_SAVED_TIME: &str = "预计精简时长";
pub const LABEL_TRIM_ACTIVE: &str = "待裁剪";
pub const LABEL_TRIM_EXEMPT: &str = "已豁免";
pub const LABEL_SPEAKING_ACTIVE: &str = "发言中";
pub const LABEL_SPEAKING_IDLE: &str = "待机";
pub const LABEL_EMPTY_SPEAKERS: &str = "暂未添加说话人轨道";
pub const LABEL_TIME_AXIS: &str = "时间标尺";
pub const LABEL_PLAYHEAD: &str = "播放头";
pub const SEMANTIC_WORKBENCH_DESC: &str = "多说话人对白编辑、静音裁剪预览与背景配乐避让曲线画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    TITLE_WORKBENCH,
    LABEL_ROLE_HOST,
    LABEL_ROLE_CO_HOST,
    LABEL_ROLE_GUEST,
    LABEL_ROLE_NARRATOR,
    LABEL_ROLE_MUSIC_BED,
    LABEL_ROLE_SFX,
    ACTION_PREVIEW_SILENCE_TRIM,
    ACTION_UNDO_SILENCE_TRIM,
    LABEL_DUCKING_CURVE_TITLE,
    LABEL_DUCKING_TOTAL,
    LABEL_DUCKING_VOICE_BAND,
    LABEL_DUCKING_DEPTH,
    LABEL_ESTIMATED_SAVED_TIME,
    LABEL_TRIM_ACTIVE,
    LABEL_TRIM_EXEMPT,
    LABEL_SPEAKING_ACTIVE,
    LABEL_SPEAKING_IDLE,
    LABEL_EMPTY_SPEAKERS,
    LABEL_TIME_AXIS,
    LABEL_PLAYHEAD,
    SEMANTIC_WORKBENCH_DESC,
];

pub fn format_duration_ms_zh(duration_ms: u64) -> String {
    let total_tenths = duration_ms / 100;
    let total_secs = duration_ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    let tenths = total_tenths % 10;
    if mins > 0 {
        format!("{mins}分{secs}.{tenths}秒")
    } else {
        format!("{secs}.{tenths}秒")
    }
}

pub fn format_ruler_time_ms(position_ms: u64) -> String {
    let total_secs = position_ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

pub fn format_gain_db_zh(gain_db: f64) -> String {
    let safe = if gain_db.is_finite() { gain_db } else { 0.0 };
    if safe > 0.05 {
        format!("+{safe:.1}分贝")
    } else if safe < -0.05 {
        format!("{safe:.1}分贝")
    } else {
        "0.0分贝".to_string()
    }
}

pub fn format_saved_summary_zh(saved_ms: u64) -> String {
    format!(
        "{LABEL_ESTIMATED_SAVED_TIME} {}",
        format_duration_ms_zh(saved_ms)
    )
}
