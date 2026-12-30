pub const COPY_WORKBENCH_TITLE: &str = "单音符表达与力度塑形工作台";
pub const COPY_WORKBENCH_SUBTITLE: &str = "单音符弯音、音色滑控、触后压力三泳道与力度笔刷塑形";

pub const COPY_TOOL_PITCH_CURVE: &str = "弯音曲线";
pub const COPY_TOOL_SLIDE_CURVE: &str = "音色滑控";
pub const COPY_TOOL_PRESSURE_CURVE: &str = "触后压力";
pub const COPY_TOOL_VELOCITY_BRUSH: &str = "力度笔刷";
pub const COPY_TOOL_VELOCITY_RAMP: &str = "斜坡塑形";
pub const COPY_TOOL_VELOCITY_DYNAMICS: &str = "力度压缩";

pub const COPY_LANE_PITCH_BEND: &str = "单音符弯音";
pub const COPY_LANE_SLIDE: &str = "音色滑控";
pub const COPY_LANE_PRESSURE: &str = "触后压力";
pub const COPY_LANE_VELOCITY: &str = "力度与笔刷";

pub const COPY_RAMP_LINEAR: &str = "线性斜坡";
pub const COPY_RAMP_EXPONENTIAL: &str = "指数曲线";
pub const COPY_RAMP_S_CURVE: &str = "平滑过渡";

pub const COPY_BTN_APPLY_CRESCENDO: &str = "应用渐强";
pub const COPY_BTN_APPLY_DECRESCENDO: &str = "应用渐弱";
pub const COPY_BTN_APPLY_BRUSH: &str = "应用笔刷轨迹";
pub const COPY_BTN_APPLY_COMPRESS: &str = "压缩动态";
pub const COPY_BTN_APPLY_EXPAND: &str = "扩展动态";
pub const COPY_BTN_APPLY_RANDOMIZE: &str = "随机微调";
pub const COPY_BTN_INLINE_PITCH_ON: &str = "音符内联弯音：开启";
pub const COPY_BTN_INLINE_PITCH_OFF: &str = "音符内联弯音：关闭";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_BTN_ZONE_SINGLE: &str = "下分区全通道";
pub const COPY_BTN_ZONE_SPLIT: &str = "双分区均衡";

pub const COPY_SECTION_TOOLS: &str = "表达与力度工具";
pub const COPY_SECTION_SHAPING: &str = "斜坡与动态塑形";
pub const COPY_SECTION_INSPECTOR: &str = "单音符表达检查器";
pub const COPY_SECTION_ZONE: &str = "分区通道分配";
pub const COPY_SECTION_NOTES: &str = "音符列表";

pub const COPY_STATUS_READY: &str = "单音符表达工作台已就绪";
pub const COPY_STATUS_CRESCENDO_APPLIED: &str = "已应用渐强力度斜坡";
pub const COPY_STATUS_DECRESCENDO_APPLIED: &str = "已应用渐弱力度斜坡";
pub const COPY_STATUS_BRUSH_APPLIED: &str = "已应用力度自由笔刷轨迹";
pub const COPY_STATUS_COMPRESS_APPLIED: &str = "已应用力度压缩与限幅";
pub const COPY_STATUS_EXPAND_APPLIED: &str = "已应用力度扩展与限幅";
pub const COPY_STATUS_RANDOMIZE_APPLIED: &str = "已按固定种子完成力度随机微调";
pub const COPY_STATUS_UNDONE: &str = "已撤销上一步塑形操作";
pub const COPY_STATUS_REDONE: &str = "已重做塑形操作";
pub const COPY_STATUS_NOTHING_TO_UNDO: &str = "暂无可撤销记录";
pub const COPY_STATUS_NOTHING_TO_REDO: &str = "暂无可重做记录";
pub const COPY_STATUS_ZONE_UPDATED: &str = "已更新分区通道配置";
pub const COPY_STATUS_CURVE_UPDATED: &str = "已更新单音符表达曲线";

pub const COPY_ACC_WORKBENCH_ROOT: &str = "单音符表达与力度塑形工作台主面板";
pub const COPY_ACC_TOOLBAR: &str = "单音符表达工具栏";
pub const COPY_ACC_SHAPING_BAR: &str = "力度斜坡与动态塑形栏";
pub const COPY_ACC_CANVAS: &str = "三泳道单音符表达与力度画布";
pub const COPY_ACC_INSPECTOR: &str = "单音符表达参数检查器";

pub fn format_pitch_bend_badge(semitones: f64) -> String {
    format!("弯音 {semitones:+.1} 半音")
}

pub fn format_slide_badge(slide: f64) -> String {
    format!("音色滑控 {:.0}%", slide * 100.0)
}

pub fn format_pressure_badge(pressure: f64) -> String {
    format!("触后压力 {:.0}%", pressure * 100.0)
}

pub fn format_release_velocity_badge(velocity: u8) -> String {
    format!("离键力度 {velocity}")
}

pub fn format_chance_badge(chance_percent: f64) -> String {
    format!("触发概率 {chance_percent:.0}%")
}

pub fn format_velocity_range_badge(range: u8) -> String {
    format!("力度随机带 ±{range}")
}

pub fn format_dynamics_badge(ratio: f64, min_clamp: u8, max_clamp: u8) -> String {
    format!("动态比率 {ratio:.2} · 范围 {min_clamp}–{max_clamp}")
}

pub fn format_zone_badge(lower: u8, upper: u8, bend_range: u8) -> String {
    format!("下区 {lower} 通道 · 上区 {upper} 通道 · 弯音 ±{bend_range}")
}

pub fn format_note_channel_badge(
    note_index: usize,
    pitch: u8,
    velocity: u8,
    channel: Option<u8>,
) -> String {
    match channel {
        Some(ch) => format!("音符 #{note_index} · 音高 {pitch} · 力度 {velocity} · 通道 {ch}"),
        None => format!("音符 #{note_index} · 音高 {pitch} · 力度 {velocity}"),
    }
}

pub fn format_history_badge(undo_count: usize, redo_count: usize) -> String {
    format!("可撤销 {undo_count} · 可重做 {redo_count}")
}

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WORKBENCH_TITLE,
    COPY_WORKBENCH_SUBTITLE,
    COPY_TOOL_PITCH_CURVE,
    COPY_TOOL_SLIDE_CURVE,
    COPY_TOOL_PRESSURE_CURVE,
    COPY_TOOL_VELOCITY_BRUSH,
    COPY_TOOL_VELOCITY_RAMP,
    COPY_TOOL_VELOCITY_DYNAMICS,
    COPY_LANE_PITCH_BEND,
    COPY_LANE_SLIDE,
    COPY_LANE_PRESSURE,
    COPY_LANE_VELOCITY,
    COPY_RAMP_LINEAR,
    COPY_RAMP_EXPONENTIAL,
    COPY_RAMP_S_CURVE,
    COPY_BTN_APPLY_CRESCENDO,
    COPY_BTN_APPLY_DECRESCENDO,
    COPY_BTN_APPLY_BRUSH,
    COPY_BTN_APPLY_COMPRESS,
    COPY_BTN_APPLY_EXPAND,
    COPY_BTN_APPLY_RANDOMIZE,
    COPY_BTN_INLINE_PITCH_ON,
    COPY_BTN_INLINE_PITCH_OFF,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_BTN_ZONE_SINGLE,
    COPY_BTN_ZONE_SPLIT,
    COPY_SECTION_TOOLS,
    COPY_SECTION_SHAPING,
    COPY_SECTION_INSPECTOR,
    COPY_SECTION_ZONE,
    COPY_SECTION_NOTES,
    COPY_STATUS_READY,
    COPY_STATUS_CRESCENDO_APPLIED,
    COPY_STATUS_DECRESCENDO_APPLIED,
    COPY_STATUS_BRUSH_APPLIED,
    COPY_STATUS_COMPRESS_APPLIED,
    COPY_STATUS_EXPAND_APPLIED,
    COPY_STATUS_RANDOMIZE_APPLIED,
    COPY_STATUS_UNDONE,
    COPY_STATUS_REDONE,
    COPY_STATUS_NOTHING_TO_UNDO,
    COPY_STATUS_NOTHING_TO_REDO,
    COPY_STATUS_ZONE_UPDATED,
    COPY_STATUS_CURVE_UPDATED,
    COPY_ACC_WORKBENCH_ROOT,
    COPY_ACC_TOOLBAR,
    COPY_ACC_SHAPING_BAR,
    COPY_ACC_CANVAS,
    COPY_ACC_INSPECTOR,
];
