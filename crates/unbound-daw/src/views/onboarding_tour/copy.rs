use super::types::{AudioDeviceCheckStatus, OnboardingLessonId, QuickStartChoice, TourAnchorId};

pub const COPY_TOUR_HEADER_TITLE: &str = "首次启动上手向导";
pub const COPY_TOUR_HEADER_SUBTITLE: &str = "60 秒完成设备自检、创建首个工程并熟悉核心工作区";
pub const COPY_TOUR_NON_BLOCKING_HINT: &str = "导览全程不阻断键盘快捷键与走带播放";

pub const COPY_BTN_BACK: &str = "上一步";
pub const COPY_BTN_NEXT: &str = "下一步";
pub const COPY_BTN_FINISH: &str = "完成导览";
pub const COPY_BTN_SKIP_STEP: &str = "跳过此步";
pub const COPY_BTN_DISMISS: &str = "跳过导览";
pub const COPY_BTN_REPLAY: &str = "重播导览";
pub const COPY_BTN_RESUME: &str = "继续导览";
pub const COPY_BTN_PAUSE: &str = "暂时收起";
pub const COPY_BTN_RUN_AUDIO_CHECK: &str = "检测音频设备";
pub const COPY_BTN_TEST_TONE: &str = "播放 440 Hz 校准试音";
pub const COPY_BTN_SPOTLIGHT_ON: &str = "聚光灯已开启";
pub const COPY_BTN_SPOTLIGHT_OFF: &str = "聚光灯已暂停";

pub const COPY_SECTION_AUDIO_CHECK_TITLE: &str = "音频设备快速自检";
pub const COPY_SECTION_AUDIO_CHECK_SUBTITLE: &str = "确认监听输出正常，再开始你的第一首作品";
pub const COPY_SECTION_QUICKSTART_TITLE: &str = "选择你的起步方式";
pub const COPY_SECTION_QUICKSTART_SUBTITLE: &str = "加载内置示范曲即刻试听，或从空白工程自由起草";
pub const COPY_SECTION_ACTION_TITLE: &str = "当前体验动作";
pub const COPY_SECTION_SPOTLIGHT_TITLE: &str = "工作区聚焦指引";

pub const COPY_STATUS_COMPLETED_BANNER: &str = "你已完成首次上手导览，随时可从此处重新回看";
pub const COPY_STATUS_DISMISSED_BANNER: &str = "已静默跳过新手导览，随时可一键重新开启";
pub const COPY_STATUS_PAUSED_BANNER: &str = "上手导览已暂停，点击即可从上次进度继续";
pub const COPY_STATUS_AUDIO_READY: &str = "音频输出就绪，可立即试听";
pub const COPY_STATUS_AUDIO_CHECKING: &str = "正在探测本机音频输出通道";
pub const COPY_STATUS_AUDIO_PENDING: &str = "尚未执行音频输出检测";
pub const COPY_STATUS_AUDIO_FALLBACK: &str = "已切换静音兼容模式，可稍后在偏好设置中重新选择声卡";
pub const COPY_STATUS_TONE_PLAYED: &str = "已发送 440 Hz 校准试音信号";
pub const COPY_STATUS_STEP_DONE: &str = "本步已完成";
pub const COPY_STATUS_STEP_PENDING: &str = "等待体验或直接点击下一步";

pub const COPY_ACC_TOUR_ROOT: &str = "首次启动交互式上手向导";
pub const COPY_ACC_PROGRESS_PILL: &str = "导览进度与课程切换栏";
pub const COPY_ACC_COACH_CARD: &str = "当前步骤指引卡片";
pub const COPY_ACC_SPOTLIGHT_CANVAS: &str = "工作区高亮聚光灯遮罩画布";
pub const COPY_ACC_AUDIO_CARD: &str = "音频设备快速自检卡片";
pub const COPY_ACC_QUICKSTART_CARD: &str = "快速起步工程选择卡片";

pub const COPY_LESSON_QUICKSTART_TITLE: &str = "快速上手";
pub const COPY_LESSON_QUICKSTART_SUBTITLE: &str = "设备自检、示范曲加载与核心界面 5 步导览";
pub const COPY_LESSON_MELODY_TITLE: &str = "旋律与乐器";
pub const COPY_LESSON_MELODY_SUBTITLE: &str = "钢琴卷帘音符绘制、力度塑形与音色调节";
pub const COPY_LESSON_MIX_TITLE: &str = "混音与导出";
pub const COPY_LESSON_MIX_SUBTITLE: &str = "推子平衡、静音独奏对比与母带音频交付";

pub const COPY_QS_DEMO_NEON: &str = "示范曲：霓虹夜行";
pub const COPY_QS_DEMO_NEON_DESC: &str = "124 BPM · 合成器浪潮 · 适合体验走带与多轨混音";
pub const COPY_QS_DEMO_LOFI: &str = "示范曲：晨雨微醺";
pub const COPY_QS_DEMO_LOFI_DESC: &str = "86 BPM · 舒缓节拍 · 适合体验钢琴卷帘与柔和音色";
pub const COPY_QS_BLANK: &str = "新建空白工程";
pub const COPY_QS_BLANK_DESC: &str = "120 BPM · 4/4 拍 · 从零开始搭建你的编曲";
pub const COPY_QS_TEMPLATE_BEAT: &str = "节拍起步模板";
pub const COPY_QS_TEMPLATE_BEAT_DESC: &str = "预置鼓组、贝斯与和弦轨道，打开即可创作";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_TOUR_HEADER_TITLE,
    COPY_TOUR_HEADER_SUBTITLE,
    COPY_TOUR_NON_BLOCKING_HINT,
    COPY_BTN_BACK,
    COPY_BTN_NEXT,
    COPY_BTN_FINISH,
    COPY_BTN_SKIP_STEP,
    COPY_BTN_DISMISS,
    COPY_BTN_REPLAY,
    COPY_BTN_RESUME,
    COPY_BTN_PAUSE,
    COPY_BTN_RUN_AUDIO_CHECK,
    COPY_BTN_TEST_TONE,
    COPY_BTN_SPOTLIGHT_ON,
    COPY_BTN_SPOTLIGHT_OFF,
    COPY_SECTION_AUDIO_CHECK_TITLE,
    COPY_SECTION_AUDIO_CHECK_SUBTITLE,
    COPY_SECTION_QUICKSTART_TITLE,
    COPY_SECTION_QUICKSTART_SUBTITLE,
    COPY_SECTION_ACTION_TITLE,
    COPY_SECTION_SPOTLIGHT_TITLE,
    COPY_STATUS_COMPLETED_BANNER,
    COPY_STATUS_DISMISSED_BANNER,
    COPY_STATUS_PAUSED_BANNER,
    COPY_STATUS_AUDIO_READY,
    COPY_STATUS_AUDIO_CHECKING,
    COPY_STATUS_AUDIO_PENDING,
    COPY_STATUS_AUDIO_FALLBACK,
    COPY_STATUS_TONE_PLAYED,
    COPY_STATUS_STEP_DONE,
    COPY_STATUS_STEP_PENDING,
    COPY_ACC_TOUR_ROOT,
    COPY_ACC_PROGRESS_PILL,
    COPY_ACC_COACH_CARD,
    COPY_ACC_SPOTLIGHT_CANVAS,
    COPY_ACC_AUDIO_CARD,
    COPY_ACC_QUICKSTART_CARD,
    COPY_LESSON_QUICKSTART_TITLE,
    COPY_LESSON_QUICKSTART_SUBTITLE,
    COPY_LESSON_MELODY_TITLE,
    COPY_LESSON_MELODY_SUBTITLE,
    COPY_LESSON_MIX_TITLE,
    COPY_LESSON_MIX_SUBTITLE,
    COPY_QS_DEMO_NEON,
    COPY_QS_DEMO_NEON_DESC,
    COPY_QS_DEMO_LOFI,
    COPY_QS_DEMO_LOFI_DESC,
    COPY_QS_BLANK,
    COPY_QS_BLANK_DESC,
    COPY_QS_TEMPLATE_BEAT,
    COPY_QS_TEMPLATE_BEAT_DESC,
];

pub const fn lesson_title(lesson_id: OnboardingLessonId) -> &'static str {
    match lesson_id {
        OnboardingLessonId::QuickStartBeat => COPY_LESSON_QUICKSTART_TITLE,
        OnboardingLessonId::MelodyAndInstruments => COPY_LESSON_MELODY_TITLE,
        OnboardingLessonId::MixingAndExport => COPY_LESSON_MIX_TITLE,
    }
}

pub const fn anchor_label(anchor: TourAnchorId) -> &'static str {
    match anchor {
        TourAnchorId::AudioDeviceCheck => "音频设备自检区",
        TourAnchorId::QuickStartCard => "工程起步选择区",
        TourAnchorId::TransportBar => "顶部走带与速度栏",
        TourAnchorId::TrackList => "多轨编排轨道区",
        TourAnchorId::PianoRollEditor => "钢琴卷帘编辑器",
        TourAnchorId::InstrumentRack => "内置乐器与效果区",
        TourAnchorId::MixerConsole => "底部调音台通道区",
        TourAnchorId::ExportMaster => "母带音频导出入口",
    }
}

pub const fn audio_status_label(status: AudioDeviceCheckStatus) -> &'static str {
    match status {
        AudioDeviceCheckStatus::Pending => COPY_STATUS_AUDIO_PENDING,
        AudioDeviceCheckStatus::Checking => COPY_STATUS_AUDIO_CHECKING,
        AudioDeviceCheckStatus::Ready => COPY_STATUS_AUDIO_READY,
        AudioDeviceCheckStatus::FallbackNotice => COPY_STATUS_AUDIO_FALLBACK,
    }
}

pub const fn quick_start_title(choice: QuickStartChoice) -> &'static str {
    match choice {
        QuickStartChoice::LoadDemoNeonNightDrive => COPY_QS_DEMO_NEON,
        QuickStartChoice::LoadDemoMorningRainLofi => COPY_QS_DEMO_LOFI,
        QuickStartChoice::CreateBlankProject => COPY_QS_BLANK,
        QuickStartChoice::OpenTemplateBeat => COPY_QS_TEMPLATE_BEAT,
    }
}

pub const fn quick_start_desc(choice: QuickStartChoice) -> &'static str {
    match choice {
        QuickStartChoice::LoadDemoNeonNightDrive => COPY_QS_DEMO_NEON_DESC,
        QuickStartChoice::LoadDemoMorningRainLofi => COPY_QS_DEMO_LOFI_DESC,
        QuickStartChoice::CreateBlankProject => COPY_QS_BLANK_DESC,
        QuickStartChoice::OpenTemplateBeat => COPY_QS_TEMPLATE_BEAT_DESC,
    }
}

pub fn format_step_counter(current_zero_based: usize, total: usize) -> String {
    format!("步骤 {} / {}", current_zero_based + 1, total.max(1))
}

pub fn format_estimated_seconds(seconds: u16) -> String {
    format!("约 {seconds} 秒")
}

pub fn format_audio_summary(sample_rate_hz: u32, buffer_frames: u32, latency_ms: f32) -> String {
    format!("{sample_rate_hz} Hz · {buffer_frames} 帧缓冲 · 往返约 {latency_ms:.1} ms")
}

pub fn format_completion_summary(done: usize, total: usize) -> String {
    format!("已完成 {done} / {total} 步")
}
