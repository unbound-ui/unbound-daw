use crate::views::session_launch_inspector_ui::state::{
    ClipLaunchModeOption, ClipPlaybackStatus, FollowActionKind, LaunchQuantizeOption,
    PhaseLockStatus,
};

pub const COPY_PANEL_TITLE: &str = "现场片段发射检视与演出工作台";
pub const COPY_ACC_ROOT: &str = "现场片段发射检视器、全局演出控制栏、演出曲目表与编曲录制主面板";
pub const COPY_ACC_CANVAS: &str =
    "片段发射属性、敲击定速锁相、演出曲目队列、快照槽位与编曲烘焙画布";

pub const COPY_SECTION_GLOBAL_QUANTIZE: &str = "全局量化网格";
pub const COPY_BTN_TAP_TEMPO: &str = "敲击定速";
pub const COPY_LABEL_PHASE_LOCKED: &str = "相位已锁定";
pub const COPY_LABEL_PHASE_TRACKING: &str = "相位追踪中";
pub const COPY_LABEL_PHASE_UNLOCKED: &str = "相位未锁定";

pub const COPY_SECTION_INSPECTOR: &str = "选中片段发射检视器";
pub const COPY_SECTION_INSPECTOR_HINT: &str =
    "独立量化覆盖 · 四种发射模式 · 连奏锁相与双分支跟随动作";
pub const COPY_LABEL_QUANTIZE_OVERRIDE: &str = "发射量化覆盖";
pub const COPY_LABEL_LAUNCH_MODE: &str = "发射模式";
pub const COPY_LABEL_LEGATO: &str = "连奏锁相切换";
pub const COPY_LABEL_LEGATO_ON: &str = "连奏已开启 · 保持当前循环相位无缝接续";
pub const COPY_LABEL_LEGATO_OFF: &str = "连奏已关闭 · 每次发射从片段起点重播";
pub const COPY_LABEL_FOLLOW_ACTIONS: &str = "双分支跟随动作";
pub const COPY_LABEL_FOLLOW_ON: &str = "跟随已启用";
pub const COPY_LABEL_FOLLOW_OFF: &str = "跟随未启用";
pub const COPY_LABEL_FOLLOW_TIMING: &str = "触发时机";
pub const COPY_LABEL_BRANCH_A: &str = "分支甲";
pub const COPY_LABEL_BRANCH_B: &str = "分支乙";
pub const COPY_LABEL_PROBABILITY_BAR: &str = "甲乙概率占比";

pub const COPY_QUANTIZE_GLOBAL: &str = "跟随全局";
pub const COPY_QUANTIZE_NONE: &str = "无量化";
pub const COPY_QUANTIZE_1_16: &str = "十六分音符";
pub const COPY_QUANTIZE_1_8: &str = "八分音符";
pub const COPY_QUANTIZE_1_4: &str = "四分音符";
pub const COPY_QUANTIZE_1_2: &str = "二分音符";
pub const COPY_QUANTIZE_1_BAR: &str = "一小节";
pub const COPY_QUANTIZE_2_BAR: &str = "二小节";
pub const COPY_QUANTIZE_4_BAR: &str = "四小节";
pub const COPY_QUANTIZE_8_BAR: &str = "八小节";

pub const COPY_MODE_TRIGGER: &str = "触发播放";
pub const COPY_MODE_GATE: &str = "按住门控";
pub const COPY_MODE_TOGGLE: &str = "启停切换";
pub const COPY_MODE_REPEAT: &str = "量化重击";

pub const COPY_MODE_HINT_TRIGGER: &str = "按下即按量化网格发射并持续循环播放";
pub const COPY_MODE_HINT_GATE: &str = "按下发射播放，松开按键后按网格停止";
pub const COPY_MODE_HINT_TOGGLE: &str = "首次按下发射，再次按下平滑停止该片段";
pub const COPY_MODE_HINT_REPEAT: &str = "按住期间按量化步进连续重触发片段起始";

pub const COPY_FOLLOW_NONE: &str = "无动作";
pub const COPY_FOLLOW_STOP: &str = "停止轨道";
pub const COPY_FOLLOW_PLAY_AGAIN: &str = "重播当前";
pub const COPY_FOLLOW_PREV: &str = "上一片段";
pub const COPY_FOLLOW_NEXT: &str = "下一片段";
pub const COPY_FOLLOW_FIRST: &str = "首个片段";
pub const COPY_FOLLOW_LAST: &str = "末个片段";
pub const COPY_FOLLOW_ANY: &str = "任意片段";
pub const COPY_FOLLOW_OTHER: &str = "其他片段";
pub const COPY_FOLLOW_JUMP_SCENE: &str = "跳转场景";

pub const COPY_PLAYBACK_STOPPED: &str = "已停止";
pub const COPY_PLAYBACK_QUEUED: &str = "量化排队";
pub const COPY_PLAYBACK_PLAYING: &str = "播放中";

pub const COPY_SECTION_SETLIST: &str = "演出曲目队列";
pub const COPY_SECTION_SETLIST_HINT: &str = "按曲目切换场景区间、目标速度与现场提示";
pub const COPY_BTN_PREV_SONG: &str = "上一曲";
pub const COPY_BTN_NEXT_SONG: &str = "下一曲";
pub const COPY_BADGE_ACTIVE_SONG: &str = "当前演出";

pub const COPY_SECTION_SNAPSHOTS: &str = "演出快照槽位";
pub const COPY_BTN_SAVE_SNAPSHOT: &str = "保存快照";
pub const COPY_BTN_RECALL_SNAPSHOT: &str = "恢复快照";
pub const COPY_SNAPSHOT_EMPTY: &str = "空白槽位";

pub const COPY_SECTION_ARRANGEMENT: &str = "编曲录制与烘焙工具栏";
pub const COPY_BTN_REC_ON: &str = "正在录制演出";
pub const COPY_BTN_REC_OFF: &str = "开启现场录制";
pub const COPY_BTN_BAKE: &str = "一键烘焙至编曲轨";
pub const COPY_BTN_ROLLBACK: &str = "一键回滚编曲";
pub const COPY_BADGE_ROLLBACK_READY: &str = "支持无损回滚";
pub const COPY_BADGE_ROLLBACK_NONE: &str = "暂无回滚记录";

pub const COPY_TRACK_NAME_DEFAULT: &str = "主合成琶音";
pub const COPY_CLIP_NAME_DEFAULT: &str = "副歌分解主奏";

pub const COPY_SETLIST_TITLE_0: &str = "开场序曲 · 霓虹地平线";
pub const COPY_SETLIST_TITLE_1: &str = "脉冲节拍 · 午夜高速";
pub const COPY_SETLIST_TITLE_2: &str = "漫游星空 · 三拍间奏";
pub const COPY_SETLIST_TITLE_3: &str = "巅峰释放 · 全频齐奏";
pub const COPY_SETLIST_TITLE_4: &str = "回声微光 · 抒情段落";
pub const COPY_SETLIST_TITLE_5: &str = "终章返场 · 曙光重燃";

pub const COPY_SETLIST_NOTE_0: &str = "四小节铺底后切入主鼓组，连奏衔接";
pub const COPY_SETLIST_NOTE_1: &str = "高频滤波器渐开，双分支进入高潮段";
pub const COPY_SETLIST_NOTE_2: &str = "三四拍弦乐铺垫，手动敲击对齐呼吸";
pub const COPY_SETLIST_NOTE_3: &str = "全轨满载发射，留意低频总轨动态";
pub const COPY_SETLIST_NOTE_4: &str = "六八拍缓入，仅保留电钢琴与人声";
pub const COPY_SETLIST_NOTE_5: &str = "返场大合唱段落，结束后烘焙整场编曲";

pub const COPY_SNAPSHOT_NAME_0: &str = "主歌氛围";
pub const COPY_SNAPSHOT_NAME_1: &str = "高潮全开";
pub const COPY_SNAPSHOT_NAME_2: &str = "过门衰减";
pub const COPY_SNAPSHOT_NAME_3: &str = "备用槽位";

pub const COPY_STATUS_READY: &str = "现场工作台就绪 · 相位锁定稳定，可随时触发编曲烘焙";
pub const COPY_STATUS_QUANTIZE_UPDATED: &str = "已更新量化网格设置并同步下一发射边界";
pub const COPY_STATUS_TAP_UPDATED: &str = "已根据敲击间隔平滑更新实时速度与节拍相位";
pub const COPY_STATUS_PHASE_LOCK_TOGGLED: &str = "已切换节拍相位锁定牵引状态";
pub const COPY_STATUS_MODE_UPDATED: &str = "已切换选中片段的发射触发模式";
pub const COPY_STATUS_LEGATO_ENABLED: &str = "已开启连奏锁相，切段将保持循环相位无缝接续";
pub const COPY_STATUS_LEGATO_DISABLED: &str = "已关闭连奏锁相，切段将从片段起点重新播放";
pub const COPY_STATUS_FOLLOW_UPDATED: &str = "已更新双分支跟随动作参数与概率配比";
pub const COPY_STATUS_SETLIST_SWITCHED: &str = "已切换演出曲目并同步目标速度与拍号";
pub const COPY_STATUS_SNAPSHOT_SAVED: &str = "已将当前现场矩阵状态保存至演出快照槽位";
pub const COPY_STATUS_SNAPSHOT_RECALLED: &str = "已无损恢复所选演出快照槽位";
pub const COPY_STATUS_REC_STARTED: &str = "已开启现场演奏事件流捕获，实时记录全部片段段落";
pub const COPY_STATUS_REC_STOPPED: &str = "已暂停现场演奏录制，可立即烘焙至编曲轨";
pub const COPY_STATUS_BAKED: &str = "已将捕获的现场片段段落确定性烘焙至编曲时间轴";
pub const COPY_STATUS_ROLLED_BACK: &str = "已一键回滚最近一次编曲烘焙，工程轨道零残留";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_SECTION_GLOBAL_QUANTIZE,
    COPY_BTN_TAP_TEMPO,
    COPY_LABEL_PHASE_LOCKED,
    COPY_LABEL_PHASE_TRACKING,
    COPY_LABEL_PHASE_UNLOCKED,
    COPY_SECTION_INSPECTOR,
    COPY_SECTION_INSPECTOR_HINT,
    COPY_LABEL_QUANTIZE_OVERRIDE,
    COPY_LABEL_LAUNCH_MODE,
    COPY_LABEL_LEGATO,
    COPY_LABEL_LEGATO_ON,
    COPY_LABEL_LEGATO_OFF,
    COPY_LABEL_FOLLOW_ACTIONS,
    COPY_LABEL_FOLLOW_ON,
    COPY_LABEL_FOLLOW_OFF,
    COPY_LABEL_FOLLOW_TIMING,
    COPY_LABEL_BRANCH_A,
    COPY_LABEL_BRANCH_B,
    COPY_LABEL_PROBABILITY_BAR,
    COPY_QUANTIZE_GLOBAL,
    COPY_QUANTIZE_NONE,
    COPY_QUANTIZE_1_16,
    COPY_QUANTIZE_1_8,
    COPY_QUANTIZE_1_4,
    COPY_QUANTIZE_1_2,
    COPY_QUANTIZE_1_BAR,
    COPY_QUANTIZE_2_BAR,
    COPY_QUANTIZE_4_BAR,
    COPY_QUANTIZE_8_BAR,
    COPY_MODE_TRIGGER,
    COPY_MODE_GATE,
    COPY_MODE_TOGGLE,
    COPY_MODE_REPEAT,
    COPY_MODE_HINT_TRIGGER,
    COPY_MODE_HINT_GATE,
    COPY_MODE_HINT_TOGGLE,
    COPY_MODE_HINT_REPEAT,
    COPY_FOLLOW_NONE,
    COPY_FOLLOW_STOP,
    COPY_FOLLOW_PLAY_AGAIN,
    COPY_FOLLOW_PREV,
    COPY_FOLLOW_NEXT,
    COPY_FOLLOW_FIRST,
    COPY_FOLLOW_LAST,
    COPY_FOLLOW_ANY,
    COPY_FOLLOW_OTHER,
    COPY_FOLLOW_JUMP_SCENE,
    COPY_PLAYBACK_STOPPED,
    COPY_PLAYBACK_QUEUED,
    COPY_PLAYBACK_PLAYING,
    COPY_SECTION_SETLIST,
    COPY_SECTION_SETLIST_HINT,
    COPY_BTN_PREV_SONG,
    COPY_BTN_NEXT_SONG,
    COPY_BADGE_ACTIVE_SONG,
    COPY_SECTION_SNAPSHOTS,
    COPY_BTN_SAVE_SNAPSHOT,
    COPY_BTN_RECALL_SNAPSHOT,
    COPY_SNAPSHOT_EMPTY,
    COPY_SECTION_ARRANGEMENT,
    COPY_BTN_REC_ON,
    COPY_BTN_REC_OFF,
    COPY_BTN_BAKE,
    COPY_BTN_ROLLBACK,
    COPY_BADGE_ROLLBACK_READY,
    COPY_BADGE_ROLLBACK_NONE,
    COPY_TRACK_NAME_DEFAULT,
    COPY_CLIP_NAME_DEFAULT,
    COPY_SETLIST_TITLE_0,
    COPY_SETLIST_TITLE_1,
    COPY_SETLIST_TITLE_2,
    COPY_SETLIST_TITLE_3,
    COPY_SETLIST_TITLE_4,
    COPY_SETLIST_TITLE_5,
    COPY_SETLIST_NOTE_0,
    COPY_SETLIST_NOTE_1,
    COPY_SETLIST_NOTE_2,
    COPY_SETLIST_NOTE_3,
    COPY_SETLIST_NOTE_4,
    COPY_SETLIST_NOTE_5,
    COPY_SNAPSHOT_NAME_0,
    COPY_SNAPSHOT_NAME_1,
    COPY_SNAPSHOT_NAME_2,
    COPY_SNAPSHOT_NAME_3,
    COPY_STATUS_READY,
    COPY_STATUS_QUANTIZE_UPDATED,
    COPY_STATUS_TAP_UPDATED,
    COPY_STATUS_PHASE_LOCK_TOGGLED,
    COPY_STATUS_MODE_UPDATED,
    COPY_STATUS_LEGATO_ENABLED,
    COPY_STATUS_LEGATO_DISABLED,
    COPY_STATUS_FOLLOW_UPDATED,
    COPY_STATUS_SETLIST_SWITCHED,
    COPY_STATUS_SNAPSHOT_SAVED,
    COPY_STATUS_SNAPSHOT_RECALLED,
    COPY_STATUS_REC_STARTED,
    COPY_STATUS_REC_STOPPED,
    COPY_STATUS_BAKED,
    COPY_STATUS_ROLLED_BACK,
];

#[must_use]
pub const fn quantize_label(option: LaunchQuantizeOption) -> &'static str {
    match option {
        LaunchQuantizeOption::Global => COPY_QUANTIZE_GLOBAL,
        LaunchQuantizeOption::None => COPY_QUANTIZE_NONE,
        LaunchQuantizeOption::Sixteenth => COPY_QUANTIZE_1_16,
        LaunchQuantizeOption::Eighth => COPY_QUANTIZE_1_8,
        LaunchQuantizeOption::Quarter => COPY_QUANTIZE_1_4,
        LaunchQuantizeOption::Half => COPY_QUANTIZE_1_2,
        LaunchQuantizeOption::Bar1 => COPY_QUANTIZE_1_BAR,
        LaunchQuantizeOption::Bar2 => COPY_QUANTIZE_2_BAR,
        LaunchQuantizeOption::Bar4 => COPY_QUANTIZE_4_BAR,
        LaunchQuantizeOption::Bar8 => COPY_QUANTIZE_8_BAR,
    }
}

#[must_use]
pub const fn quantize_compact_label(option: LaunchQuantizeOption) -> &'static str {
    match option {
        LaunchQuantizeOption::Global => "全局",
        LaunchQuantizeOption::None => "无",
        LaunchQuantizeOption::Sixteenth => "1/16",
        LaunchQuantizeOption::Eighth => "1/8",
        LaunchQuantizeOption::Quarter => "1/4",
        LaunchQuantizeOption::Half => "1/2",
        LaunchQuantizeOption::Bar1 => "1小节",
        LaunchQuantizeOption::Bar2 => "2小节",
        LaunchQuantizeOption::Bar4 => "4小节",
        LaunchQuantizeOption::Bar8 => "8小节",
    }
}

#[must_use]
pub const fn launch_mode_label(mode: ClipLaunchModeOption) -> &'static str {
    match mode {
        ClipLaunchModeOption::Trigger => COPY_MODE_TRIGGER,
        ClipLaunchModeOption::Gate => COPY_MODE_GATE,
        ClipLaunchModeOption::Toggle => COPY_MODE_TOGGLE,
        ClipLaunchModeOption::Repeat => COPY_MODE_REPEAT,
    }
}

#[must_use]
pub const fn launch_mode_hint(mode: ClipLaunchModeOption) -> &'static str {
    match mode {
        ClipLaunchModeOption::Trigger => COPY_MODE_HINT_TRIGGER,
        ClipLaunchModeOption::Gate => COPY_MODE_HINT_GATE,
        ClipLaunchModeOption::Toggle => COPY_MODE_HINT_TOGGLE,
        ClipLaunchModeOption::Repeat => COPY_MODE_HINT_REPEAT,
    }
}

#[must_use]
pub const fn follow_action_label(kind: FollowActionKind) -> &'static str {
    match kind {
        FollowActionKind::None => COPY_FOLLOW_NONE,
        FollowActionKind::Stop => COPY_FOLLOW_STOP,
        FollowActionKind::PlayAgain => COPY_FOLLOW_PLAY_AGAIN,
        FollowActionKind::Previous => COPY_FOLLOW_PREV,
        FollowActionKind::Next => COPY_FOLLOW_NEXT,
        FollowActionKind::First => COPY_FOLLOW_FIRST,
        FollowActionKind::Last => COPY_FOLLOW_LAST,
        FollowActionKind::Any => COPY_FOLLOW_ANY,
        FollowActionKind::Other => COPY_FOLLOW_OTHER,
        FollowActionKind::JumpScene => COPY_FOLLOW_JUMP_SCENE,
    }
}

#[must_use]
pub const fn playback_status_label(status: ClipPlaybackStatus) -> &'static str {
    match status {
        ClipPlaybackStatus::Stopped => COPY_PLAYBACK_STOPPED,
        ClipPlaybackStatus::Queued => COPY_PLAYBACK_QUEUED,
        ClipPlaybackStatus::Playing => COPY_PLAYBACK_PLAYING,
    }
}

#[must_use]
pub const fn phase_lock_label(status: PhaseLockStatus) -> &'static str {
    match status {
        PhaseLockStatus::Locked => COPY_LABEL_PHASE_LOCKED,
        PhaseLockStatus::Tracking => COPY_LABEL_PHASE_TRACKING,
        PhaseLockStatus::Unlocked => COPY_LABEL_PHASE_UNLOCKED,
    }
}

#[must_use]
pub fn format_bpm_readout(bpm: f32) -> String {
    let v = if bpm.is_finite() {
        bpm.clamp(20.0, 300.0)
    } else {
        120.0
    };
    format!("{v:.1} 拍/分")
}

#[must_use]
pub fn format_time_signature(num: u8, den: u8) -> String {
    format!("{num}/{den} 拍")
}

#[must_use]
pub fn format_tap_count_badge(count: u8) -> String {
    format!("已敲 {count} 次")
}

#[must_use]
pub fn format_phase_error_badge(error_beats: f32, confidence_pct: u8) -> String {
    let v = if error_beats.is_finite() {
        error_beats.clamp(-0.5, 0.5)
    } else {
        0.0
    };
    format!("偏差 {v:+.2} 拍 · 置信 {confidence_pct}%")
}

#[must_use]
pub fn format_clip_coords(track_index: u8, scene_index: u8, loop_bars: u8) -> String {
    format!(
        "轨道 {} · 场景 {} · 循环 {} 小节",
        track_index + 1,
        scene_index + 1,
        loop_bars
    )
}

#[must_use]
pub fn format_follow_timing(bars: u8, beats: u8) -> String {
    format!("{bars} 小节 · {beats} 拍")
}

#[must_use]
pub fn format_branch_target(kind: FollowActionKind, target_scene: u8) -> String {
    if kind == FollowActionKind::JumpScene {
        format!("{} · 场景 {}", follow_action_label(kind), target_scene)
    } else {
        follow_action_label(kind).to_string()
    }
}

#[must_use]
pub fn format_chance_split(chance_a_pct: u8, chance_b_pct: u8) -> String {
    format!("甲 {chance_a_pct}% / 乙 {chance_b_pct}%")
}

#[must_use]
pub fn format_scene_range(start: u8, end: u8) -> String {
    format!("场景 {start}–{end}")
}

#[must_use]
pub fn format_captured_segments(segments: u32, bars: u32) -> String {
    format!("已捕获 {segments} 个片段段落 · 共 {bars} 小节")
}

#[must_use]
pub fn format_snapshot_meta(occupied: bool, clips: u8, bpm: f32) -> String {
    if occupied {
        let v = if bpm.is_finite() {
            bpm.clamp(20.0, 300.0)
        } else {
            120.0
        };
        format!("{clips} 活跃片段 · {v:.0} 拍/分")
    } else {
        COPY_SNAPSHOT_EMPTY.to_string()
    }
}
