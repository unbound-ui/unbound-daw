use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MarketplaceError {
    EmptyField {
        field: &'static str,
    },
    InvalidIdentifier {
        field: &'static str,
        value: String,
    },
    InvalidSlug {
        value: String,
    },
    InvalidSemver {
        field: &'static str,
        value: String,
    },
    InvalidSha256Format {
        value: String,
    },
    DigestMismatch {
        expected: String,
        actual: String,
    },
    InvalidRating {
        rating_milli: u16,
    },
    InvalidBpm {
        bpm: u16,
    },
    DuplicateDependencyId {
        dependency_id: String,
    },
    InvalidStateTransition {
        template_id: String,
        from: &'static str,
        to: &'static str,
    },
    TemplateNotFound {
        template_id: String,
    },
    IncompatibleAppVersion {
        required: String,
        current: String,
    },
    CodecFormat {
        detail: String,
    },
}

impl fmt::Display for MarketplaceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => {
                write!(formatter, "必填字段「{field}」不能为空")
            }
            Self::InvalidIdentifier { field, value } => {
                write!(
                    formatter,
                    "字段「{field}」标识非法：「{value}」，仅允许小写字母、数字、连字符、下划线与点号"
                )
            }
            Self::InvalidSlug { value } => {
                write!(
                    formatter,
                    "模板短链非法：「{value}」，仅允许小写字母、数字与单个连字符分隔"
                )
            }
            Self::InvalidSemver { field, value } => {
                write!(
                    formatter,
                    "字段「{field}」版本号非法：「{value}」，需要满足 主版本.次版本.修订号 格式"
                )
            }
            Self::InvalidSha256Format { value } => {
                write!(
                    formatter,
                    "SHA-256 摘要格式非法：「{value}」，需要 64 位小写十六进制字符"
                )
            }
            Self::DigestMismatch { expected, actual } => {
                write!(
                    formatter,
                    "SHA-256 完整性校验未通过：期望 {expected}，实际 {actual}"
                )
            }
            Self::InvalidRating { rating_milli } => {
                write!(
                    formatter,
                    "模板评分超出有效范围：{rating_milli}，有效区间为 0 至 5000"
                )
            }
            Self::InvalidBpm { bpm } => {
                write!(
                    formatter,
                    "模板速度超出有效范围：{bpm} BPM，有效区间为 20 至 400"
                )
            }
            Self::DuplicateDependencyId { dependency_id } => {
                write!(formatter, "模板依赖标识重复：「{dependency_id}」")
            }
            Self::InvalidStateTransition {
                template_id,
                from,
                to,
            } => {
                write!(
                    formatter,
                    "模板「{template_id}」安装状态跃迁非法：不能从「{from}」直接切换为「{to}」"
                )
            }
            Self::TemplateNotFound { template_id } => {
                write!(formatter, "市场索引中未找到模板：「{template_id}」")
            }
            Self::IncompatibleAppVersion { required, current } => {
                write!(
                    formatter,
                    "当前应用版本 {current} 低于模板最低要求版本 {required}"
                )
            }
            Self::CodecFormat { detail } => {
                write!(formatter, "模板市场状态解码失败：{detail}")
            }
        }
    }
}

impl std::error::Error for MarketplaceError {}
