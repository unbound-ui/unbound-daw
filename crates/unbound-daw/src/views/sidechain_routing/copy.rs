pub const COPY_WORKBENCH_TITLE: &str = "侧链路由与并行总线工作台";
pub const COPY_WORKBENCH_SUBTITLE: &str = "轨间侧链键控路由、实时闪避示波与一键并行总线编排";

pub const COPY_SELECTOR_SECTION_TITLE: &str = "侧链源选择与键控配置";
pub const COPY_LABEL_SOURCE_NODE: &str = "侧链键控源";
pub const COPY_LABEL_TARGET_NODE: &str = "受控目标轨";
pub const COPY_LABEL_TAP_POINT: &str = "拾取点";
pub const COPY_LABEL_SOURCE_GAIN: &str = "键控增益";
pub const COPY_LABEL_FILTER_MODE: &str = "侧链滤波";
pub const COPY_LABEL_FILTER_CUTOFF: &str = "截止频率";
pub const COPY_LABEL_FILTER_Q: &str = "滤波带宽";
pub const COPY_BTN_ADD_ROUTE: &str = "建立侧链路由";
pub const COPY_BTN_REMOVE_ROUTE: &str = "移除路由";
pub const COPY_BTN_KEY_LISTEN_ON: &str = "侧链监听：开启";
pub const COPY_BTN_KEY_LISTEN_OFF: &str = "侧链监听：关闭";
pub const COPY_BTN_ROUTE_ENABLED: &str = "已启用";
pub const COPY_BTN_ROUTE_BYPASSED: &str = "已旁通";

pub const COPY_SCOPE_SECTION_TITLE: &str = "侧链滤波曲线与实时闪避示波";
pub const COPY_FILTER_CURVE_TITLE: &str = "侧链键控频响曲线";
pub const COPY_DUCKING_SCOPE_TITLE: &str = "实时增益衰减波形";
pub const COPY_LABEL_INSTANT_GR: &str = "瞬时衰减";
pub const COPY_LABEL_PEAK_GR: &str = "峰值衰减";
pub const COPY_BTN_RESET_PEAK: &str = "复位峰值";
pub const COPY_LABEL_PHASE_CHECK: &str = "并行相位校验";

pub const COPY_WIZARD_SECTION_TITLE: &str = "并行总线一键编排";
pub const COPY_WIZARD_SUBTITLE: &str = "自动配置干湿分流路由与独奏保护";
pub const COPY_LABEL_SOLO_SAFE_ON: &str = "独奏保护：开启";
pub const COPY_LABEL_SOLO_SAFE_OFF: &str = "独奏保护：关闭";
pub const COPY_LABEL_PHASE_INVERT_ON: &str = "反相校正：开启";
pub const COPY_LABEL_PHASE_INVERT_OFF: &str = "反相校正：关闭";
pub const COPY_LABEL_DRY_WET: &str = "干湿混合比";
pub const COPY_LABEL_AUDIBLE: &str = "发声中";
pub const COPY_LABEL_SILENT: &str = "已静音";

pub const COPY_MATRIX_SECTION_TITLE: &str = "轨道 × 总线网格路由矩阵";
pub const COPY_MATRIX_CELL_ACTIVE: &str = "已连";
pub const COPY_MATRIX_CELL_INACTIVE: &str = "未连";
pub const COPY_MATRIX_CELL_SELF: &str = "同源";

pub const COPY_STATUS_READY: &str = "侧链与并行总线路由已就绪";
pub const COPY_STATUS_ROUTE_ADDED: &str = "已建立侧链键控路由";
pub const COPY_STATUS_ROUTE_REMOVED: &str = "已移除侧链路由";
pub const COPY_STATUS_PARALLEL_CREATED: &str = "已一键创建并行总线并启用独奏保护";
pub const COPY_STATUS_PEAK_RESET: &str = "已复位峰值衰减保持";

pub const COPY_ACC_WORKBENCH_ROOT: &str = "侧链路由与并行总线工作台主面板";
pub const COPY_ACC_FILTER_CANVAS: &str = "侧链键控滤波频响曲线画布";
pub const COPY_ACC_DUCKING_CANVAS: &str = "实时侧链闪避增益衰减示波画布";
pub const COPY_ACC_MATRIX_REGION: &str = "轨道与总线侧链路由矩阵区域";
pub const COPY_ACC_WIZARD_REGION: &str = "并行总线一键编排模板区域";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WORKBENCH_TITLE,
    COPY_WORKBENCH_SUBTITLE,
    COPY_SELECTOR_SECTION_TITLE,
    COPY_LABEL_SOURCE_NODE,
    COPY_LABEL_TARGET_NODE,
    COPY_LABEL_TAP_POINT,
    COPY_LABEL_SOURCE_GAIN,
    COPY_LABEL_FILTER_MODE,
    COPY_LABEL_FILTER_CUTOFF,
    COPY_LABEL_FILTER_Q,
    COPY_BTN_ADD_ROUTE,
    COPY_BTN_REMOVE_ROUTE,
    COPY_BTN_KEY_LISTEN_ON,
    COPY_BTN_KEY_LISTEN_OFF,
    COPY_BTN_ROUTE_ENABLED,
    COPY_BTN_ROUTE_BYPASSED,
    COPY_SCOPE_SECTION_TITLE,
    COPY_FILTER_CURVE_TITLE,
    COPY_DUCKING_SCOPE_TITLE,
    COPY_LABEL_INSTANT_GR,
    COPY_LABEL_PEAK_GR,
    COPY_BTN_RESET_PEAK,
    COPY_LABEL_PHASE_CHECK,
    COPY_WIZARD_SECTION_TITLE,
    COPY_WIZARD_SUBTITLE,
    COPY_LABEL_SOLO_SAFE_ON,
    COPY_LABEL_SOLO_SAFE_OFF,
    COPY_LABEL_PHASE_INVERT_ON,
    COPY_LABEL_PHASE_INVERT_OFF,
    COPY_LABEL_DRY_WET,
    COPY_LABEL_AUDIBLE,
    COPY_LABEL_SILENT,
    COPY_MATRIX_SECTION_TITLE,
    COPY_MATRIX_CELL_ACTIVE,
    COPY_MATRIX_CELL_INACTIVE,
    COPY_MATRIX_CELL_SELF,
    COPY_STATUS_READY,
    COPY_STATUS_ROUTE_ADDED,
    COPY_STATUS_ROUTE_REMOVED,
    COPY_STATUS_PARALLEL_CREATED,
    COPY_STATUS_PEAK_RESET,
    COPY_ACC_WORKBENCH_ROOT,
    COPY_ACC_FILTER_CANVAS,
    COPY_ACC_DUCKING_CANVAS,
    COPY_ACC_MATRIX_REGION,
    COPY_ACC_WIZARD_REGION,
];
