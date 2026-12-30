pub const LAYER_LABEL_STATIC_BACKGROUND: &str = "静态背景层";
pub const LAYER_LABEL_STATIC_GEOMETRY: &str = "静态图形层";
pub const LAYER_LABEL_DYNAMIC_OVERLAY: &str = "动态覆盖层";

pub const CACHE_PREVIEW_TITLE: &str = "画布分层绘制缓存预览";
pub const CACHE_PREVIEW_ACCESSIBLE_NAME: &str = "分层绘制缓存演示画布";

pub const CACHE_STATUS_IDLE: &str = "尚未开始绘制";
pub const CACHE_STATUS_REUSE_PREFIX: &str = "画面复用率";
pub const CACHE_STATUS_HIT_LABEL: &str = "复用命中";
pub const CACHE_STATUS_MISS_LABEL: &str = "全量重建";
pub const CACHE_STATUS_EVICT_LABEL: &str = "容量回收";

pub const DIRTY_STATUS_CLEAN: &str = "局部无改动";
pub const DIRTY_STATUS_PARTIAL: &str = "局部增量更新";
pub const DIRTY_STATUS_FULL: &str = "整屏同步刷新";

pub const UI_COPY_CATALOG: &[&str] = &[
    LAYER_LABEL_STATIC_BACKGROUND,
    LAYER_LABEL_STATIC_GEOMETRY,
    LAYER_LABEL_DYNAMIC_OVERLAY,
    CACHE_PREVIEW_TITLE,
    CACHE_PREVIEW_ACCESSIBLE_NAME,
    CACHE_STATUS_IDLE,
    CACHE_STATUS_REUSE_PREFIX,
    CACHE_STATUS_HIT_LABEL,
    CACHE_STATUS_MISS_LABEL,
    CACHE_STATUS_EVICT_LABEL,
    DIRTY_STATUS_CLEAN,
    DIRTY_STATUS_PARTIAL,
    DIRTY_STATUS_FULL,
];
