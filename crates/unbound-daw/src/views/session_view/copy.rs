use unbound_daw_core::session_launcher::LaunchQuantize;

use super::types::{SlotVisualState, WorkspaceViewMode};

pub const COPY_SESSION_TITLE: &str = "场景触发矩阵";
pub const COPY_MODE_SESSION: &str = "场景视图";
pub const COPY_MODE_ARRANGEMENT: &str = "时间轴";
pub const COPY_BTN_SWITCH_VIEW: &str = "切换视图";
pub const COPY_BTN_RECORD_TO_ARRANGEMENT: &str = "录制到时间轴";
pub const COPY_BTN_STOP_RECORD_TO_ARRANGEMENT: &str = "停止并写入时间轴";
pub const COPY_BTN_STOP_ALL: &str = "停止全部";
pub const COPY_BTN_STOP_TRACK: &str = "停止";
pub const COPY_BTN_ADD_SCENE: &str = "新增场景";
pub const COPY_BTN_TRIGGER_SCENE: &str = "触发场景";
pub const COPY_BTN_MUTE: &str = "静音";
pub const COPY_BTN_SOLO: &str = "独奏";
pub const COPY_BTN_ARM: &str = "武装";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_MASTER_COLUMN_HEADER: &str = "场景主控";
pub const COPY_GLOBAL_QUANTIZE_LABEL: &str = "全局量化";
pub const COPY_SLOT_QUANTIZE_LABEL: &str = "槽位量化";
pub const COPY_EMPTY_MATRIX_HINT: &str = "尚未创建场景，点击“新增场景”开始编排片段矩阵";
pub const COPY_EMPTY_TRACKS_HINT: &str = "当前工程暂无音轨，添加音轨后即可在矩阵中触发片段";
pub const COPY_ARRANGEMENT_HANDOFF_HINT: &str = "当前处于时间轴模式，已保留工程选区与播放状态";
pub const COPY_RECORDING_ACTIVE: &str = "录制中";
pub const COPY_RECORDING_IDLE: &str = "未录制";

pub const COPY_STATUS_READY: &str = "场景视图已就绪";
pub const COPY_STATUS_SWITCHED_TO_SESSION: &str = "已切换至场景视图";
pub const COPY_STATUS_SWITCHED_TO_ARRANGEMENT: &str = "已切换至时间轴视图";
pub const COPY_STATUS_SLOT_LAUNCHED: &str = "已触发片段槽位";
pub const COPY_STATUS_SLOT_QUEUED: &str = "片段已排队等待量化触发";
pub const COPY_STATUS_SLOT_RECORDING: &str = "已进入片段槽位录制态";
pub const COPY_STATUS_TRACK_STOPPED: &str = "已触发单轨停止";
pub const COPY_STATUS_SCENE_TRIGGERED: &str = "已触发整行场景";
pub const COPY_STATUS_STOP_ALL: &str = "已发送全局停止全部片段指令";
pub const COPY_STATUS_SCENE_ADDED: &str = "已新增场景行";
pub const COPY_STATUS_SCENE_REMOVED: &str = "已移除场景行";
pub const COPY_STATUS_QUANTIZE_UPDATED: &str = "已更新量化模式";
pub const COPY_STATUS_RECORDING_STARTED: &str = "已开启录制到时间轴";
pub const COPY_STATUS_RECORDING_STOPPED_EMPTY: &str = "已停止录制，本次未捕获可写入片段";
pub const COPY_STATUS_UNDONE: &str = "已撤销上一步场景矩阵操作";
pub const COPY_STATUS_REDONE: &str = "已重做场景矩阵操作";
pub const COPY_STATUS_NOTHING_TO_UNDO: &str = "当前无可撤销的场景操作";
pub const COPY_STATUS_NOTHING_TO_REDO: &str = "当前无可重做的场景操作";

pub const COPY_ACC_SESSION_ROOT: &str = "场景触发矩阵工作区";
pub const COPY_ACC_MATRIX_CANVAS: &str = "轨道与场景片段触发矩阵画布";
pub const COPY_ACC_MASTER_COLUMN: &str = "右侧场景主控列";
pub const COPY_ACC_MODE_SWITCHER: &str = "场景视图与时间轴切换开关";
pub const COPY_ACC_QUANTIZE_BAR: &str = "全局量化模式选择条";
pub const COPY_ACC_RECORDING_BAR: &str = "录制到时间轴状态条";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_SESSION_TITLE,
    COPY_MODE_SESSION,
    COPY_MODE_ARRANGEMENT,
    COPY_BTN_SWITCH_VIEW,
    COPY_BTN_RECORD_TO_ARRANGEMENT,
    COPY_BTN_STOP_RECORD_TO_ARRANGEMENT,
    COPY_BTN_STOP_ALL,
    COPY_BTN_STOP_TRACK,
    COPY_BTN_ADD_SCENE,
    COPY_BTN_TRIGGER_SCENE,
    COPY_BTN_MUTE,
    COPY_BTN_SOLO,
    COPY_BTN_ARM,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_MASTER_COLUMN_HEADER,
    COPY_GLOBAL_QUANTIZE_LABEL,
    COPY_SLOT_QUANTIZE_LABEL,
    COPY_EMPTY_MATRIX_HINT,
    COPY_EMPTY_TRACKS_HINT,
    COPY_ARRANGEMENT_HANDOFF_HINT,
    COPY_RECORDING_ACTIVE,
    COPY_RECORDING_IDLE,
    COPY_STATUS_READY,
    COPY_STATUS_SWITCHED_TO_SESSION,
    COPY_STATUS_SWITCHED_TO_ARRANGEMENT,
    COPY_STATUS_SLOT_LAUNCHED,
    COPY_STATUS_SLOT_QUEUED,
    COPY_STATUS_SLOT_RECORDING,
    COPY_STATUS_TRACK_STOPPED,
    COPY_STATUS_SCENE_TRIGGERED,
    COPY_STATUS_STOP_ALL,
    COPY_STATUS_SCENE_ADDED,
    COPY_STATUS_SCENE_REMOVED,
    COPY_STATUS_QUANTIZE_UPDATED,
    COPY_STATUS_RECORDING_STARTED,
    COPY_STATUS_RECORDING_STOPPED_EMPTY,
    COPY_STATUS_UNDONE,
    COPY_STATUS_REDONE,
    COPY_STATUS_NOTHING_TO_UNDO,
    COPY_STATUS_NOTHING_TO_REDO,
    COPY_ACC_SESSION_ROOT,
    COPY_ACC_MATRIX_CANVAS,
    COPY_ACC_MASTER_COLUMN,
    COPY_ACC_MODE_SWITCHER,
    COPY_ACC_QUANTIZE_BAR,
    COPY_ACC_RECORDING_BAR,
];

pub const fn view_mode_label(mode: WorkspaceViewMode) -> &'static str {
    match mode {
        WorkspaceViewMode::Session => COPY_MODE_SESSION,
        WorkspaceViewMode::Arrangement => COPY_MODE_ARRANGEMENT,
    }
}

pub const fn quantize_label(quantize: LaunchQuantize) -> &'static str {
    match quantize {
        LaunchQuantize::None => "关闭量化",
        LaunchQuantize::Beat1 => "1 拍",
        LaunchQuantize::Bar1 => "1 小节",
        LaunchQuantize::Bar2 => "2 小节",
        LaunchQuantize::Bar4 => "4 小节",
        LaunchQuantize::Global => "跟随全局",
    }
}

pub const fn slot_state_label(state: SlotVisualState) -> &'static str {
    match state {
        SlotVisualState::Empty => "空槽位",
        SlotVisualState::Stopped => "已就绪",
        SlotVisualState::QueuedLaunch => "排队触发",
        SlotVisualState::Playing => "播放中",
        SlotVisualState::QueuedStop => "排队停止",
        SlotVisualState::Recording => "录制中",
    }
}

pub fn format_scene_default_name(index_1_based: usize) -> String {
    format!("场景 {index_1_based}")
}

pub fn format_scene_count_badge(count: usize) -> String {
    format!("共 {count} 个场景")
}

pub fn format_scene_meta_label(bpm_override: Option<f64>, time_sig: Option<(u8, u8)>) -> String {
    match (bpm_override, time_sig) {
        (Some(bpm), Some((num, den))) => format!("{bpm:.0} 拍/分 · {num}/{den}"),
        (Some(bpm), None) => format!("{bpm:.0} 拍/分"),
        (None, Some((num, den))) => format!("{num}/{den}"),
        (None, None) => String::new(),
    }
}

pub fn format_recording_commit_status(midi_clips: usize, audio_clips: usize) -> String {
    let total = midi_clips.saturating_add(audio_clips);
    format!("已写入时间轴（共 {total} 个片段）")
}

pub fn format_recording_badge(is_recording: bool, captured_segments: usize) -> String {
    if is_recording {
        format!("录制中 · 已捕获 {captured_segments} 段")
    } else if captured_segments > 0 {
        format!("已写入 {captured_segments} 段")
    } else {
        COPY_RECORDING_IDLE.to_string()
    }
}
