use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ScenePlannerError {
    #[error("采样率非法：{sample_rate_hz} Hz（需在 8000..=384000 之间）")]
    InvalidSampleRate { sample_rate_hz: u32 },
    #[error("待执行触发队列已满：{count}（最大 {max}）")]
    QueueFull { count: usize, max: usize },
    #[error("检测到跟拍动作循环引用：{scene_id}")]
    FollowActionCycle { scene_id: String },
    #[error("跟拍动作链深度超出上限：{depth}（最大 {max}）")]
    FollowChainTooDeep { depth: usize, max: usize },
    #[error("检测到互斥组冲突：轨道 {track_id} 与 {conflict_track_id} 同属组 {group_id}")]
    ChokeGroupConflict {
        group_id: String,
        track_id: String,
        conflict_track_id: String,
    },
    #[error("目标场景不存在：{scene_id}")]
    UnknownTargetScene { scene_id: String },
    #[error("速度参数非法：{bpm}")]
    InvalidTempo { bpm: String },
}
