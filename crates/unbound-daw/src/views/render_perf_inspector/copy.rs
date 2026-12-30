pub const COPY_PANEL_TITLE: &str = "画面渲染诊断与画质控制";
pub const COPY_PANEL_SUBTITLE: &str = "实时监测编曲视口流畅度与清晰度，按需切换渲染偏好";

pub const COPY_QUALITY_SECTION: &str = "画质偏好";
pub const COPY_QUALITY_AUTO: &str = "自动平衡";
pub const COPY_QUALITY_HIGH: &str = "高清优先";
pub const COPY_QUALITY_SMOOTH: &str = "流畅优先";

pub const COPY_QUALITY_AUTO_DESC: &str = "兼顾清晰细节与高帧率，在复杂工程中自动保持顺滑操作";
pub const COPY_QUALITY_HIGH_DESC: &str = "优先保留精细波形与音符轮廓，适合精细编曲与混音微调";
pub const COPY_QUALITY_SMOOTH_DESC: &str = "优先保障播放与缩放响应速度，适合超大规模多轨工程";

pub const COPY_MODE_FULL: &str = "全细节画质";
pub const COPY_MODE_BALANCED: &str = "均衡画质";
pub const COPY_MODE_SMOOTH: &str = "流畅优先模式";
pub const COPY_MODE_INTERACTIVE: &str = "交互保护模式";

pub const COPY_HEALTH_SMOOTH: &str = "运行流畅";
pub const COPY_HEALTH_STEADY: &str = "运行稳定";
pub const COPY_HEALTH_BUSY: &str = "负载较高";

pub const COPY_METRIC_FLUENCY: &str = "流畅度";
pub const COPY_METRIC_DRAW_COST: &str = "画面绘制开销";
pub const COPY_METRIC_REUSE_RATE: &str = "画面复用率";
pub const COPY_METRIC_SCALE: &str = "显示缩放倍率";
pub const COPY_METRIC_RENDER_MODE: &str = "当前渲染模式";

pub const COPY_UNIT_FPS: &str = "帧/秒";
pub const COPY_UNIT_MS: &str = "毫秒";

pub const COPY_ACTION_COLLAPSE: &str = "收起详情";
pub const COPY_ACTION_EXPAND: &str = "展开详情";
pub const COPY_ACTION_RUN_STRESS: &str = "运行压力体检";
pub const COPY_ACTION_RESET: &str = "重置统计";

pub const COPY_SCALE_PREVIEW_LABEL: &str = "高清缩放校验";
pub const COPY_CHART_FRAME_TREND_TITLE: &str = "近期画面绘制耗时走势";
pub const COPY_CHART_FRAME_TARGET_120: &str = "高刷参考线";
pub const COPY_CHART_FRAME_TARGET_60: &str = "流畅参考线";
pub const COPY_CHART_LOAD_DIST_TITLE: &str = "大型工程画面负载分布";
pub const COPY_CHART_STRESS_PASS: &str = "多轨万音符压力校验已通过";
pub const COPY_CHART_STRESS_READY: &str = "点击运行多轨压力体检以刷新实测结果";

pub const COPY_LAYER_TIMELINE: &str = "时间轴与波形";
pub const COPY_LAYER_PIANO_ROLL: &str = "钢琴卷帘音符";
pub const COPY_LAYER_AUTOMATION: &str = "自动化包络线";
pub const COPY_LAYER_METERS: &str = "电平与频谱表";
pub const COPY_LAYER_DYNAMIC: &str = "播放头与选区";

pub const COPY_STRESS_SUMMARY_TITLE: &str = "高负载工程稳定性体检";
pub const COPY_STRESS_PIXEL_ALIGN_OK: &str = "五档高清像素对齐无偏移";
pub const COPY_STRESS_CACHE_SPEEDUP_PREFIX: &str = "稳态播放加速";
pub const COPY_STRESS_PRIMITIVE_OK: &str = "单帧绘制元素受控";

pub const COPY_STATUS_DEFAULT: &str = "当前视口渲染平稳，可直接进行多轨编曲与实时监听";
pub const COPY_STATUS_QUALITY_UPDATED: &str = "已更新画面渲染偏好，当前视口即时生效";
pub const COPY_STATUS_STRESS_COMPLETED: &str = "已完成六十四轨与一万音符无头压力体检，全部指标达标";
pub const COPY_STATUS_RESET_DONE: &str = "已重置近期帧耗时与复用统计";
pub const COPY_STATUS_COLLAPSED: &str = "已切换为紧凑摘要视图，核心流畅度指标保持可见";
pub const COPY_STATUS_EXPANDED: &str = "已展开完整诊断走势与负载分布详情";

pub const COPY_ACC_ROOT: &str = "画面渲染性能诊断面板";
pub const COPY_ACC_TREND_CANVAS: &str = "近期画面绘制耗时走势与大型工程负载分布图表";
pub const COPY_ACC_SUMMARY_ROW: &str = "核心流畅度与画质指标摘要区";

pub const UI_COPY_CATALOG: [&str; 44] = [
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_QUALITY_SECTION,
    COPY_QUALITY_AUTO,
    COPY_QUALITY_HIGH,
    COPY_QUALITY_SMOOTH,
    COPY_QUALITY_AUTO_DESC,
    COPY_QUALITY_HIGH_DESC,
    COPY_QUALITY_SMOOTH_DESC,
    COPY_MODE_FULL,
    COPY_MODE_BALANCED,
    COPY_MODE_SMOOTH,
    COPY_MODE_INTERACTIVE,
    COPY_HEALTH_SMOOTH,
    COPY_HEALTH_STEADY,
    COPY_HEALTH_BUSY,
    COPY_METRIC_FLUENCY,
    COPY_METRIC_DRAW_COST,
    COPY_METRIC_REUSE_RATE,
    COPY_METRIC_SCALE,
    COPY_METRIC_RENDER_MODE,
    COPY_UNIT_FPS,
    COPY_UNIT_MS,
    COPY_ACTION_COLLAPSE,
    COPY_ACTION_EXPAND,
    COPY_ACTION_RUN_STRESS,
    COPY_ACTION_RESET,
    COPY_SCALE_PREVIEW_LABEL,
    COPY_CHART_FRAME_TREND_TITLE,
    COPY_CHART_FRAME_TARGET_120,
    COPY_CHART_FRAME_TARGET_60,
    COPY_CHART_LOAD_DIST_TITLE,
    COPY_CHART_STRESS_PASS,
    COPY_CHART_STRESS_READY,
    COPY_LAYER_TIMELINE,
    COPY_LAYER_PIANO_ROLL,
    COPY_LAYER_AUTOMATION,
    COPY_LAYER_METERS,
    COPY_LAYER_DYNAMIC,
    COPY_STRESS_SUMMARY_TITLE,
    COPY_STRESS_PIXEL_ALIGN_OK,
    COPY_STRESS_CACHE_SPEEDUP_PREFIX,
    COPY_STRESS_PRIMITIVE_OK,
    COPY_STATUS_DEFAULT,
];
