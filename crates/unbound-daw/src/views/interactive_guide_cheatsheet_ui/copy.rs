use crate::views::interactive_guide_cheatsheet_ui::state::{
    GuideTrackKind, KeyPlatform, ShortcutCategory,
};

pub const COPY_GUIDE_HEADER_BADGE: &str = "情境引导";
pub const COPY_GUIDE_BTN_COMPLETE: &str = "完成本步";
pub const COPY_GUIDE_BTN_SKIP: &str = "跳过此步";
pub const COPY_GUIDE_BTN_DISMISS: &str = "结束引导";
pub const COPY_GUIDE_BTN_PREV: &str = "返回上一步";
pub const COPY_GUIDE_SHORTCUT_PREFIX: &str = "推荐按键";
pub const COPY_GUIDE_TARGET_PREFIX: &str = "聚焦区域";
pub const COPY_GUIDE_TRACK_DONE_TITLE: &str = "本路径全部引导已完成";
pub const COPY_GUIDE_TRACK_DONE_DESC: &str =
    "可以随时按功能键呼出快捷键速查，或切换其他进阶引导路径继续探索。";

pub const COPY_TRACK_FIRST_SOUND: &str = "五分钟出声上手";
pub const COPY_TRACK_MIDI_WORKFLOW: &str = "旋律与节拍编曲";
pub const COPY_TRACK_MIXING_BUSES: &str = "混音与总线路由";
pub const COPY_TRACK_EXPORT_DELIVERY: &str = "母带与成品导出";

pub const COPY_CHEATSHEET_TITLE: &str = "快捷键速查面板";
pub const COPY_CHEATSHEET_SUBTITLE: &str = "支持中文操作名、功能描述与按键组合实时检索";
pub const COPY_CHEATSHEET_SEARCH_PLACEHOLDER: &str =
    "输入关键词或按键，例如：量化、循环、撤销、空格";
pub const COPY_CHEATSHEET_BTN_CLOSE: &str = "关闭";
pub const COPY_CHEATSHEET_PLATFORM_WIN_LINUX: &str = "视窗与开源桌面键位";
pub const COPY_CHEATSHEET_PLATFORM_MACOS: &str = "苹果桌面键位";
pub const COPY_CHEATSHEET_CATEGORY_ALL: &str = "全部分类";
pub const COPY_CHEATSHEET_CATEGORY_TRANSPORT: &str = "走带控制";
pub const COPY_CHEATSHEET_CATEGORY_ARRANGEMENT: &str = "编曲编辑";
pub const COPY_CHEATSHEET_CATEGORY_PIANO_ROLL: &str = "钢琴卷帘";
pub const COPY_CHEATSHEET_CATEGORY_MIXER: &str = "混音路由";
pub const COPY_CHEATSHEET_CATEGORY_WORKSPACE: &str = "工作区导航";
pub const COPY_CHEATSHEET_CATEGORY_PROJECT: &str = "工程文件";
pub const COPY_CHEATSHEET_EMPTY_RESULT: &str =
    "未找到匹配的快捷键，请尝试更换关键词或切换全部分类。";
pub const COPY_CHEATSHEET_FOOTER_HINT: &str = "随时按功能一键或问号键呼出，按退出键快速关闭";
pub const COPY_CHEATSHEET_MATCH_TAG: &str = "匹配高亮";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("guide.header_badge", COPY_GUIDE_HEADER_BADGE),
    ("guide.btn_complete", COPY_GUIDE_BTN_COMPLETE),
    ("guide.btn_skip", COPY_GUIDE_BTN_SKIP),
    ("guide.btn_dismiss", COPY_GUIDE_BTN_DISMISS),
    ("guide.btn_prev", COPY_GUIDE_BTN_PREV),
    ("guide.shortcut_prefix", COPY_GUIDE_SHORTCUT_PREFIX),
    ("guide.target_prefix", COPY_GUIDE_TARGET_PREFIX),
    ("guide.track_done_title", COPY_GUIDE_TRACK_DONE_TITLE),
    ("guide.track_done_desc", COPY_GUIDE_TRACK_DONE_DESC),
    ("guide.track.first_sound", COPY_TRACK_FIRST_SOUND),
    ("guide.track.midi_workflow", COPY_TRACK_MIDI_WORKFLOW),
    ("guide.track.mixing_buses", COPY_TRACK_MIXING_BUSES),
    ("guide.track.export_delivery", COPY_TRACK_EXPORT_DELIVERY),
    ("cheatsheet.title", COPY_CHEATSHEET_TITLE),
    ("cheatsheet.subtitle", COPY_CHEATSHEET_SUBTITLE),
    (
        "cheatsheet.search_placeholder",
        COPY_CHEATSHEET_SEARCH_PLACEHOLDER,
    ),
    ("cheatsheet.btn_close", COPY_CHEATSHEET_BTN_CLOSE),
    (
        "cheatsheet.platform.win_linux",
        COPY_CHEATSHEET_PLATFORM_WIN_LINUX,
    ),
    ("cheatsheet.platform.macos", COPY_CHEATSHEET_PLATFORM_MACOS),
    ("cheatsheet.category.all", COPY_CHEATSHEET_CATEGORY_ALL),
    (
        "cheatsheet.category.transport",
        COPY_CHEATSHEET_CATEGORY_TRANSPORT,
    ),
    (
        "cheatsheet.category.arrangement",
        COPY_CHEATSHEET_CATEGORY_ARRANGEMENT,
    ),
    (
        "cheatsheet.category.piano_roll",
        COPY_CHEATSHEET_CATEGORY_PIANO_ROLL,
    ),
    ("cheatsheet.category.mixer", COPY_CHEATSHEET_CATEGORY_MIXER),
    (
        "cheatsheet.category.workspace",
        COPY_CHEATSHEET_CATEGORY_WORKSPACE,
    ),
    (
        "cheatsheet.category.project",
        COPY_CHEATSHEET_CATEGORY_PROJECT,
    ),
    ("cheatsheet.empty_result", COPY_CHEATSHEET_EMPTY_RESULT),
    ("cheatsheet.footer_hint", COPY_CHEATSHEET_FOOTER_HINT),
    ("cheatsheet.match_tag", COPY_CHEATSHEET_MATCH_TAG),
];

#[must_use]
pub const fn track_label_zh(track: GuideTrackKind) -> &'static str {
    match track {
        GuideTrackKind::FirstSound5Min => COPY_TRACK_FIRST_SOUND,
        GuideTrackKind::MidiWorkflow => COPY_TRACK_MIDI_WORKFLOW,
        GuideTrackKind::MixingAndBuses => COPY_TRACK_MIXING_BUSES,
        GuideTrackKind::ExportAndDelivery => COPY_TRACK_EXPORT_DELIVERY,
    }
}

#[must_use]
pub const fn category_label_zh(category: Option<ShortcutCategory>) -> &'static str {
    match category {
        None => COPY_CHEATSHEET_CATEGORY_ALL,
        Some(ShortcutCategory::Transport) => COPY_CHEATSHEET_CATEGORY_TRANSPORT,
        Some(ShortcutCategory::ArrangementEdit) => COPY_CHEATSHEET_CATEGORY_ARRANGEMENT,
        Some(ShortcutCategory::PianoRollMidi) => COPY_CHEATSHEET_CATEGORY_PIANO_ROLL,
        Some(ShortcutCategory::MixerRouting) => COPY_CHEATSHEET_CATEGORY_MIXER,
        Some(ShortcutCategory::WorkspaceNavigation) => COPY_CHEATSHEET_CATEGORY_WORKSPACE,
        Some(ShortcutCategory::ProjectFile) => COPY_CHEATSHEET_CATEGORY_PROJECT,
    }
}

#[must_use]
pub const fn platform_label_zh(platform: KeyPlatform) -> &'static str {
    match platform {
        KeyPlatform::WinLinux => COPY_CHEATSHEET_PLATFORM_WIN_LINUX,
        KeyPlatform::MacOs => COPY_CHEATSHEET_PLATFORM_MACOS,
    }
}

#[must_use]
pub fn format_step_counter_zh(current_one_based: usize, total: usize) -> String {
    format!("{current_one_based} / {total}")
}

#[must_use]
pub fn format_match_count_zh(matched: usize, total: usize) -> String {
    format!("已匹配 {matched} / {total} 项")
}

#[must_use]
pub fn format_page_indicator_zh(page_one_based: usize, total_pages: usize) -> String {
    format!("第 {page_one_based} / {total_pages} 页")
}
