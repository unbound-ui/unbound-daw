use unbound_daw_core::arrangement_ergonomics::{
    ArrangerFlattenReport, CrossfadeCurveKind, RippleEditMode, RippleImpactPreview,
};
use unbound_daw_core::arranger_track::ArrangerSectionKind;

pub const COPY_PANEL_TITLE: &str = "时间轴编排工作台";
pub const COPY_PANEL_SUBTITLE: &str = "波纹联动剪辑、智能交叉淡化与编曲段落展平";
pub const COPY_TAB_RIPPLE: &str = "波纹联动";
pub const COPY_TAB_CROSSFADE: &str = "智能交叉淡化";
pub const COPY_TAB_CHAIN: &str = "编曲段落链";

pub const COPY_RIPPLE_TITLE: &str = "时间轴波纹编辑";
pub const COPY_RIPPLE_SUBTITLE: &str = "删减或插入小节时自动顺移后方片段、自动化锚点与速度标记";
pub const COPY_RIPPLE_MODE_OFF: &str = "波纹关闭";
pub const COPY_RIPPLE_MODE_SINGLE: &str = "当前音轨波纹";
pub const COPY_RIPPLE_MODE_ALL: &str = "全部音轨波纹";
pub const COPY_BTN_RIPPLE_INSERT: &str = "插入两小节空白";
pub const COPY_BTN_RIPPLE_DELETE: &str = "波纹删除选区";
pub const COPY_BTN_TRACK_LOCK: &str = "锁定保护";
pub const COPY_BTN_TRACK_UNLOCK: &str = "解除锁定";

pub const COPY_CROSSFADE_TITLE: &str = "智能交叉淡化";
pub const COPY_CROSSFADE_SUBTITLE: &str = "重叠片段自动等功率过渡，消除直流阶跃与咔哒声";
pub const COPY_CURVE_EQUAL_POWER: &str = "等功率平滑";
pub const COPY_CURVE_LINEAR: &str = "线性过渡";
pub const COPY_CURVE_S_CURVE: &str = "柔和缓入缓出";
pub const COPY_BTN_APPLY_AUTO_FADE: &str = "重算交叉淡化";
pub const COPY_BTN_MICRO_FADE: &str = "一键防咔哒微淡化";
pub const COPY_BTN_BIAS_LEFT: &str = "中心左移";
pub const COPY_BTN_BIAS_CENTER: &str = "对称居中";
pub const COPY_BTN_BIAS_RIGHT: &str = "中心右移";
pub const COPY_CROSSFADE_CLICK_FREE: &str = "无咔哒连续性已通过";

pub const COPY_CHAIN_TITLE: &str = "编曲链非破坏性编排";
pub const COPY_CHAIN_SUBTITLE: &str = "自由排序与设置重复次数，确认后一键展平至线性时间轴";
pub const COPY_BTN_FLATTEN_CHAIN: &str = "展平至时间轴";
pub const COPY_BTN_MOVE_UP: &str = "前移";
pub const COPY_BTN_MOVE_DOWN: &str = "后移";
pub const COPY_BTN_REPEAT_INC: &str = "加一次";
pub const COPY_BTN_REPEAT_DEC: &str = "减一次";
pub const COPY_BTN_CHAIN_MUTE: &str = "跳过";
pub const COPY_BTN_CHAIN_UNMUTE: &str = "恢复";
pub const COPY_CHAIN_EMPTY: &str = "当前编曲链为空，请先添加段落";

pub const COPY_BTN_UNDO: &str = "单步撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_BTN_THEME_DARK: &str = "深色主题";
pub const COPY_BTN_THEME_LIGHT: &str = "浅色主题";

pub const COPY_STATUS_READY: &str = "编排工作台已就绪";
pub const COPY_STATUS_RIPPLE_DONE: &str = "已完成波纹联动并写入撤销历史";
pub const COPY_STATUS_AUTO_FADE_DONE: &str = "已完成片段重叠交叉淡化重算";
pub const COPY_STATUS_MICRO_FADE_DONE: &str = "已为相邻拼接点补齐防咔哒微淡化";
pub const COPY_STATUS_FLATTEN_DONE: &str = "编曲链已展平写入线性时间轴";
pub const COPY_STATUS_UNDO_DONE: &str = "已单步无损还原至上一步状态";
pub const COPY_STATUS_REDO_DONE: &str = "已重新应用编排操作";

pub const COPY_ACC_ROOT: &str = "时间轴编排工作台主面板";
pub const COPY_ACC_RIPPLE_CANVAS: &str = "时间轴波纹影响范围预览画布";
pub const COPY_ACC_CROSSFADE_CANVAS: &str = "智能交叉淡化曲线与手柄画布";
pub const COPY_ACC_CHAIN_CANVAS: &str = "编曲段落链播放序列画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_TAB_RIPPLE,
    COPY_TAB_CROSSFADE,
    COPY_TAB_CHAIN,
    COPY_RIPPLE_TITLE,
    COPY_RIPPLE_SUBTITLE,
    COPY_RIPPLE_MODE_OFF,
    COPY_RIPPLE_MODE_SINGLE,
    COPY_RIPPLE_MODE_ALL,
    COPY_BTN_RIPPLE_INSERT,
    COPY_BTN_RIPPLE_DELETE,
    COPY_BTN_TRACK_LOCK,
    COPY_BTN_TRACK_UNLOCK,
    COPY_CROSSFADE_TITLE,
    COPY_CROSSFADE_SUBTITLE,
    COPY_CURVE_EQUAL_POWER,
    COPY_CURVE_LINEAR,
    COPY_CURVE_S_CURVE,
    COPY_BTN_APPLY_AUTO_FADE,
    COPY_BTN_MICRO_FADE,
    COPY_BTN_BIAS_LEFT,
    COPY_BTN_BIAS_CENTER,
    COPY_BTN_BIAS_RIGHT,
    COPY_CROSSFADE_CLICK_FREE,
    COPY_CHAIN_TITLE,
    COPY_CHAIN_SUBTITLE,
    COPY_BTN_FLATTEN_CHAIN,
    COPY_BTN_MOVE_UP,
    COPY_BTN_MOVE_DOWN,
    COPY_BTN_REPEAT_INC,
    COPY_BTN_REPEAT_DEC,
    COPY_BTN_CHAIN_MUTE,
    COPY_BTN_CHAIN_UNMUTE,
    COPY_CHAIN_EMPTY,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_BTN_THEME_DARK,
    COPY_BTN_THEME_LIGHT,
    COPY_STATUS_READY,
    COPY_STATUS_RIPPLE_DONE,
    COPY_STATUS_AUTO_FADE_DONE,
    COPY_STATUS_MICRO_FADE_DONE,
    COPY_STATUS_FLATTEN_DONE,
    COPY_STATUS_UNDO_DONE,
    COPY_STATUS_REDO_DONE,
    COPY_ACC_ROOT,
    COPY_ACC_RIPPLE_CANVAS,
    COPY_ACC_CROSSFADE_CANVAS,
    COPY_ACC_CHAIN_CANVAS,
];

pub const fn ripple_mode_label(mode: RippleEditMode) -> &'static str {
    match mode {
        RippleEditMode::Off => COPY_RIPPLE_MODE_OFF,
        RippleEditMode::SingleTrack => COPY_RIPPLE_MODE_SINGLE,
        RippleEditMode::AllTracks => COPY_RIPPLE_MODE_ALL,
    }
}

pub const fn crossfade_curve_label(curve: CrossfadeCurveKind) -> &'static str {
    match curve {
        CrossfadeCurveKind::EqualPower => COPY_CURVE_EQUAL_POWER,
        CrossfadeCurveKind::Linear => COPY_CURVE_LINEAR,
        CrossfadeCurveKind::SCurve => COPY_CURVE_S_CURVE,
    }
}

pub const fn section_kind_label(kind: ArrangerSectionKind) -> &'static str {
    match kind {
        ArrangerSectionKind::Intro => "前奏",
        ArrangerSectionKind::Verse => "主歌",
        ArrangerSectionKind::PreChorus => "导歌",
        ArrangerSectionKind::Chorus => "副歌",
        ArrangerSectionKind::Bridge => "桥段",
        ArrangerSectionKind::Outro => "尾奏",
        ArrangerSectionKind::Custom => "自定义段落",
    }
}

pub fn format_ripple_summary(preview: &RippleImpactPreview) -> String {
    format!(
        "联动 {} 轨 · 片段 {} · 自动化点 {} · 段落 {} · 锁定跳过 {} 轨",
        preview.affected_track_ids.len(),
        preview.affected_midi_clips + preview.affected_audio_clips,
        preview.affected_automation_points,
        preview.affected_arranger_sections,
        preview.skipped_locked_tracks.len(),
    )
}

pub fn format_crossfade_summary(
    zone_count: usize,
    curve: CrossfadeCurveKind,
    center_bias: f64,
) -> String {
    let bias_text = if center_bias.abs() < 0.05 {
        "对称居中".to_string()
    } else if center_bias < 0.0 {
        format!("偏左 {:.0}%", center_bias.abs() * 100.0)
    } else {
        format!("偏右 {:.0}%", center_bias * 100.0)
    };
    format!(
        "检测到 {} 处重叠过渡 · 曲线：{} · {}",
        zone_count,
        crossfade_curve_label(curve),
        bias_text
    )
}

pub fn format_chain_summary(
    step_count: usize,
    total_bars: u64,
    last_report: Option<&ArrangerFlattenReport>,
) -> String {
    if let Some(report) = last_report {
        format!(
            "已展平 {} 段 · 总计 {} 小节 · 写入片段 {} · 速度点 {}",
            report.sections_written,
            total_bars,
            report.midi_clips_written + report.audio_clips_written,
            report.tempo_points_written,
        )
    } else {
        format!(
            "编排序列共 {} 个播放段 · 预计总长 {} 小节",
            step_count, total_bars
        )
    }
}
