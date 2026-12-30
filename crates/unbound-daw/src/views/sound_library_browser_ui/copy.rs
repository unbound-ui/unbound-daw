use crate::views::sound_library_browser_ui::types::{FacetGroup, LoopKindFilter, SortOrder};

pub const COPY_PANEL_TITLE: &str = "音色库与循环浏览器";
pub const COPY_SEARCH_PLACEHOLDER: &str = "搜索采样名称、乐器、情绪或调性";
pub const COPY_CLEAR_FILTERS: &str = "清空筛选";
pub const COPY_SMART_COLLECTIONS: &str = "智能合集";
pub const COPY_FAVORITES_ONLY: &str = "仅看收藏";
pub const COPY_FACET_TREE_TITLE: &str = "多维筛选";
pub const COPY_TAG_CAPSULES_TITLE: &str = "快捷标签";

pub const COPY_FILTER_LOOP_ALL: &str = "全部类型";
pub const COPY_FILTER_LOOP_ONESHOT: &str = "单发采样";
pub const COPY_FILTER_LOOP_LOOP: &str = "循环素材";
pub const COPY_FILTER_BPM_ANY: &str = "速度不限";
pub const COPY_FILTER_KEY_ANY: &str = "调性不限";

pub const COPY_SORT_NAME: &str = "按名称";
pub const COPY_SORT_BPM: &str = "按速度";
pub const COPY_SORT_DURATION: &str = "按时长";
pub const COPY_SORT_RATING: &str = "按星级";
pub const COPY_SORT_LOUDNESS: &str = "按响度";
pub const COPY_SORT_ASC: &str = "升序";
pub const COPY_SORT_DESC: &str = "降序";

pub const COPY_FACET_INSTRUMENT: &str = "乐器分类";
pub const COPY_FACET_GENRE: &str = "音乐风格";
pub const COPY_FACET_MOOD: &str = "情绪氛围";
pub const COPY_FACET_BPM: &str = "速度区间";
pub const COPY_FACET_KEY: &str = "调性筛选";
pub const COPY_FACET_LOOP_KIND: &str = "素材类型";
pub const COPY_FACET_RATING: &str = "星级门槛";

pub const COPY_COL_NAME: &str = "采样名称";
pub const COPY_COL_TYPE: &str = "类型";
pub const COPY_COL_BPM: &str = "速度";
pub const COPY_COL_KEY: &str = "调性";
pub const COPY_COL_DURATION: &str = "时长";
pub const COPY_COL_LOUDNESS: &str = "响度";
pub const COPY_COL_WAVEFORM: &str = "波形预览";
pub const COPY_COL_RATING: &str = "评分与收藏";

pub const COPY_BADGE_LOOP: &str = "循环";
pub const COPY_BADGE_ONESHOT: &str = "单发";
pub const COPY_BADGE_MISSING: &str = "文件缺失";
pub const COPY_BADGE_PINNED: &str = "置顶";
pub const COPY_EMPTY_STATE: &str = "未找到符合条件的采样素材，可尝试放宽筛选或清空搜索词";
pub const COPY_DRAG_HINT: &str = "松开鼠标即可放入目标轨道";
pub const COPY_KEYBOARD_HINT: &str = "上下方向键导航 · 可多选拖拽至时间轴";

pub const COPY_GROUP_ALL_SAMPLES: &str = "全部采样";
pub const COPY_GROUP_DRUMS: &str = "鼓组与打击乐";
pub const COPY_GROUP_RECENT_FAV: &str = "我的收藏精选";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_SEARCH_PLACEHOLDER,
    COPY_CLEAR_FILTERS,
    COPY_SMART_COLLECTIONS,
    COPY_FAVORITES_ONLY,
    COPY_FACET_TREE_TITLE,
    COPY_TAG_CAPSULES_TITLE,
    COPY_FILTER_LOOP_ALL,
    COPY_FILTER_LOOP_ONESHOT,
    COPY_FILTER_LOOP_LOOP,
    COPY_FILTER_BPM_ANY,
    COPY_FILTER_KEY_ANY,
    COPY_SORT_NAME,
    COPY_SORT_BPM,
    COPY_SORT_DURATION,
    COPY_SORT_RATING,
    COPY_SORT_LOUDNESS,
    COPY_SORT_ASC,
    COPY_SORT_DESC,
    COPY_FACET_INSTRUMENT,
    COPY_FACET_GENRE,
    COPY_FACET_MOOD,
    COPY_FACET_BPM,
    COPY_FACET_KEY,
    COPY_FACET_LOOP_KIND,
    COPY_FACET_RATING,
    COPY_COL_NAME,
    COPY_COL_TYPE,
    COPY_COL_BPM,
    COPY_COL_KEY,
    COPY_COL_DURATION,
    COPY_COL_LOUDNESS,
    COPY_COL_WAVEFORM,
    COPY_COL_RATING,
    COPY_BADGE_LOOP,
    COPY_BADGE_ONESHOT,
    COPY_BADGE_MISSING,
    COPY_BADGE_PINNED,
    COPY_EMPTY_STATE,
    COPY_DRAG_HINT,
    COPY_KEYBOARD_HINT,
    COPY_GROUP_ALL_SAMPLES,
    COPY_GROUP_DRUMS,
    COPY_GROUP_RECENT_FAV,
];

pub const fn facet_group_label(group: FacetGroup) -> &'static str {
    match group {
        FacetGroup::Instrument => COPY_FACET_INSTRUMENT,
        FacetGroup::Genre => COPY_FACET_GENRE,
        FacetGroup::Mood => COPY_FACET_MOOD,
        FacetGroup::BpmRange => COPY_FACET_BPM,
        FacetGroup::Key => COPY_FACET_KEY,
        FacetGroup::LoopKind => COPY_FACET_LOOP_KIND,
        FacetGroup::Rating => COPY_FACET_RATING,
    }
}

pub const fn loop_kind_label(filter: LoopKindFilter) -> &'static str {
    match filter {
        LoopKindFilter::All => COPY_FILTER_LOOP_ALL,
        LoopKindFilter::OneShot => COPY_FILTER_LOOP_ONESHOT,
        LoopKindFilter::Loop => COPY_FILTER_LOOP_LOOP,
    }
}

pub const fn sort_order_label(order: SortOrder) -> &'static str {
    match order {
        SortOrder::Name => COPY_SORT_NAME,
        SortOrder::Bpm => COPY_SORT_BPM,
        SortOrder::Duration => COPY_SORT_DURATION,
        SortOrder::Rating => COPY_SORT_RATING,
        SortOrder::Loudness => COPY_SORT_LOUDNESS,
    }
}

pub fn format_bpm_range(min: Option<f32>, max: Option<f32>) -> String {
    match (min, max) {
        (Some(lo), Some(hi)) => format!("{lo:.0}–{hi:.0} 拍/分"),
        (Some(lo), None) => format!("≥ {lo:.0} 拍/分"),
        (None, Some(hi)) => format!("≤ {hi:.0} 拍/分"),
        (None, None) => COPY_FILTER_BPM_ANY.to_string(),
    }
}

pub fn format_key_filter(key: Option<&str>) -> String {
    match key {
        Some(k) if !k.trim().is_empty() => format!("调性 {k}"),
        _ => COPY_FILTER_KEY_ANY.to_string(),
    }
}

pub fn format_footer_status(
    total_matches: usize,
    selected_count: usize,
    visible_start: usize,
    visible_end: usize,
) -> String {
    if total_matches == 0 {
        "共 0 条匹配素材".to_string()
    } else if selected_count > 1 {
        format!(
            "共 {total_matches} 条 · 显示第 {visible_start}–{visible_end} 条 · 已选 {selected_count} 条"
        )
    } else {
        format!("共 {total_matches} 条 · 显示第 {visible_start}–{visible_end} 条")
    }
}

pub fn format_drag_badge(count: usize, label: &str) -> String {
    if count > 1 {
        format!("正在拖拽 {count} 条素材 · {COPY_DRAG_HINT}")
    } else {
        format!("正在拖拽：{label} · {COPY_DRAG_HINT}")
    }
}
