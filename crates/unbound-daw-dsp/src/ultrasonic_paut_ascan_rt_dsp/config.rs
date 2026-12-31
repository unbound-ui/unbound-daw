use thiserror::Error;

pub const MAX_PAUT_RT_CHANNELS: usize = 16;
pub const MAX_PAUT_DELAY_SAMPLES: usize = 128;
pub const MAX_TCG_NODES: usize = 8;
pub const PAUT_DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TcgGainNodeRt {
    pub sample_index: usize,
    pub gain_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeasurementGateRt {
    pub enabled: bool,
    pub start_sample: usize,
    pub end_sample: usize,
    pub threshold_linear: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PautAscanDspConfig {
    pub sample_rate_mhz: f32,
    pub channel_count: usize,
    pub element_delay_samples: [usize; MAX_PAUT_RT_CHANNELS],
    pub element_weights: [f32; MAX_PAUT_RT_CHANNELS],
    pub envelope_smoothing_alpha: f32,
    pub tcg_node_count: usize,
    pub tcg_nodes: [TcgGainNodeRt; MAX_TCG_NODES],
    pub gate_a_flaw: MeasurementGateRt,
    pub gate_b_backwall: MeasurementGateRt,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum PautDspError {
    #[error("超声采样率必须为有限正数且位于 10 至 200 兆赫之间")]
    InvalidSampleRate,
    #[error("相控阵实时通道数必须位于 1 至 16 之间")]
    InvalidChannelCount,
    #[error("晶片聚焦延迟样本数超出环形缓冲区上限")]
    DelayOutOfRange,
    #[error("闸门起止范围或阈值参数无效")]
    InvalidGateConfig,
    #[error("时间增益补偿节点未按采样点严格递增")]
    InvalidTcgNodes,
    #[error("输入输出缓冲区通道数或长度不一致")]
    BufferLengthMismatch,
}

pub(crate) fn validate_config(config: &PautAscanDspConfig) -> Result<(), PautDspError> {
    if !config.sample_rate_mhz.is_finite() || !(10.0..=200.0).contains(&config.sample_rate_mhz) {
        return Err(PautDspError::InvalidSampleRate);
    }
    if config.channel_count == 0 || config.channel_count > MAX_PAUT_RT_CHANNELS {
        return Err(PautDspError::InvalidChannelCount);
    }
    if config
        .element_delay_samples
        .iter()
        .take(config.channel_count)
        .any(|&d| d >= MAX_PAUT_DELAY_SAMPLES)
    {
        return Err(PautDspError::DelayOutOfRange);
    }
    validate_gate(&config.gate_a_flaw)?;
    validate_gate(&config.gate_b_backwall)?;
    if config.tcg_node_count > MAX_TCG_NODES {
        return Err(PautDspError::InvalidTcgNodes);
    }
    let nodes = &config.tcg_nodes[..config.tcg_node_count];
    for node in nodes {
        if !node.gain_db.is_finite() {
            return Err(PautDspError::InvalidTcgNodes);
        }
    }
    for pair in nodes.windows(2) {
        if pair[0].sample_index >= pair[1].sample_index {
            return Err(PautDspError::InvalidTcgNodes);
        }
    }
    Ok(())
}

fn validate_gate(gate: &MeasurementGateRt) -> Result<(), PautDspError> {
    if !gate.enabled {
        return Ok(());
    }
    if gate.start_sample >= gate.end_sample
        || !gate.threshold_linear.is_finite()
        || gate.threshold_linear < 0.0
    {
        return Err(PautDspError::InvalidGateConfig);
    }
    Ok(())
}
