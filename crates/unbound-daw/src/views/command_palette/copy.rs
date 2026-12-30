pub const COPY_PALETTE_TITLE: &str = "全局命令面板";
pub const COPY_PALETTE_SUBTITLE: &str = "快速检索编曲、混音、工程轨道、内置预设与工作区视图";
pub const COPY_PALETTE_SEARCH_PLACEHOLDER: &str =
    "输入命令、轨道或预设名称（支持 > 命令、@ 轨道、# 预设）";
pub const COPY_PALETTE_CLOSE: &str = "关闭";
pub const COPY_PALETTE_EXECUTE: &str = "执行";
pub const COPY_PALETTE_CLEAR_FILTER: &str = "清空筛选";

pub const COPY_SCOPE_ALL: &str = "全部";
pub const COPY_SCOPE_COMMANDS: &str = "仅命令";
pub const COPY_SCOPE_TRACKS: &str = "仅轨道";
pub const COPY_SCOPE_PRESETS: &str = "仅预设";

pub const COPY_SECTION_RECENT: &str = "最近使用";
pub const COPY_SECTION_RECOMMENDED: &str = "推荐操作";
pub const COPY_CAT_TRANSPORT: &str = "走带与录音";
pub const COPY_CAT_EDITING: &str = "编曲与剪辑";
pub const COPY_CAT_VIEW_WORKSPACE: &str = "视图与工作区";
pub const COPY_CAT_PROJECT_EXPORT: &str = "工程与导出";
pub const COPY_CAT_TRACKS: &str = "工程轨道";
pub const COPY_CAT_PRESETS: &str = "白盒预设";
pub const COPY_CAT_HELP: &str = "帮助与速查";

pub const COPY_PALETTE_EMPTY_TITLE: &str = "未找到匹配条目";
pub const COPY_PALETTE_EMPTY_DESC: &str = "请尝试更换关键词，或切换上方分类筛选范围";
pub const COPY_PALETTE_FOOTER_NAV: &str = "上下键切换选中";
pub const COPY_PALETTE_FOOTER_EXEC: &str = "回车键执行选中项";
pub const COPY_PALETTE_FOOTER_CLOSE: &str = "退出键关闭并恢复焦点";
pub const COPY_PALETTE_FOOTER_PREFIX: &str = "前缀筛选：> 命令 / @ 轨道 / # 预设";

pub const COPY_CHEATSHEET_TITLE: &str = "快捷键速查表";
pub const COPY_CHEATSHEET_SUBTITLE: &str = "按功能分类浏览全部工作区快捷键，支持关键词实时筛选";
pub const COPY_CHEATSHEET_SEARCH_PLACEHOLDER: &str = "筛选快捷键名称或按键组合";
pub const COPY_CHEATSHEET_EMPTY: &str = "当前筛选条件下暂无匹配的快捷键";
pub const COPY_CHEATSHEET_FOOTER_HINT: &str = "按退出键关闭速查浮层，或输入关键词快速定位按键";

pub const COPY_CMD_OPEN_PALETTE: &str = "打开全局命令面板";
pub const COPY_CMD_OPEN_PALETTE_DESC: &str = "检索并执行全部工作区操作、轨道跳转与预设载入";
pub const COPY_CMD_OPEN_CHEATSHEET: &str = "打开快捷键速查表";
pub const COPY_CMD_OPEN_CHEATSHEET_DESC: &str = "按分类查看全部走带、编曲、视图与工程快捷键";
pub const COPY_CMD_TOGGLE_THEME: &str = "切换深色或浅色主题";
pub const COPY_CMD_TOGGLE_THEME_DESC: &str = "在深色工作台与浅色工作台外观之间即时切换";
pub const COPY_CMD_TOGGLE_BOTTOM_DRAWER: &str = "展开或收起底部工作区抽屉";
pub const COPY_CMD_TOGGLE_BOTTOM_DRAWER_DESC: &str = "切换钢琴卷帘、混音台与参数抽屉的显示状态";
pub const COPY_CMD_TOGGLE_RIGHT_INSPECTOR: &str = "显隐右侧电平与监视栏";
pub const COPY_CMD_TOGGLE_RIGHT_INSPECTOR_DESC: &str = "展开或收起右侧电平表与工程状态检查栏";
pub const COPY_CMD_TOGGLE_TEMPO_TRACK: &str = "显隐速度轨道曲线";
pub const COPY_CMD_TOGGLE_TEMPO_TRACK_DESC: &str = "在编曲时间轴顶部展开或折叠速度变化轨道";
pub const COPY_CMD_OPEN_PRESET_BROWSER: &str = "打开白盒预设库";
pub const COPY_CMD_OPEN_PRESET_BROWSER_DESC: &str = "浏览合成音色、鼓组采样与母带链路内置预设";
pub const COPY_CMD_OPEN_MASTERING_RACK: &str = "打开母带处理机架";
pub const COPY_CMD_OPEN_MASTERING_RACK_DESC: &str = "调整动态均衡、宏控映射、侧链与响度上限";
pub const COPY_CMD_OPEN_SAMPLER_MATRIX: &str = "打开多声部鼓组采样矩阵";
pub const COPY_CMD_OPEN_SAMPLER_MATRIX_DESC: &str = "编辑打击垫分层、包络塑形与静音分组";
pub const COPY_CMD_OPEN_PERF_EXPORT: &str = "打开性能监视与成品导出";
pub const COPY_CMD_OPEN_PERF_EXPORT_DESC: &str = "查看实时音频负载并配置无损分轨与母带导出";
pub const COPY_CMD_OPEN_HARDWARE_PREFS: &str = "打开硬件与音频偏好设置";
pub const COPY_CMD_OPEN_HARDWARE_PREFS_DESC: &str =
    "配置音频输出输入设备、采样率、缓冲区延迟与键盘端口";
pub const COPY_CMD_OPEN_PROJECT_ARCHIVE: &str = "打开工程归档与素材打包";
pub const COPY_CMD_OPEN_PROJECT_ARCHIVE_DESC: &str =
    "将外部音频素材收集打包为自包含归档并编辑工程信息";
pub const COPY_CMD_OPEN_ASSET_RELOCATOR: &str = "打开缺失素材智能重定位";
pub const COPY_CMD_OPEN_ASSET_RELOCATOR_DESC: &str =
    "自动扫描磁盘并一键修复工程中缺失的音频素材引用";
pub const COPY_CMD_OPEN_STREAMING_DELIVERY: &str = "打开流媒体成品导出向导";
pub const COPY_CMD_OPEN_STREAMING_DELIVERY_DESC: &str =
    "按平台响度标准导出母带、分轨包并生成合规验收报告";
pub const COPY_CMD_OPEN_COLLAB_REVIEW: &str = "打开协作方案审阅工作台";
pub const COPY_CMD_OPEN_COLLAB_REVIEW_DESC: &str =
    "对比多套混音编曲候选方案、切换试听并选择性采纳变更";

pub const COPY_SUBTITLE_TRANSPORT: &str = "控制工程走带回放、循环与录音状态";
pub const COPY_SUBTITLE_EDITING: &str = "撤销重做、时间轴缩放与选中项编辑";
pub const COPY_SUBTITLE_VIEW: &str = "切换底部工作区面板与编曲视图";
pub const COPY_SUBTITLE_PROJECT: &str = "打开、保存工程与导入导出音频乐谱";
pub const COPY_SUBTITLE_TRACK_JUMP: &str = "定位并选中当前工程轨道";
pub const COPY_SUBTITLE_TRACK_MUTE: &str = "切换该轨道的静音输出状态";
pub const COPY_SUBTITLE_TRACK_SOLO: &str = "切换该轨道的独奏监听状态";
pub const COPY_SUBTITLE_PRESET_LOAD: &str = "一键载入内置白盒预设到当前目标";

pub const COPY_TRACK_STATE_ACTIVE: &str = "正常发声";
pub const COPY_TRACK_STATE_MUTED: &str = "已静音";
pub const COPY_TRACK_STATE_SOLO: &str = "独奏中";

pub const COPY_PRESET_KIND_SYNTH: &str = "合成音色";
pub const COPY_PRESET_KIND_DRUM: &str = "鼓组采样";
pub const COPY_PRESET_KIND_MASTERING: &str = "母带链路";

pub const COPY_STATUS_READY: &str = "命令面板已就绪";
pub const COPY_STATUS_PALETTE_OPENED: &str = "已打开全局命令面板";
pub const COPY_STATUS_CHEATSHEET_OPENED: &str = "已打开快捷键速查表";
pub const COPY_STATUS_CLOSED: &str = "已关闭浮层并恢复工作区焦点";
pub const COPY_STATUS_EXECUTED: &str = "已执行所选命令";

pub const COPY_ACC_PALETTE_DIALOG: &str = "全局命令面板对话框";
pub const COPY_ACC_PALETTE_SEARCH: &str = "命令面板搜索输入框";
pub const COPY_ACC_PALETTE_LIST: &str = "命令搜索结果列表";
pub const COPY_ACC_CHEATSHEET_DIALOG: &str = "快捷键速查浮层对话框";
pub const COPY_ACC_CHEATSHEET_SEARCH: &str = "快捷键筛选输入框";
pub const COPY_ACC_CHEATSHEET_LIST: &str = "快捷键分类清单";

pub fn format_result_count(count: usize) -> String {
    format!("共 {count} 项")
}

pub fn format_shortcut_count(count: usize) -> String {
    format!("共 {count} 条快捷键")
}

pub fn format_track_jump_title(track_name: &str) -> String {
    format!("跳转到轨道：{track_name}")
}

pub fn format_track_mute_title(track_name: &str, muted: bool) -> String {
    if muted {
        format!("取消静音轨道：{track_name}")
    } else {
        format!("静音轨道：{track_name}")
    }
}

pub fn format_track_solo_title(track_name: &str, solo: bool) -> String {
    if solo {
        format!("取消独奏轨道：{track_name}")
    } else {
        format!("独奏轨道：{track_name}")
    }
}

pub fn format_preset_load_title(preset_name: &str) -> String {
    format!("载入预设：{preset_name}")
}

pub fn format_preset_subtitle(kind_label: &str, author: &str) -> String {
    format!("{kind_label} · {author}")
}

pub fn format_item_accessible_name(
    category_label: &str,
    title: &str,
    hint: Option<&str>,
) -> String {
    match hint {
        Some(key_hint) if !key_hint.is_empty() => {
            format!("{category_label}，{title}，快捷键 {key_hint}")
        }
        _ => format!("{category_label}，{title}"),
    }
}

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PALETTE_TITLE,
    COPY_PALETTE_SUBTITLE,
    COPY_PALETTE_SEARCH_PLACEHOLDER,
    COPY_PALETTE_CLOSE,
    COPY_PALETTE_EXECUTE,
    COPY_PALETTE_CLEAR_FILTER,
    COPY_SCOPE_ALL,
    COPY_SCOPE_COMMANDS,
    COPY_SCOPE_TRACKS,
    COPY_SCOPE_PRESETS,
    COPY_SECTION_RECENT,
    COPY_SECTION_RECOMMENDED,
    COPY_CAT_TRANSPORT,
    COPY_CAT_EDITING,
    COPY_CAT_VIEW_WORKSPACE,
    COPY_CAT_PROJECT_EXPORT,
    COPY_CAT_TRACKS,
    COPY_CAT_PRESETS,
    COPY_CAT_HELP,
    COPY_PALETTE_EMPTY_TITLE,
    COPY_PALETTE_EMPTY_DESC,
    COPY_PALETTE_FOOTER_NAV,
    COPY_PALETTE_FOOTER_EXEC,
    COPY_PALETTE_FOOTER_CLOSE,
    COPY_PALETTE_FOOTER_PREFIX,
    COPY_CHEATSHEET_TITLE,
    COPY_CHEATSHEET_SUBTITLE,
    COPY_CHEATSHEET_SEARCH_PLACEHOLDER,
    COPY_CHEATSHEET_EMPTY,
    COPY_CHEATSHEET_FOOTER_HINT,
    COPY_CMD_OPEN_PALETTE,
    COPY_CMD_OPEN_PALETTE_DESC,
    COPY_CMD_OPEN_CHEATSHEET,
    COPY_CMD_OPEN_CHEATSHEET_DESC,
    COPY_CMD_TOGGLE_THEME,
    COPY_CMD_TOGGLE_THEME_DESC,
    COPY_CMD_TOGGLE_BOTTOM_DRAWER,
    COPY_CMD_TOGGLE_BOTTOM_DRAWER_DESC,
    COPY_CMD_TOGGLE_RIGHT_INSPECTOR,
    COPY_CMD_TOGGLE_RIGHT_INSPECTOR_DESC,
    COPY_CMD_TOGGLE_TEMPO_TRACK,
    COPY_CMD_TOGGLE_TEMPO_TRACK_DESC,
    COPY_CMD_OPEN_PRESET_BROWSER,
    COPY_CMD_OPEN_PRESET_BROWSER_DESC,
    COPY_CMD_OPEN_MASTERING_RACK,
    COPY_CMD_OPEN_MASTERING_RACK_DESC,
    COPY_CMD_OPEN_SAMPLER_MATRIX,
    COPY_CMD_OPEN_SAMPLER_MATRIX_DESC,
    COPY_CMD_OPEN_PERF_EXPORT,
    COPY_CMD_OPEN_PERF_EXPORT_DESC,
    COPY_CMD_OPEN_HARDWARE_PREFS,
    COPY_CMD_OPEN_HARDWARE_PREFS_DESC,
    COPY_CMD_OPEN_PROJECT_ARCHIVE,
    COPY_CMD_OPEN_PROJECT_ARCHIVE_DESC,
    COPY_CMD_OPEN_ASSET_RELOCATOR,
    COPY_CMD_OPEN_ASSET_RELOCATOR_DESC,
    COPY_CMD_OPEN_STREAMING_DELIVERY,
    COPY_CMD_OPEN_STREAMING_DELIVERY_DESC,
    COPY_CMD_OPEN_COLLAB_REVIEW,
    COPY_CMD_OPEN_COLLAB_REVIEW_DESC,
    COPY_SUBTITLE_TRANSPORT,
    COPY_SUBTITLE_EDITING,
    COPY_SUBTITLE_VIEW,
    COPY_SUBTITLE_PROJECT,
    COPY_SUBTITLE_TRACK_JUMP,
    COPY_SUBTITLE_TRACK_MUTE,
    COPY_SUBTITLE_TRACK_SOLO,
    COPY_SUBTITLE_PRESET_LOAD,
    COPY_TRACK_STATE_ACTIVE,
    COPY_TRACK_STATE_MUTED,
    COPY_TRACK_STATE_SOLO,
    COPY_PRESET_KIND_SYNTH,
    COPY_PRESET_KIND_DRUM,
    COPY_PRESET_KIND_MASTERING,
    COPY_STATUS_READY,
    COPY_STATUS_PALETTE_OPENED,
    COPY_STATUS_CHEATSHEET_OPENED,
    COPY_STATUS_CLOSED,
    COPY_STATUS_EXECUTED,
    COPY_ACC_PALETTE_DIALOG,
    COPY_ACC_PALETTE_SEARCH,
    COPY_ACC_PALETTE_LIST,
    COPY_ACC_CHEATSHEET_DIALOG,
    COPY_ACC_CHEATSHEET_SEARCH,
    COPY_ACC_CHEATSHEET_LIST,
];
