use super::state::{
    FollowConstraintMode, GrooveGridDisplayMode, MpeCurveMode, MpeLaneKind, QuantizeGridKind,
};

pub const COPY_VIEW_TITLE: &str = "律动量化与和弦轨跟随编辑";
pub const COPY_VIEW_SUBTITLE: &str =
    "统一时间基准与非破坏律动偏移、动态和弦音阶约束及三泳道表情曲线预览";
pub const COPY_BADGE_PPQ: &str = "基准 960";
pub const COPY_THEME_DARK: &str = "暗色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖色模拟";
pub const COPY_THEME_HC: &str = "高对比度";
pub const COPY_SECTION_CHORD_TRACK: &str = "和弦轨";
pub const COPY_SECTION_PIANO_ROLL: &str = "钢琴卷帘与律动幽灵网格";
pub const COPY_SECTION_MPE_LANES: &str = "表情曲线泳道";
pub const COPY_SECTION_EMPTY_CHORDS: &str = "当前视口无和弦段落";
pub const COPY_KPI_GRID: &str = "量化网格";
pub const COPY_KPI_SWING: &str = "摇摆度";
pub const COPY_KPI_STRENGTH: &str = "律动强度";
pub const COPY_KPI_DISPLAY: &str = "网格显隐";
pub const COPY_KPI_FOLLOW: &str = "约束模式";
pub const COPY_KPI_FOLD: &str = "音阶折叠";
pub const COPY_KPI_FOLD_ON: &str = "已折叠";
pub const COPY_KPI_FOLD_OFF: &str = "全音域";
pub const COPY_DISPLAY_RAW: &str = "原始网格";
pub const COPY_DISPLAY_GROOVE: &str = "律动网格";
pub const COPY_DISPLAY_DUAL: &str = "双显";
pub const COPY_FOLLOW_OFF: &str = "关闭";
pub const COPY_FOLLOW_HIGHLIGHT: &str = "仅高亮";
pub const COPY_FOLLOW_SNAP: &str = "吸附音阶";
pub const COPY_FOLLOW_CHORD: &str = "跟随和弦音";
pub const COPY_LANE_PITCH_BEND: &str = "单音弯音";
pub const COPY_LANE_SLIDE: &str = "纵向滑移";
pub const COPY_LANE_PRESSURE: &str = "单音触后";
pub const COPY_CURVE_LINEAR: &str = "线性";
pub const COPY_CURVE_EXP: &str = "指数";
pub const COPY_CURVE_SCURVE: &str = "平滑过渡";
pub const COPY_CURVE_STEP: &str = "阶跃";
pub const COPY_GRID_QUARTER: &str = "四分";
pub const COPY_GRID_QUARTER_T: &str = "四分三连音";
pub const COPY_GRID_EIGHTH: &str = "八分";
pub const COPY_GRID_EIGHTH_T: &str = "八分三连音";
pub const COPY_GRID_SIXTEENTH: &str = "十六分";
pub const COPY_GRID_SIXTEENTH_T: &str = "十六分三连音";
pub const COPY_GRID_THIRTY_SECOND: &str = "三十二分";
pub const COPY_GRID_THIRTY_SECOND_T: &str = "三十二分三连音";
pub const COPY_GRID_SIXTY_FOURTH: &str = "六十四分";
pub const COPY_GRID_SIXTY_FOURTH_T: &str = "六十四分三连音";
pub const COPY_PRESET_STRAIGHT: &str = "直拍";
pub const COPY_PRESET_SWING_16: &str = "经典十六分摇摆";
pub const COPY_PRESET_MPC_57: &str = "复古采样机摇摆";
pub const COPY_PRESET_LAID_BACK: &str = "松弛后拍";
pub const COPY_PRESET_TRIPLET: &str = "三连音律动";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算达标";
pub const COPY_FOOTER_BUDGET_CLAMPED: &str = "图元已限流裁剪";
pub const COPY_FOOTER_SEED_LABEL: &str = "确定性种子";
pub const COPY_FOOTER_UNIT_SEMITONE: &str = "半音";
pub const COPY_ERR_UNSUPPORTED_PPQ: &str = "不支持的历史时间基准精度";
pub const COPY_ERR_OFFSET_RANGE: &str = "律动偏移超出允许范围";
pub const COPY_ERR_INVALID_SEGMENT: &str = "和弦段落起止时间无效";
pub const COPY_ERR_BUDGET_EXCEEDED: &str = "单帧图元数量超出上限";
pub const COPY_ACC_ROOT: &str = "律动量化与和弦轨跟随编辑视图";
pub const COPY_ACC_CHORD_BAR: &str = "顶栏和弦轨段落条";
pub const COPY_ACC_GRID: &str = "钢琴卷帘与律动幽灵网格区域";
pub const COPY_ACC_MPE: &str = "三泳道表情曲线编辑预览区";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_BADGE_PPQ,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_THEME_WARM,
    COPY_THEME_HC,
    COPY_SECTION_CHORD_TRACK,
    COPY_SECTION_PIANO_ROLL,
    COPY_SECTION_MPE_LANES,
    COPY_SECTION_EMPTY_CHORDS,
    COPY_KPI_GRID,
    COPY_KPI_SWING,
    COPY_KPI_STRENGTH,
    COPY_KPI_DISPLAY,
    COPY_KPI_FOLLOW,
    COPY_KPI_FOLD,
    COPY_KPI_FOLD_ON,
    COPY_KPI_FOLD_OFF,
    COPY_DISPLAY_RAW,
    COPY_DISPLAY_GROOVE,
    COPY_DISPLAY_DUAL,
    COPY_FOLLOW_OFF,
    COPY_FOLLOW_HIGHLIGHT,
    COPY_FOLLOW_SNAP,
    COPY_FOLLOW_CHORD,
    COPY_LANE_PITCH_BEND,
    COPY_LANE_SLIDE,
    COPY_LANE_PRESSURE,
    COPY_CURVE_LINEAR,
    COPY_CURVE_EXP,
    COPY_CURVE_SCURVE,
    COPY_CURVE_STEP,
    COPY_GRID_QUARTER,
    COPY_GRID_QUARTER_T,
    COPY_GRID_EIGHTH,
    COPY_GRID_EIGHTH_T,
    COPY_GRID_SIXTEENTH,
    COPY_GRID_SIXTEENTH_T,
    COPY_GRID_THIRTY_SECOND,
    COPY_GRID_THIRTY_SECOND_T,
    COPY_GRID_SIXTY_FOURTH,
    COPY_GRID_SIXTY_FOURTH_T,
    COPY_PRESET_STRAIGHT,
    COPY_PRESET_SWING_16,
    COPY_PRESET_MPC_57,
    COPY_PRESET_LAID_BACK,
    COPY_PRESET_TRIPLET,
    COPY_FOOTER_BUDGET_OK,
    COPY_FOOTER_BUDGET_CLAMPED,
    COPY_FOOTER_SEED_LABEL,
    COPY_FOOTER_UNIT_SEMITONE,
    COPY_ERR_UNSUPPORTED_PPQ,
    COPY_ERR_OFFSET_RANGE,
    COPY_ERR_INVALID_SEGMENT,
    COPY_ERR_BUDGET_EXCEEDED,
    COPY_ACC_ROOT,
    COPY_ACC_CHORD_BAR,
    COPY_ACC_GRID,
    COPY_ACC_MPE,
];

#[must_use]
pub const fn display_mode_label(mode: GrooveGridDisplayMode) -> &'static str {
    match mode {
        GrooveGridDisplayMode::RawOnly => COPY_DISPLAY_RAW,
        GrooveGridDisplayMode::GrooveOnly => COPY_DISPLAY_GROOVE,
        GrooveGridDisplayMode::DualOverlay => COPY_DISPLAY_DUAL,
    }
}

#[must_use]
pub const fn follow_mode_label(mode: FollowConstraintMode) -> &'static str {
    match mode {
        FollowConstraintMode::Off => COPY_FOLLOW_OFF,
        FollowConstraintMode::HighlightOnly => COPY_FOLLOW_HIGHLIGHT,
        FollowConstraintMode::SnapToScale => COPY_FOLLOW_SNAP,
        FollowConstraintMode::ChordToneFollow => COPY_FOLLOW_CHORD,
    }
}

#[must_use]
pub const fn lane_kind_label(kind: MpeLaneKind) -> &'static str {
    match kind {
        MpeLaneKind::PitchBend => COPY_LANE_PITCH_BEND,
        MpeLaneKind::Slide => COPY_LANE_SLIDE,
        MpeLaneKind::Pressure => COPY_LANE_PRESSURE,
    }
}

#[must_use]
pub const fn curve_mode_label(mode: MpeCurveMode) -> &'static str {
    match mode {
        MpeCurveMode::Linear => COPY_CURVE_LINEAR,
        MpeCurveMode::Exponential => COPY_CURVE_EXP,
        MpeCurveMode::SCurve => COPY_CURVE_SCURVE,
        MpeCurveMode::Step => COPY_CURVE_STEP,
    }
}

#[must_use]
pub const fn quantize_grid_label(grid: QuantizeGridKind) -> &'static str {
    match grid {
        QuantizeGridKind::Quarter => COPY_GRID_QUARTER,
        QuantizeGridKind::QuarterTriplet => COPY_GRID_QUARTER_T,
        QuantizeGridKind::Eighth => COPY_GRID_EIGHTH,
        QuantizeGridKind::EighthTriplet => COPY_GRID_EIGHTH_T,
        QuantizeGridKind::Sixteenth => COPY_GRID_SIXTEENTH,
        QuantizeGridKind::SixteenthTriplet => COPY_GRID_SIXTEENTH_T,
        QuantizeGridKind::ThirtySecond => COPY_GRID_THIRTY_SECOND,
        QuantizeGridKind::ThirtySecondTriplet => COPY_GRID_THIRTY_SECOND_T,
        QuantizeGridKind::SixtyFourth => COPY_GRID_SIXTY_FOURTH,
        QuantizeGridKind::SixtyFourthTriplet => COPY_GRID_SIXTY_FOURTH_T,
    }
}
