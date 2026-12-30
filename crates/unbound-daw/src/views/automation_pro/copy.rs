pub const COPY_WORKBENCH_TITLE: &str = "高级自动化工作台";
pub const COPY_WORKBENCH_SUBTITLE: &str = "自由绘制曲线、节拍波形印刻与区间几何变换";

pub const COPY_TOOL_SELECT: &str = "选择";
pub const COPY_TOOL_PENCIL: &str = "铅笔手绘";
pub const COPY_TOOL_BEZIER: &str = "贝塞尔曲线";
pub const COPY_TOOL_S_CURVE: &str = "平滑过渡";
pub const COPY_TOOL_WAVE_STAMP: &str = "波形印刻";
pub const COPY_TOOL_RANGE_TRANSFORM: &str = "区间变换";

pub const COPY_WAVE_SINE: &str = "正弦波";
pub const COPY_WAVE_TRIANGLE: &str = "三角波";
pub const COPY_WAVE_SAW_UP: &str = "上升锯齿";
pub const COPY_WAVE_SAW_DOWN: &str = "下降锯齿";
pub const COPY_WAVE_SQUARE: &str = "方波";
pub const COPY_WAVE_SIDECHAIN_PUMP: &str = "侧链抽吸";

pub const COPY_DIV_WHOLE: &str = "全音符 1/1";
pub const COPY_DIV_HALF: &str = "二分 1/2";
pub const COPY_DIV_QUARTER: &str = "四分 1/4";
pub const COPY_DIV_EIGHTH: &str = "八分 1/8";
pub const COPY_DIV_SIXTEENTH: &str = "十六分 1/16";
pub const COPY_DIV_THIRTY_SECOND: &str = "三十二分 1/32";

pub const COPY_RHYTHM_STRAIGHT: &str = "常规";
pub const COPY_RHYTHM_TRIPLET: &str = "三连音";
pub const COPY_RHYTHM_DOTTED: &str = "附点";

pub const COPY_TRANSFORM_TRIM_UP: &str = "整体上移";
pub const COPY_TRANSFORM_TRIM_DOWN: &str = "整体下移";
pub const COPY_TRANSFORM_SCALE_UP: &str = "垂直放大";
pub const COPY_TRANSFORM_SCALE_DOWN: &str = "垂直压缩";
pub const COPY_TRANSFORM_TILT_UP: &str = "尾部上扬";
pub const COPY_TRANSFORM_TILT_DOWN: &str = "尾部下倾";
pub const COPY_TRANSFORM_STRETCH: &str = "时间拉伸";
pub const COPY_TRANSFORM_COMPRESS: &str = "时间压缩";
pub const COPY_TRANSFORM_FLIP: &str = "上下翻转";
pub const COPY_TRANSFORM_PRUNE: &str = "清除冗余点";

pub const COPY_BTN_STAMP_APPLY: &str = "印刻至选区";
pub const COPY_BTN_COMMIT_PREVIEW: &str = "应用变换";
pub const COPY_BTN_CANCEL_PREVIEW: &str = "取消预览";
pub const COPY_BTN_FOLLOW_CLIP_ON: &str = "跟随片段：开启";
pub const COPY_BTN_FOLLOW_CLIP_OFF: &str = "跟随片段：关闭";
pub const COPY_BTN_STACK_EXPAND: &str = "展开子轨叠层";
pub const COPY_BTN_STACK_COLLAPSE: &str = "收起子轨叠层";
pub const COPY_BTN_TOLERANCE_DOWN: &str = "抽稀更细";
pub const COPY_BTN_TOLERANCE_UP: &str = "抽稀更简";
pub const COPY_BTN_DEPTH_DOWN: &str = "深度减弱";
pub const COPY_BTN_DEPTH_UP: &str = "深度增强";
pub const COPY_BTN_RESET_DEPTH: &str = "复位深度";
pub const COPY_BTN_RESET_TOLERANCE: &str = "复位容差";
pub const COPY_HINT_DOUBLE_CLICK_RESET: &str = "双击复位 · 按住 Shift 10× 精调";

pub const COPY_SECTION_TOOLS: &str = "绘制与编辑工具";
pub const COPY_SECTION_WAVE_STAMP: &str = "节拍同步波形印刻";
pub const COPY_SECTION_RANGE_TRANSFORM: &str = "区间变换盒";
pub const COPY_SECTION_SUBLANES: &str = "多通道自动化子轨";

pub const COPY_STATUS_READY: &str = "高级自动化工作台已就绪";
pub const COPY_STATUS_STAMP_APPLIED: &str = "已按当前节拍网格印刻波形";
pub const COPY_STATUS_PREVIEW_ACTIVE: &str = "区间变换实时预览中，可应用或取消";
pub const COPY_STATUS_PREVIEW_COMMITTED: &str = "已应用区间变换";
pub const COPY_STATUS_PREVIEW_CANCELLED: &str = "已取消区间变换预览";
pub const COPY_STATUS_STROKE_THINNED: &str = "手绘轨迹已完成智能抽稀";
pub const COPY_STATUS_FOLLOW_ON: &str = "已开启自动化跟随片段移动";
pub const COPY_STATUS_FOLLOW_OFF: &str = "已关闭自动化跟随片段移动";
pub const COPY_STATUS_NO_ACTIVE_LANE: &str = "当前没有可编辑的自动化通道";
pub const COPY_STATUS_INVALID_PARAM: &str = "参数超出有效范围，请重新调整";
pub const COPY_STATUS_DEPTH_RESET: &str = "已复位波形深度至默认值";
pub const COPY_STATUS_TOLERANCE_RESET: &str = "已复位抽稀容差至默认值";

pub const COPY_ACC_WORKBENCH_ROOT: &str = "高级自动化工作台主面板";
pub const COPY_ACC_TOOLBAR: &str = "自动化工具栏";
pub const COPY_ACC_CANVAS: &str = "多通道自动化曲线画布";
pub const COPY_ACC_SUBLANE_LIST: &str = "自动化子轨叠层列表";
pub const COPY_ACC_TRANSFORM_BAR: &str = "区间变换操作栏";
pub const COPY_ACC_STAMP_BAR: &str = "节拍波形印刻配置栏";

pub const COPY_DEFAULT_LANE_CUTOFF: &str = "滤波器截止频率";
pub const COPY_DEFAULT_LANE_VOLUME: &str = "轨道音量";
pub const COPY_DEFAULT_LANE_SEND: &str = "混响发送量";

pub fn format_tolerance_badge(tolerance_percent: f64) -> String {
    format!("抽稀容差 {:.1}%", tolerance_percent)
}

pub fn format_depth_badge(depth_percent: f64) -> String {
    format!("波形深度 {:.0}%", depth_percent)
}

pub fn format_thinning_badge(
    original: usize,
    simplified: usize,
    compression_percent: f64,
) -> String {
    format!("点数 {original}→{simplified}（压缩 {compression_percent:.0}%）")
}

pub fn format_sublane_label(name: &str, point_count: usize, visible: bool) -> String {
    let state = if visible { "显示" } else { "隐藏" };
    format!("{name} · {point_count}点 · {state}")
}

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WORKBENCH_TITLE,
    COPY_WORKBENCH_SUBTITLE,
    COPY_TOOL_SELECT,
    COPY_TOOL_PENCIL,
    COPY_TOOL_BEZIER,
    COPY_TOOL_S_CURVE,
    COPY_TOOL_WAVE_STAMP,
    COPY_TOOL_RANGE_TRANSFORM,
    COPY_WAVE_SINE,
    COPY_WAVE_TRIANGLE,
    COPY_WAVE_SAW_UP,
    COPY_WAVE_SAW_DOWN,
    COPY_WAVE_SQUARE,
    COPY_WAVE_SIDECHAIN_PUMP,
    COPY_DIV_WHOLE,
    COPY_DIV_HALF,
    COPY_DIV_QUARTER,
    COPY_DIV_EIGHTH,
    COPY_DIV_SIXTEENTH,
    COPY_DIV_THIRTY_SECOND,
    COPY_RHYTHM_STRAIGHT,
    COPY_RHYTHM_TRIPLET,
    COPY_RHYTHM_DOTTED,
    COPY_TRANSFORM_TRIM_UP,
    COPY_TRANSFORM_TRIM_DOWN,
    COPY_TRANSFORM_SCALE_UP,
    COPY_TRANSFORM_SCALE_DOWN,
    COPY_TRANSFORM_TILT_UP,
    COPY_TRANSFORM_TILT_DOWN,
    COPY_TRANSFORM_STRETCH,
    COPY_TRANSFORM_COMPRESS,
    COPY_TRANSFORM_FLIP,
    COPY_TRANSFORM_PRUNE,
    COPY_BTN_STAMP_APPLY,
    COPY_BTN_COMMIT_PREVIEW,
    COPY_BTN_CANCEL_PREVIEW,
    COPY_BTN_FOLLOW_CLIP_ON,
    COPY_BTN_FOLLOW_CLIP_OFF,
    COPY_BTN_STACK_EXPAND,
    COPY_BTN_STACK_COLLAPSE,
    COPY_BTN_TOLERANCE_DOWN,
    COPY_BTN_TOLERANCE_UP,
    COPY_BTN_DEPTH_DOWN,
    COPY_BTN_DEPTH_UP,
    COPY_BTN_RESET_DEPTH,
    COPY_BTN_RESET_TOLERANCE,
    COPY_HINT_DOUBLE_CLICK_RESET,
    COPY_SECTION_TOOLS,
    COPY_SECTION_WAVE_STAMP,
    COPY_SECTION_RANGE_TRANSFORM,
    COPY_SECTION_SUBLANES,
    COPY_STATUS_READY,
    COPY_STATUS_STAMP_APPLIED,
    COPY_STATUS_PREVIEW_ACTIVE,
    COPY_STATUS_PREVIEW_COMMITTED,
    COPY_STATUS_PREVIEW_CANCELLED,
    COPY_STATUS_STROKE_THINNED,
    COPY_STATUS_FOLLOW_ON,
    COPY_STATUS_FOLLOW_OFF,
    COPY_STATUS_NO_ACTIVE_LANE,
    COPY_STATUS_INVALID_PARAM,
    COPY_STATUS_DEPTH_RESET,
    COPY_STATUS_TOLERANCE_RESET,
    COPY_ACC_WORKBENCH_ROOT,
    COPY_ACC_TOOLBAR,
    COPY_ACC_CANVAS,
    COPY_ACC_SUBLANE_LIST,
    COPY_ACC_TRANSFORM_BAR,
    COPY_ACC_STAMP_BAR,
    COPY_DEFAULT_LANE_CUTOFF,
    COPY_DEFAULT_LANE_VOLUME,
    COPY_DEFAULT_LANE_SEND,
];
