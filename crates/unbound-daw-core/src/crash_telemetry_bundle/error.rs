use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TelemetryBundleError {
    #[error("未获得本地诊断导出授权，已拒绝生成诊断包")]
    ConsentDenied,
    #[error("错误类别标识不能为空")]
    EmptyErrorClass,
    #[error("诊断包完整性校验失败，数据可能已损坏或被篡改")]
    IntegrityMismatch,
    #[error("不支持的崩溃诊断包模式版本：{0}")]
    UnsupportedSchemaVersion(u32),
    #[error("崩溃诊断包序列化或反序列化失败：{0}")]
    Serialization(String),
}
