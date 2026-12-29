pub const COPY_PANEL_TITLE: &str = "内容浏览器";
pub const COPY_PANEL_SUBTITLE: &str = "分类检索、标签过滤、即时试听与拖拽加载";

pub const COPY_ROOT_ALL: &str = "全部内容";
pub const COPY_ROOT_INSTRUMENTS: &str = "乐器音色";
pub const COPY_ROOT_DRUMS: &str = "鼓组与打击乐";
pub const COPY_ROOT_FX_CHAINS: &str = "FX 效果器链";
pub const COPY_ROOT_MASTERING: &str = "母带通道条";
pub const COPY_ROOT_DEMO_SONGS: &str = "示范曲工程";
pub const COPY_ROOT_FAVORITES: &str = "我的收藏";

pub const COPY_KIND_INSTRUMENT: &str = "乐器音色";
pub const COPY_KIND_DRUM_KIT: &str = "鼓组打击乐";
pub const COPY_KIND_FX_CHAIN: &str = "效果器链";
pub const COPY_KIND_MASTERING: &str = "母带通道条";
pub const COPY_KIND_DEMO_SONG: &str = "示范曲工程";

pub const COPY_SOURCE_FACTORY: &str = "原厂";
pub const COPY_SOURCE_USER: &str = "用户";

pub const COPY_SEARCH_PLACEHOLDER: &str = "搜索名称、分类或标签";
pub const COPY_FILTER_FAVORITES_ONLY: &str = "仅看收藏";
pub const COPY_FILTER_MATCH_ALL: &str = "全部匹配";
pub const COPY_FILTER_MATCH_ANY: &str = "任意匹配";
pub const COPY_FILTER_CLEAR: &str = "清空筛选";
pub const COPY_SORT_NAME: &str = "按名称";
pub const COPY_SORT_CATEGORY: &str = "按分类";
pub const COPY_SORT_KIND: &str = "按类型";

pub const COPY_SECTION_TREE: &str = "内容分类";
pub const COPY_SECTION_TAGS: &str = "标签筛选";
pub const COPY_SECTION_LIST: &str = "内容列表";
pub const COPY_SECTION_AUDITION: &str = "即时试听";

pub const COPY_EMPTY_LIST: &str = "未找到匹配的内容，请调整关键词或标签筛选";
pub const COPY_EMPTY_FAVORITES: &str = "暂无收藏内容，点击星标即可收藏";

pub const COPY_ACTION_FAVORITE: &str = "收藏";
pub const COPY_ACTION_UNFAVORITE: &str = "已收藏";
pub const COPY_ACTION_AUDITION: &str = "试听";
pub const COPY_ACTION_AUDITIONING: &str = "试听中";
pub const COPY_ACTION_STOP_AUDITION: &str = "停止试听";
pub const COPY_ACTION_QUICK_LOAD: &str = "载入";
pub const COPY_ACTION_DRAG_START: &str = "拖拽";
pub const COPY_ACTION_DRAG_CANCEL: &str = "取消拖拽";

pub const COPY_AUDITION_AUTO_ON: &str = "自动试听：开";
pub const COPY_AUDITION_AUTO_OFF: &str = "自动试听：关";
pub const COPY_AUDITION_IDLE: &str = "单击条目即可试听音频预览";
pub const COPY_AUDITION_VOLUME_LABEL: &str = "试听音量";

pub const COPY_DROP_HINT_TRACK_INSTRUMENT: &str = "可投放至乐器轨道";
pub const COPY_DROP_HINT_NEW_INSTRUMENT: &str = "可投放至新建乐器轨";
pub const COPY_DROP_HINT_TRACK_INSERT: &str = "可投放至轨道效果插槽";
pub const COPY_DROP_HINT_MASTER_INSERT: &str = "可投放至母带效果插槽";
pub const COPY_DROP_HINT_PROJECT_WORKSPACE: &str = "可投放至工程工作区以打开示范曲";
pub const COPY_DROP_INCOMPATIBLE_INSTRUMENT: &str = "乐器与鼓组仅支持投放至乐器轨道或新建乐器轨";
pub const COPY_DROP_INCOMPATIBLE_FX: &str = "效果器链仅支持投放至轨道插槽或母带插槽";
pub const COPY_DROP_INCOMPATIBLE_MASTERING: &str = "母带通道条仅支持投放至母带效果插槽";
pub const COPY_DROP_INCOMPATIBLE_DEMO: &str = "示范曲工程仅支持投放至工程工作区";

pub const COPY_STATUS_READY: &str = "内容浏览器已就绪";
pub const COPY_STATUS_FILTER_UPDATED: &str = "已更新内容筛选条件";
pub const COPY_STATUS_FILTER_CLEARED: &str = "已清空全部筛选条件";
pub const COPY_STATUS_FAVORITE_ADDED: &str = "已加入我的收藏";
pub const COPY_STATUS_FAVORITE_REMOVED: &str = "已移出我的收藏";
pub const COPY_STATUS_AUDITION_STARTED: &str = "正在试听所选内容";
pub const COPY_STATUS_AUDITION_STOPPED: &str = "已停止音频试听";
pub const COPY_STATUS_DRAG_STARTED: &str = "已开始拖拽，请选择兼容的投放目标";
pub const COPY_STATUS_DRAG_COMMITTED: &str = "已完成内容投放与加载";
pub const COPY_STATUS_DRAG_REJECTED: &str = "当前目标不兼容，无法投放";
pub const COPY_STATUS_DRAG_CANCELLED: &str = "已取消拖拽操作";
pub const COPY_STATUS_QUICK_LOADED: &str = "已快速载入所选内容";

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";

pub const COPY_ACC_BROWSER_ROOT: &str = "内容浏览器侧边栏";
pub const COPY_ACC_CATEGORY_TREE: &str = "内容分类目录树";
pub const COPY_ACC_CONTENT_LIST: &str = "内容条目滚动列表";
pub const COPY_ACC_AUDITION_METER: &str = "试听电平与进度条";
pub const COPY_ACC_STOP_AUDITION: &str = "停止当前音频试听";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_ROOT_ALL,
    COPY_ROOT_INSTRUMENTS,
    COPY_ROOT_DRUMS,
    COPY_ROOT_FX_CHAINS,
    COPY_ROOT_MASTERING,
    COPY_ROOT_DEMO_SONGS,
    COPY_ROOT_FAVORITES,
    COPY_KIND_INSTRUMENT,
    COPY_KIND_DRUM_KIT,
    COPY_KIND_FX_CHAIN,
    COPY_KIND_MASTERING,
    COPY_KIND_DEMO_SONG,
    COPY_SOURCE_FACTORY,
    COPY_SOURCE_USER,
    COPY_SEARCH_PLACEHOLDER,
    COPY_FILTER_FAVORITES_ONLY,
    COPY_FILTER_MATCH_ALL,
    COPY_FILTER_MATCH_ANY,
    COPY_FILTER_CLEAR,
    COPY_SORT_NAME,
    COPY_SORT_CATEGORY,
    COPY_SORT_KIND,
    COPY_SECTION_TREE,
    COPY_SECTION_TAGS,
    COPY_SECTION_LIST,
    COPY_SECTION_AUDITION,
    COPY_EMPTY_LIST,
    COPY_EMPTY_FAVORITES,
    COPY_ACTION_FAVORITE,
    COPY_ACTION_UNFAVORITE,
    COPY_ACTION_AUDITION,
    COPY_ACTION_AUDITIONING,
    COPY_ACTION_STOP_AUDITION,
    COPY_ACTION_QUICK_LOAD,
    COPY_ACTION_DRAG_START,
    COPY_ACTION_DRAG_CANCEL,
    COPY_AUDITION_AUTO_ON,
    COPY_AUDITION_AUTO_OFF,
    COPY_AUDITION_IDLE,
    COPY_AUDITION_VOLUME_LABEL,
    COPY_DROP_HINT_TRACK_INSTRUMENT,
    COPY_DROP_HINT_NEW_INSTRUMENT,
    COPY_DROP_HINT_TRACK_INSERT,
    COPY_DROP_HINT_MASTER_INSERT,
    COPY_DROP_HINT_PROJECT_WORKSPACE,
    COPY_DROP_INCOMPATIBLE_INSTRUMENT,
    COPY_DROP_INCOMPATIBLE_FX,
    COPY_DROP_INCOMPATIBLE_MASTERING,
    COPY_DROP_INCOMPATIBLE_DEMO,
    COPY_STATUS_READY,
    COPY_STATUS_FILTER_UPDATED,
    COPY_STATUS_FILTER_CLEARED,
    COPY_STATUS_FAVORITE_ADDED,
    COPY_STATUS_FAVORITE_REMOVED,
    COPY_STATUS_AUDITION_STARTED,
    COPY_STATUS_AUDITION_STOPPED,
    COPY_STATUS_DRAG_STARTED,
    COPY_STATUS_DRAG_COMMITTED,
    COPY_STATUS_DRAG_REJECTED,
    COPY_STATUS_DRAG_CANCELLED,
    COPY_STATUS_QUICK_LOADED,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_ACC_BROWSER_ROOT,
    COPY_ACC_CATEGORY_TREE,
    COPY_ACC_CONTENT_LIST,
    COPY_ACC_AUDITION_METER,
    COPY_ACC_STOP_AUDITION,
];

pub fn format_item_count(count: usize) -> String {
    format!("共 {count} 项")
}

pub fn format_volume_db(volume_db: f32) -> String {
    format!("{volume_db:.1} dB")
}

pub fn format_bpm(bpm: u16) -> String {
    format!("{bpm} BPM")
}

pub fn format_audition_progress(elapsed_ms: u32, duration_ms: u32) -> String {
    let elapsed_s = elapsed_ms as f32 / 1000.0;
    let total_s = duration_ms.max(1) as f32 / 1000.0;
    format!("{elapsed_s:.1}秒 / {total_s:.1}秒")
}

pub fn format_search_badge(query: &str) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        COPY_SEARCH_PLACEHOLDER.to_string()
    } else {
        format!("搜索：{trimmed}")
    }
}
