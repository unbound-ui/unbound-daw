pub const COPY_PANEL_TITLE: &str = "全键盘焦点导航图";
pub const COPY_PANEL_SUBTITLE: &str = "八大工作区循环跳转、模态焦点保护与高可见焦点环";
pub const COPY_PANEL_SEMANTIC_NAME: &str = "全键盘焦点导航与区域跳转诊断视图";
pub const COPY_CANVAS_SEMANTIC_NAME: &str = "八大工作区焦点拓扑画布";

pub const COPY_ZONE_TRANSPORT: &str = "走带栏";
pub const COPY_ZONE_BROWSER: &str = "素材浏览器";
pub const COPY_ZONE_TRACK_LIST: &str = "轨道头";
pub const COPY_ZONE_TIMELINE: &str = "时间轴";
pub const COPY_ZONE_PIANO_ROLL: &str = "钢琴卷帘";
pub const COPY_ZONE_MIXER: &str = "混音台";
pub const COPY_ZONE_BOTTOM_DRAWER: &str = "底部抽屉";
pub const COPY_ZONE_INSPECTOR: &str = "右侧检查器";

pub const COPY_ROLE_BUTTON: &str = "按钮";
pub const COPY_ROLE_TOGGLE: &str = "开关";
pub const COPY_ROLE_SLIDER: &str = "数值调节";
pub const COPY_ROLE_TEXT_INPUT: &str = "文本输入";
pub const COPY_ROLE_GRID_CELL: &str = "网格项";
pub const COPY_ROLE_LIST_ITEM: &str = "列表项";
pub const COPY_ROLE_TAB: &str = "页签";
pub const COPY_ROLE_MENU_ITEM: &str = "菜单项";

pub const COPY_CTRL_PLAY_PAUSE: &str = "播放与暂停";
pub const COPY_CTRL_STOP: &str = "停止走带";
pub const COPY_CTRL_LOOP: &str = "循环开关";
pub const COPY_CTRL_RECORD: &str = "录制开关";
pub const COPY_CTRL_BPM_INPUT: &str = "速度数值输入";

pub const COPY_CTRL_BROWSER_SEARCH: &str = "素材检索输入";
pub const COPY_CTRL_BROWSER_SYNTH: &str = "合成音色目录";
pub const COPY_CTRL_BROWSER_DRUMS: &str = "鼓组采样目录";

pub const COPY_CTRL_TRACK1_MUTE: &str = "主旋律轨静音";
pub const COPY_CTRL_TRACK1_SOLO: &str = "主旋律轨独奏";
pub const COPY_CTRL_TRACK2_MUTE: &str = "鼓组轨静音";
pub const COPY_CTRL_TRACK2_SOLO: &str = "鼓组轨独奏";

pub const COPY_CTRL_TIMELINE_CLIP1: &str = "前奏片段";
pub const COPY_CTRL_TIMELINE_CLIP2: &str = "副歌片段";
pub const COPY_CTRL_TIMELINE_LOOP_RANGE: &str = "循环区间";
pub const COPY_CTRL_TIMELINE_PLAYHEAD: &str = "播放头定位";

pub const COPY_CTRL_PIANO_NOTE1: &str = "中央音符一";
pub const COPY_CTRL_PIANO_NOTE2: &str = "和声音符二";
pub const COPY_CTRL_PIANO_VELOCITY: &str = "音符力度调节";
pub const COPY_CTRL_PIANO_QUANTIZE: &str = "节拍吸附开关";

pub const COPY_CTRL_MIXER_CH1_FADER: &str = "主旋律推子";
pub const COPY_CTRL_MIXER_CH1_PAN: &str = "主旋律声像";
pub const COPY_CTRL_MIXER_MASTER_FADER: &str = "主总线推子";
pub const COPY_CTRL_MIXER_MONITOR: &str = "监听开关";

pub const COPY_CTRL_DRAWER_ARRANGE: &str = "编曲页签";
pub const COPY_CTRL_DRAWER_MIX: &str = "混音页签";
pub const COPY_CTRL_DRAWER_SOUND: &str = "音色页签";
pub const COPY_CTRL_DRAWER_MASTER: &str = "母带页签";

pub const COPY_CTRL_INSPECTOR_NAME: &str = "轨道名称输入";
pub const COPY_CTRL_INSPECTOR_GAIN: &str = "输入增益微调";
pub const COPY_CTRL_INSPECTOR_PAN: &str = "声像平衡微调";
pub const COPY_CTRL_INSPECTOR_BYPASS: &str = "效果旁通开关";

pub const COPY_BADGE_ACTIVE_ZONE: &str = "当前工作区";
pub const COPY_BADGE_ACTIVE_NODE: &str = "当前焦点";
pub const COPY_BADGE_MODAL_LOCKED: &str = "弹窗焦点已锁定";
pub const COPY_BADGE_TEXT_GUARD: &str = "输入保护已开启";
pub const COPY_BADGE_NORMAL_MODE: &str = "全键盘导航就绪";
pub const COPY_BADGE_THEME_PREFIX: &str = "主题";
pub const COPY_BANNER_IDLE: &str = "使用区域切换键、顺序遍历键与方向键可在八大工作区间无鼠标操作";

pub const COPY_HINT_COLLAPSED: &str = "已收起";
pub const COPY_HINT_MODAL_ESC: &str = "按返回键退出弹窗并恢复原焦点";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_PANEL_SEMANTIC_NAME,
    COPY_CANVAS_SEMANTIC_NAME,
    COPY_ZONE_TRANSPORT,
    COPY_ZONE_BROWSER,
    COPY_ZONE_TRACK_LIST,
    COPY_ZONE_TIMELINE,
    COPY_ZONE_PIANO_ROLL,
    COPY_ZONE_MIXER,
    COPY_ZONE_BOTTOM_DRAWER,
    COPY_ZONE_INSPECTOR,
    COPY_ROLE_BUTTON,
    COPY_ROLE_TOGGLE,
    COPY_ROLE_SLIDER,
    COPY_ROLE_TEXT_INPUT,
    COPY_ROLE_GRID_CELL,
    COPY_ROLE_LIST_ITEM,
    COPY_ROLE_TAB,
    COPY_ROLE_MENU_ITEM,
    COPY_CTRL_PLAY_PAUSE,
    COPY_CTRL_STOP,
    COPY_CTRL_LOOP,
    COPY_CTRL_RECORD,
    COPY_CTRL_BPM_INPUT,
    COPY_CTRL_BROWSER_SEARCH,
    COPY_CTRL_BROWSER_SYNTH,
    COPY_CTRL_BROWSER_DRUMS,
    COPY_CTRL_TRACK1_MUTE,
    COPY_CTRL_TRACK1_SOLO,
    COPY_CTRL_TRACK2_MUTE,
    COPY_CTRL_TRACK2_SOLO,
    COPY_CTRL_TIMELINE_CLIP1,
    COPY_CTRL_TIMELINE_CLIP2,
    COPY_CTRL_TIMELINE_LOOP_RANGE,
    COPY_CTRL_TIMELINE_PLAYHEAD,
    COPY_CTRL_PIANO_NOTE1,
    COPY_CTRL_PIANO_NOTE2,
    COPY_CTRL_PIANO_VELOCITY,
    COPY_CTRL_PIANO_QUANTIZE,
    COPY_CTRL_MIXER_CH1_FADER,
    COPY_CTRL_MIXER_CH1_PAN,
    COPY_CTRL_MIXER_MASTER_FADER,
    COPY_CTRL_MIXER_MONITOR,
    COPY_CTRL_DRAWER_ARRANGE,
    COPY_CTRL_DRAWER_MIX,
    COPY_CTRL_DRAWER_SOUND,
    COPY_CTRL_DRAWER_MASTER,
    COPY_CTRL_INSPECTOR_NAME,
    COPY_CTRL_INSPECTOR_GAIN,
    COPY_CTRL_INSPECTOR_PAN,
    COPY_CTRL_INSPECTOR_BYPASS,
    COPY_BADGE_ACTIVE_ZONE,
    COPY_BADGE_ACTIVE_NODE,
    COPY_BADGE_MODAL_LOCKED,
    COPY_BADGE_TEXT_GUARD,
    COPY_BADGE_NORMAL_MODE,
    COPY_BADGE_THEME_PREFIX,
    COPY_BANNER_IDLE,
    COPY_HINT_COLLAPSED,
    COPY_HINT_MODAL_ESC,
];
