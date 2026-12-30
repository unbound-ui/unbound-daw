use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SpatialIrSynthError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(u32),
    #[error("invalid room dimension {axis}: {value}")]
    InvalidRoomDimension { axis: &'static str, value: f64 },
    #[error("invalid wall splay angle: {0}")]
    InvalidWallSplay(f64),
    #[error("invalid wall material on face {face_index}: {reason}")]
    InvalidWallMaterial {
        face_index: usize,
        reason: &'static str,
    },
    #[error("position {label} is outside room bounds or non-finite")]
    InvalidPosition { label: &'static str },
    #[error("invalid parameter {name}: {value}")]
    InvalidParameter { name: &'static str, value: f64 },
    #[error("invalid max reflection order: {0}")]
    InvalidMaxOrder(u8),
    #[error("invalid IR buffer: {0}")]
    InvalidIrBuffer(&'static str),
    #[error("invalid block size for uniform partitioning: {0}")]
    InvalidBlockSize(usize),
}
