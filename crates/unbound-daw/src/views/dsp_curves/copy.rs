pub const COPY_WORKSPACE_TITLE: &str = "均衡与动态曲线工作区";
pub const COPY_WORKSPACE_SUBTITLE: &str =
    "频谱叠加多段均衡拖拽曲线、压缩器传递特性与实时增益衰减波形";

pub const COPY_EQ_SECTION_TITLE: &str = "多段参数均衡曲线";
pub const COPY_EQ_SPECTRUM_ON: &str = "频谱叠加：开启";
pub const COPY_EQ_SPECTRUM_OFF: &str = "频谱叠加：关闭";
pub const COPY_EQ_BAND_ENABLED: &str = "已启用";
pub const COPY_EQ_BAND_BYPASSED: &str = "已旁通";
pub const COPY_EQ_RESET_GAIN: &str = "归零增益";
pub const COPY_EQ_RESET_ALL: &str = "全部归零";
pub const COPY_EQ_FINE_TUNE_HINT: &str = "按住微调键精密调节，双击控制点复位增益，滚轮调节带宽";
pub const COPY_EQ_LABEL_BAND: &str = "频段";
pub const COPY_EQ_LABEL_TYPE: &str = "滤波类型";
pub const COPY_EQ_LABEL_FREQ: &str = "频率";
pub const COPY_EQ_LABEL_GAIN: &str = "增益";
pub const COPY_EQ_LABEL_Q: &str = "带宽";
pub const COPY_EQ_BAND_KIND_LOW_SHELF: &str = "低频搁架";
pub const COPY_EQ_BAND_KIND_PEAK: &str = "钟形均衡";
pub const COPY_EQ_BAND_KIND_HIGH_SHELF: &str = "高频搁架";
pub const COPY_EQ_BAND_KIND_HIGH_PASS: &str = "高通滤波";
pub const COPY_EQ_BAND_KIND_LOW_PASS: &str = "低通滤波";
pub const COPY_EQ_ACC_CANVAS: &str = "多段均衡频响曲线画布，可拖拽控制点调节频率与增益";
pub const COPY_EQ_ACC_FLOATING_BAR: &str = "当前选中频段参数浮层";

pub const COPY_COMP_SECTION_TITLE: &str = "压缩器传递函数曲线";
pub const COPY_COMP_LABEL_THRESHOLD: &str = "阈值";
pub const COPY_COMP_LABEL_RATIO: &str = "压缩比";
pub const COPY_COMP_LABEL_KNEE: &str = "软拐点";
pub const COPY_COMP_LABEL_MAKEUP: &str = "补偿增益";
pub const COPY_COMP_LABEL_ATTACK: &str = "起音时间";
pub const COPY_COMP_LABEL_RELEASE: &str = "释音时间";
pub const COPY_COMP_LABEL_MIX: &str = "干湿混合";
pub const COPY_COMP_LABEL_INPUT: &str = "输入电平";
pub const COPY_COMP_LABEL_OUTPUT: &str = "输出电平";
pub const COPY_COMP_ACTIVE_COMPRESSING: &str = "压缩触发中";
pub const COPY_COMP_BELOW_THRESHOLD: &str = "未达阈值";
pub const COPY_COMP_RESET_PARAMS: &str = "恢复默认压缩";
pub const COPY_COMP_ACC_CANVAS: &str = "压缩器输入输出传递曲线画布，可拖拽阈值与压缩比控制点";

pub const COPY_GR_SECTION_TITLE: &str = "实时增益衰减历史波形";
pub const COPY_GR_INSTANT_LABEL: &str = "瞬时衰减";
pub const COPY_GR_PEAK_HOLD_LABEL: &str = "峰值保持";
pub const COPY_GR_RESET_PEAK: &str = "复位峰值";
pub const COPY_GR_CLEAR_HISTORY: &str = "清空波形";
pub const COPY_GR_LEGEND_INPUT: &str = "原始输入包络";
pub const COPY_GR_LEGEND_OUTPUT: &str = "压缩输出包络";
pub const COPY_GR_LEGEND_REDUCTION: &str = "增益衰减";
pub const COPY_GR_ENVELOPE_FAST: &str = "瞬态紧致";
pub const COPY_GR_ENVELOPE_BALANCED: &str = "均衡自然";
pub const COPY_GR_ENVELOPE_SMOOTH: &str = "平滑舒缓";
pub const COPY_GR_ACC_CANVAS: &str = "实时增益衰减历史滚动波形画布";

pub const COPY_STATUS_READY: &str = "曲线控制已就绪";
pub const COPY_STATUS_EQ_UPDATED: &str = "已更新均衡频段参数";
pub const COPY_STATUS_EQ_RESET: &str = "已复位频段增益";
pub const COPY_STATUS_COMP_UPDATED: &str = "已更新压缩器参数";
pub const COPY_STATUS_GR_PEAK_RESET: &str = "已复位峰值衰减保持";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WORKSPACE_TITLE,
    COPY_WORKSPACE_SUBTITLE,
    COPY_EQ_SECTION_TITLE,
    COPY_EQ_SPECTRUM_ON,
    COPY_EQ_SPECTRUM_OFF,
    COPY_EQ_BAND_ENABLED,
    COPY_EQ_BAND_BYPASSED,
    COPY_EQ_RESET_GAIN,
    COPY_EQ_RESET_ALL,
    COPY_EQ_FINE_TUNE_HINT,
    COPY_EQ_LABEL_BAND,
    COPY_EQ_LABEL_TYPE,
    COPY_EQ_LABEL_FREQ,
    COPY_EQ_LABEL_GAIN,
    COPY_EQ_LABEL_Q,
    COPY_EQ_BAND_KIND_LOW_SHELF,
    COPY_EQ_BAND_KIND_PEAK,
    COPY_EQ_BAND_KIND_HIGH_SHELF,
    COPY_EQ_BAND_KIND_HIGH_PASS,
    COPY_EQ_BAND_KIND_LOW_PASS,
    COPY_EQ_ACC_CANVAS,
    COPY_EQ_ACC_FLOATING_BAR,
    COPY_COMP_SECTION_TITLE,
    COPY_COMP_LABEL_THRESHOLD,
    COPY_COMP_LABEL_RATIO,
    COPY_COMP_LABEL_KNEE,
    COPY_COMP_LABEL_MAKEUP,
    COPY_COMP_LABEL_ATTACK,
    COPY_COMP_LABEL_RELEASE,
    COPY_COMP_LABEL_MIX,
    COPY_COMP_LABEL_INPUT,
    COPY_COMP_LABEL_OUTPUT,
    COPY_COMP_ACTIVE_COMPRESSING,
    COPY_COMP_BELOW_THRESHOLD,
    COPY_COMP_RESET_PARAMS,
    COPY_COMP_ACC_CANVAS,
    COPY_GR_SECTION_TITLE,
    COPY_GR_INSTANT_LABEL,
    COPY_GR_PEAK_HOLD_LABEL,
    COPY_GR_RESET_PEAK,
    COPY_GR_CLEAR_HISTORY,
    COPY_GR_LEGEND_INPUT,
    COPY_GR_LEGEND_OUTPUT,
    COPY_GR_LEGEND_REDUCTION,
    COPY_GR_ENVELOPE_FAST,
    COPY_GR_ENVELOPE_BALANCED,
    COPY_GR_ENVELOPE_SMOOTH,
    COPY_GR_ACC_CANVAS,
    COPY_STATUS_READY,
    COPY_STATUS_EQ_UPDATED,
    COPY_STATUS_EQ_RESET,
    COPY_STATUS_COMP_UPDATED,
    COPY_STATUS_GR_PEAK_RESET,
];
