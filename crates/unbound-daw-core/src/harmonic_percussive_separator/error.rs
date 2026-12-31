use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StemSepPlanError {
    UnsupportedSchemaVersion(u16),
    InvalidFftSize(u16),
    InvalidHopSize(u16),
    InvalidMedianWindow,
    InvalidMaskExponent,
    InvalidResidualFloor,
    TooManyBandRules(usize),
    InvalidBandFrequencyRange(u32),
    InvalidBandWeight(u32),
    DuplicateBandRuleId(u32),
    OverlappingBandRules(u32, u32),
    InvalidSampleRate(u32),
    EmptyAudioSignal,
    MalformedPayload,
}

impl fmt::Display for StemSepPlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::UnsupportedSchemaVersion(ver) => {
                write!(f, "不支持的分离方案架构版本：{ver}")
            }
            Self::InvalidFftSize(size) => {
                write!(f, "无效的变换窗口大小：{size}")
            }
            Self::InvalidHopSize(hop) => {
                write!(f, "无效的帧移步长：{hop}")
            }
            Self::InvalidMedianWindow => {
                write!(f, "中值滤波窗口必须为 3 至 31 之间的奇数")
            }
            Self::InvalidMaskExponent => {
                write!(f, "掩码指数必须为有限数值且位于 0.5 至 6.0 之间")
            }
            Self::InvalidResidualFloor => {
                write!(f, "残差底噪阈值必须为有限数值且位于 -96.0 至 -6.0 分贝之间")
            }
            Self::TooManyBandRules(count) => {
                write!(f, "频段规则数量超出上限：{count}")
            }
            Self::InvalidBandFrequencyRange(rule_id) => {
                write!(f, "频段规则 {rule_id} 的频率范围无效")
            }
            Self::InvalidBandWeight(rule_id) => {
                write!(f, "频段规则 {rule_id} 的偏置权重或指数无效")
            }
            Self::DuplicateBandRuleId(rule_id) => {
                write!(f, "存在重复的频段规则编号：{rule_id}")
            }
            Self::OverlappingBandRules(first, second) => {
                write!(f, "频段规则 {first} 与 {second} 存在频率重叠或顺序错误")
            }
            Self::InvalidSampleRate(rate) => {
                write!(f, "无效的采样率：{rate} 赫兹")
            }
            Self::EmptyAudioSignal => {
                write!(f, "待分离音频采样长度不能为零")
            }
            Self::MalformedPayload => {
                write!(f, "分离方案序列化数据格式无效或已损坏")
            }
        }
    }
}

impl Error for StemSepPlanError {}
