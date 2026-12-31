use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WorkflowMacroError {
    #[error("不支持的宏库架构版本：{found}，预期版本：{expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },

    #[error("宏标识不能为空")]
    EmptyMacroId,

    #[error("宏标识长度超限：{len} > {max}")]
    MacroIdTooLong { len: usize, max: usize },

    #[error("宏标识包含非法字符：{id}")]
    InvalidMacroId { id: String },

    #[error("宏名称不能为空")]
    EmptyMacroName,

    #[error("文本字段 {field} 长度超限：{len} > {max}")]
    FieldTooLong {
        field: String,
        len: usize,
        max: usize,
    },

    #[error("宏库容量已达上限：{max}")]
    LibraryCapacityExceeded { max: usize },

    #[error("宏 {macro_id} 的步骤数量超限：{count} > {max}")]
    StepCountExceeded {
        macro_id: String,
        count: usize,
        max: usize,
    },

    #[error("宏 {macro_id} 的守卫数量超限：{count} > {max}")]
    GuardCountExceeded {
        macro_id: String,
        count: usize,
        max: usize,
    },

    #[error("宏 {macro_id} 存在空的步骤标识")]
    EmptyStepId { macro_id: String },

    #[error("宏 {macro_id} 存在重复的步骤标识：{step_id}")]
    DuplicateStepId { macro_id: String, step_id: String },

    #[error("宏 {macro_id} 的步骤 {step_id} 命令标识不能为空")]
    EmptyCommandId { macro_id: String, step_id: String },

    #[error("宏 {macro_id} 的步骤 {step_id} 参数数量超限：{count} > {max}")]
    ParamCountExceeded {
        macro_id: String,
        step_id: String,
        count: usize,
        max: usize,
    },

    #[error("宏 {macro_id} 的步骤 {step_id} 存在空的参数键")]
    EmptyParamKey { macro_id: String, step_id: String },

    #[error("宏 {macro_id} 的步骤 {step_id} 参数 {param_key} 包含非有限浮点数")]
    NonFiniteFloatParam {
        macro_id: String,
        step_id: String,
        param_key: String,
    },

    #[error("宏 {macro_id} 的步骤 {step_id} 依赖自身")]
    SelfDependency { macro_id: String, step_id: String },

    #[error("宏 {macro_id} 的步骤 {step_id} 存在重复依赖：{dependency}")]
    DuplicateDependency {
        macro_id: String,
        step_id: String,
        dependency: String,
    },

    #[error("宏 {macro_id} 的步骤 {step_id} 引用了不存在的依赖步骤：{dependency}")]
    MissingDependency {
        macro_id: String,
        step_id: String,
        dependency: String,
    },

    #[error("宏 {macro_id} 的步骤依赖图中存在环路")]
    StepDagCycle { macro_id: String },

    #[error("宏 {macro_id} 存在非法子宏调用目标：{target}")]
    InvalidCallTarget { macro_id: String, target: String },

    #[error("宏调用图中检测到环路：{chain}")]
    MacroCallCycle { chain: String },

    #[error("宏 {macro_id} 调用深度超限：{depth} > {max}")]
    CallDepthExceeded {
        macro_id: String,
        depth: usize,
        max: usize,
    },

    #[error("未找到宏：{id}")]
    MacroNotFound { id: String },

    #[error("宏 {macro_id} 校验摘要不匹配：预期 {expected}，实际 {actual}")]
    DigestMismatch {
        macro_id: String,
        expected: String,
        actual: String,
    },

    #[error("存储键 {key} 缺失或类型无效")]
    MissingStorageKey { key: String },

    #[error("JSON 序列化或反序列化失败：{reason}")]
    JsonCodec { reason: String },
}
