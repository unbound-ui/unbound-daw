#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BreathTrimPlanError {
    #[error("检测窗口参数无效：最小间隔 {min_ms} ms 大于最大间隔 {max_ms} ms")]
    InvalidWindowBounds { min_ms: u32, max_ms: u32 },
    #[error("交叉淡化时长超出范围：{crossfade_ms} ms")]
    InvalidCrossfadeMs { crossfade_ms: u32 },
    #[error("时间区间无效：起点 {start_ms} ms 不小于终点 {end_ms} ms")]
    InvalidSpan { start_ms: u64, end_ms: u64 },
    #[error("标记数量超出上限：{count} > {max}")]
    TooManyMarkers { count: usize, max: usize },
    #[error("轨道数量超出上限：{count} > {max}")]
    TooManyTracks { count: usize, max: usize },
    #[error("目标响度输入无效：{value}")]
    InvalidLoudnessValue { value: f32 },
    #[error("JSON 编解码失败：{detail}")]
    CodecFailure { detail: String },
}
