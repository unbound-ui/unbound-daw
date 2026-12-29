use crate::views::workspace_shell::types::{
    BottomDrawerGroup, BrowserCategory, SplitterId, WorkspaceLayoutPreset,
};

pub const COPY_SHELL_TITLE: &str = "专业工作区";
pub const COPY_PRESET_DEFAULT: &str = "默认编曲";
pub const COPY_PRESET_MIXING: &str = "专注混音";
pub const COPY_PRESET_SOUND_DESIGN: &str = "音色设计";
pub const COPY_PRESET_MINIMAL: &str = "极简编排";
pub const COPY_BTN_RESET_LAYOUT: &str = "重置布局";

pub const COPY_TOGGLE_LEFT_SHOW: &str = "展开浏览器";
pub const COPY_TOGGLE_LEFT_HIDE: &str = "收起浏览器";
pub const COPY_TOGGLE_RIGHT_SHOW: &str = "展开检查器";
pub const COPY_TOGGLE_RIGHT_HIDE: &str = "收起检查器";
pub const COPY_TOGGLE_BOTTOM_SHOW: &str = "展开底栏";
pub const COPY_TOGGLE_BOTTOM_HIDE: &str = "折叠底栏";

pub const COPY_DRAWER_GROUP_ARRANGEMENT: &str = "编曲";
pub const COPY_DRAWER_GROUP_MIXING: &str = "混音";
pub const COPY_DRAWER_GROUP_SOUND_DESIGN: &str = "音色";
pub const COPY_DRAWER_GROUP_MASTERING: &str = "母带";
pub const COPY_DRAWER_GROUP_PERFORMANCE: &str = "性能";

pub const COPY_BROWSER_TITLE: &str = "素材与预设浏览器";
pub const COPY_BROWSER_CAT_PRESETS: &str = "预设库";
pub const COPY_BROWSER_CAT_INSTRUMENTS: &str = "乐器音源";
pub const COPY_BROWSER_CAT_AUDIO: &str = "音频素材";
pub const COPY_BROWSER_CAT_EFFECTS: &str = "效果链";
pub const COPY_BROWSER_FILTER_PLACEHOLDER: &str = "输入关键字筛选条目";
pub const COPY_BROWSER_FILTER_CLEAR: &str = "清空";
pub const COPY_BROWSER_EMPTY: &str = "未找到匹配的内容条目";
pub const COPY_BROWSER_BTN_LOAD: &str = "载入";
pub const COPY_BROWSER_BTN_SELECTED: &str = "已选中";

pub const COPY_INSPECTOR_TITLE: &str = "上下文检查器";
pub const COPY_INSPECTOR_TAB_TRACK: &str = "轨道检查器";
pub const COPY_INSPECTOR_TAB_CLIP: &str = "片段检查器";
pub const COPY_INSPECTOR_TRACK_NAME: &str = "轨道名称";
pub const COPY_INSPECTOR_TRACK_COLOR: &str = "轨道色标";
pub const COPY_INSPECTOR_TRACK_GAIN: &str = "轨道增益";
pub const COPY_INSPECTOR_TRACK_PAN: &str = "声像位置";
pub const COPY_INSPECTOR_TRACK_INPUT: &str = "输入路由";
pub const COPY_INSPECTOR_TRACK_OUTPUT: &str = "输出路由";
pub const COPY_INSPECTOR_TRACK_FREEZE: &str = "轨道冻结";
pub const COPY_INSPECTOR_TRACK_FROZEN: &str = "已冻结";
pub const COPY_INSPECTOR_TRACK_LIVE: &str = "实时处理";
pub const COPY_INSPECTOR_BTN_MUTE: &str = "静音";
pub const COPY_INSPECTOR_BTN_SOLO: &str = "独奏";
pub const COPY_INSPECTOR_BTN_FREEZE: &str = "冻结";
pub const COPY_INSPECTOR_BTN_UNFREEZE: &str = "解冻";

pub const COPY_INSPECTOR_CLIP_NAME: &str = "片段名称";
pub const COPY_INSPECTOR_CLIP_POSITION: &str = "起止位置";
pub const COPY_INSPECTOR_CLIP_LENGTH: &str = "片段长度";
pub const COPY_INSPECTOR_CLIP_TRANSPOSE: &str = "移调半音";
pub const COPY_INSPECTOR_CLIP_GAIN: &str = "片段增益";
pub const COPY_INSPECTOR_CLIP_ELASTIC: &str = "弹性拉伸";
pub const COPY_INSPECTOR_CLIP_ELASTIC_ON: &str = "已开启";
pub const COPY_INSPECTOR_CLIP_ELASTIC_OFF: &str = "已关闭";
pub const COPY_INSPECTOR_CLIP_TRANSPOSE_DOWN: &str = "降半音";
pub const COPY_INSPECTOR_CLIP_TRANSPOSE_UP: &str = "升半音";

pub const COPY_METER_SUMMARY_TITLE: &str = "主输出电平摘要";
pub const COPY_METER_LEFT_CHANNEL: &str = "左声道";
pub const COPY_METER_RIGHT_CHANNEL: &str = "右声道";
pub const COPY_METER_PEAK_HOLD: &str = "峰值保持";
pub const COPY_METER_STATUS_SAFE: &str = "动态安全";
pub const COPY_METER_STATUS_CLIP: &str = "峰值过载";

pub const COPY_CENTER_SLOT_TITLE: &str = "主编曲工作画布";
pub const COPY_CENTER_SLOT_HINT: &str = "时间轴与编排视图区域";
pub const COPY_BOTTOM_SLOT_HINT: &str = "底部详情面板内容区";

pub const COPY_STATUS_READY: &str = "专业工作区布局已就绪";
pub const COPY_STATUS_PRESET_SWITCHED: &str = "已切换工作区布局预设";
pub const COPY_STATUS_LAYOUT_RESET: &str = "已重置为默认编曲布局";
pub const COPY_STATUS_SPLITTER_RESET: &str = "已双击恢复面板默认尺寸";
pub const COPY_STATUS_BROWSER_LOADED: &str = "已触发浏览器条目载入";
pub const COPY_STATUS_FILTER_CLEARED: &str = "已清空浏览器筛选条件";
pub const COPY_STATUS_PERSIST_FALLBACK_MISSING: &str = "未发现本地布局文件，已载入默认编曲布局";
pub const COPY_STATUS_PERSIST_FALLBACK_CORRUPT: &str =
    "本地布局配置格式损坏，已安全回退至默认编曲布局";
pub const COPY_STATUS_PERSIST_FALLBACK_VERSION: &str =
    "本地布局配置版本不兼容，已安全回退至默认编曲布局";

pub const COPY_ACC_SHELL_ROOT: &str = "多窗格专业工作区主容器";
pub const COPY_ACC_TOP_BAR: &str = "工作区布局预设与分区切换栏";
pub const COPY_ACC_LEFT_BROWSER: &str = "左侧素材与预设浏览器栏";
pub const COPY_ACC_CENTER_MAIN: &str = "中央编曲主工作区";
pub const COPY_ACC_RIGHT_INSPECTOR: &str = "右侧轨道与片段上下文检查器栏";
pub const COPY_ACC_BOTTOM_DRAWER: &str = "底部可折叠详情抽屉";
pub const COPY_ACC_BOTTOM_NAV: &str = "底部抽屉分组导航栏";
pub const COPY_ACC_SPLITTER_LEFT: &str = "拖拽调整左侧浏览器栏宽度，双击重置默认宽度";
pub const COPY_ACC_SPLITTER_RIGHT: &str = "拖拽调整右侧检查器栏宽度，双击重置默认宽度";
pub const COPY_ACC_SPLITTER_BOTTOM: &str = "拖拽调整底部详情抽屉高度，双击重置默认高度";
pub const COPY_ACC_BROWSER_FILTER: &str = "素材浏览器关键字筛选输入框";
pub const COPY_ACC_BROWSER_LIST: &str = "素材浏览器筛选结果列表";
pub const COPY_ACC_METER_SUMMARY: &str = "右侧检查器主输出立体声电平表";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_SHELL_TITLE,
    COPY_PRESET_DEFAULT,
    COPY_PRESET_MIXING,
    COPY_PRESET_SOUND_DESIGN,
    COPY_PRESET_MINIMAL,
    COPY_BTN_RESET_LAYOUT,
    COPY_TOGGLE_LEFT_SHOW,
    COPY_TOGGLE_LEFT_HIDE,
    COPY_TOGGLE_RIGHT_SHOW,
    COPY_TOGGLE_RIGHT_HIDE,
    COPY_TOGGLE_BOTTOM_SHOW,
    COPY_TOGGLE_BOTTOM_HIDE,
    COPY_DRAWER_GROUP_ARRANGEMENT,
    COPY_DRAWER_GROUP_MIXING,
    COPY_DRAWER_GROUP_SOUND_DESIGN,
    COPY_DRAWER_GROUP_MASTERING,
    COPY_DRAWER_GROUP_PERFORMANCE,
    COPY_BROWSER_TITLE,
    COPY_BROWSER_CAT_PRESETS,
    COPY_BROWSER_CAT_INSTRUMENTS,
    COPY_BROWSER_CAT_AUDIO,
    COPY_BROWSER_CAT_EFFECTS,
    COPY_BROWSER_FILTER_PLACEHOLDER,
    COPY_BROWSER_FILTER_CLEAR,
    COPY_BROWSER_EMPTY,
    COPY_BROWSER_BTN_LOAD,
    COPY_BROWSER_BTN_SELECTED,
    COPY_INSPECTOR_TITLE,
    COPY_INSPECTOR_TAB_TRACK,
    COPY_INSPECTOR_TAB_CLIP,
    COPY_INSPECTOR_TRACK_NAME,
    COPY_INSPECTOR_TRACK_COLOR,
    COPY_INSPECTOR_TRACK_GAIN,
    COPY_INSPECTOR_TRACK_PAN,
    COPY_INSPECTOR_TRACK_INPUT,
    COPY_INSPECTOR_TRACK_OUTPUT,
    COPY_INSPECTOR_TRACK_FREEZE,
    COPY_INSPECTOR_TRACK_FROZEN,
    COPY_INSPECTOR_TRACK_LIVE,
    COPY_INSPECTOR_BTN_MUTE,
    COPY_INSPECTOR_BTN_SOLO,
    COPY_INSPECTOR_BTN_FREEZE,
    COPY_INSPECTOR_BTN_UNFREEZE,
    COPY_INSPECTOR_CLIP_NAME,
    COPY_INSPECTOR_CLIP_POSITION,
    COPY_INSPECTOR_CLIP_LENGTH,
    COPY_INSPECTOR_CLIP_TRANSPOSE,
    COPY_INSPECTOR_CLIP_GAIN,
    COPY_INSPECTOR_CLIP_ELASTIC,
    COPY_INSPECTOR_CLIP_ELASTIC_ON,
    COPY_INSPECTOR_CLIP_ELASTIC_OFF,
    COPY_INSPECTOR_CLIP_TRANSPOSE_DOWN,
    COPY_INSPECTOR_CLIP_TRANSPOSE_UP,
    COPY_METER_SUMMARY_TITLE,
    COPY_METER_LEFT_CHANNEL,
    COPY_METER_RIGHT_CHANNEL,
    COPY_METER_PEAK_HOLD,
    COPY_METER_STATUS_SAFE,
    COPY_METER_STATUS_CLIP,
    COPY_CENTER_SLOT_TITLE,
    COPY_CENTER_SLOT_HINT,
    COPY_BOTTOM_SLOT_HINT,
    COPY_STATUS_READY,
    COPY_STATUS_PRESET_SWITCHED,
    COPY_STATUS_LAYOUT_RESET,
    COPY_STATUS_SPLITTER_RESET,
    COPY_STATUS_BROWSER_LOADED,
    COPY_STATUS_FILTER_CLEARED,
    COPY_STATUS_PERSIST_FALLBACK_MISSING,
    COPY_STATUS_PERSIST_FALLBACK_CORRUPT,
    COPY_STATUS_PERSIST_FALLBACK_VERSION,
    COPY_ACC_SHELL_ROOT,
    COPY_ACC_TOP_BAR,
    COPY_ACC_LEFT_BROWSER,
    COPY_ACC_CENTER_MAIN,
    COPY_ACC_RIGHT_INSPECTOR,
    COPY_ACC_BOTTOM_DRAWER,
    COPY_ACC_BOTTOM_NAV,
    COPY_ACC_SPLITTER_LEFT,
    COPY_ACC_SPLITTER_RIGHT,
    COPY_ACC_SPLITTER_BOTTOM,
    COPY_ACC_BROWSER_FILTER,
    COPY_ACC_BROWSER_LIST,
    COPY_ACC_METER_SUMMARY,
];

pub const fn preset_label(preset: WorkspaceLayoutPreset) -> &'static str {
    match preset {
        WorkspaceLayoutPreset::DefaultArrangement => COPY_PRESET_DEFAULT,
        WorkspaceLayoutPreset::FocusedMixing => COPY_PRESET_MIXING,
        WorkspaceLayoutPreset::SoundDesign => COPY_PRESET_SOUND_DESIGN,
        WorkspaceLayoutPreset::MinimalArrange => COPY_PRESET_MINIMAL,
    }
}

pub const fn bottom_group_label(group: BottomDrawerGroup) -> &'static str {
    match group {
        BottomDrawerGroup::Arrangement => COPY_DRAWER_GROUP_ARRANGEMENT,
        BottomDrawerGroup::Mixing => COPY_DRAWER_GROUP_MIXING,
        BottomDrawerGroup::SoundDesign => COPY_DRAWER_GROUP_SOUND_DESIGN,
        BottomDrawerGroup::Mastering => COPY_DRAWER_GROUP_MASTERING,
        BottomDrawerGroup::Performance => COPY_DRAWER_GROUP_PERFORMANCE,
    }
}

pub const fn browser_category_label(category: BrowserCategory) -> &'static str {
    match category {
        BrowserCategory::Presets => COPY_BROWSER_CAT_PRESETS,
        BrowserCategory::Instruments => COPY_BROWSER_CAT_INSTRUMENTS,
        BrowserCategory::AudioAssets => COPY_BROWSER_CAT_AUDIO,
        BrowserCategory::EffectChains => COPY_BROWSER_CAT_EFFECTS,
    }
}

pub const fn splitter_accessible_label(splitter: SplitterId) -> &'static str {
    match splitter {
        SplitterId::LeftBrowser => COPY_ACC_SPLITTER_LEFT,
        SplitterId::RightInspector => COPY_ACC_SPLITTER_RIGHT,
        SplitterId::BottomDrawer => COPY_ACC_SPLITTER_BOTTOM,
    }
}

pub fn format_db_value(db: f32) -> String {
    if db >= 0.0 {
        format!("+{db:.1} dB")
    } else {
        format!("{db:.1} dB")
    }
}

pub fn format_pan_value(pan: f32) -> String {
    let clamped = pan.clamp(-1.0, 1.0);
    if clamped.abs() < 0.02 {
        "居中".to_string()
    } else if clamped < 0.0 {
        format!("左 {:.0}%", clamped.abs() * 100.0)
    } else {
        format!("右 {:.0}%", clamped * 100.0)
    }
}

pub fn format_clip_position(bar: u32, beat: u32) -> String {
    format!("第 {bar} 小节 · 第 {beat} 拍")
}

pub fn format_clip_length(bars: f32) -> String {
    format!("{bars:.1} 小节")
}

pub fn format_transpose_semitones(semitones: i32) -> String {
    if semitones > 0 {
        format!("+{semitones} 半音")
    } else if semitones < 0 {
        format!("{semitones} 半音")
    } else {
        "原调（0 半音）".to_string()
    }
}

pub fn format_browser_count(matched: usize, total: usize) -> String {
    format!("显示 {matched} / {total} 项")
}
