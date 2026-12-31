use std::collections::BTreeMap;

use super::copy::{
    COPY_LESSON_MELODY_SUBTITLE, COPY_LESSON_MELODY_TITLE, COPY_LESSON_MIX_SUBTITLE,
    COPY_LESSON_MIX_TITLE, COPY_LESSON_QUICKSTART_SUBTITLE, COPY_LESSON_QUICKSTART_TITLE,
};
use super::types::{
    AnchorBoundsMap, OnboardingLesson, OnboardingLessonId, SpotlightRect, StepCompletionEvent,
    TourAnchorId, TourStep,
};

pub fn build_builtin_lessons() -> Vec<OnboardingLesson> {
    vec![
        OnboardingLesson {
            id: OnboardingLessonId::QuickStartBeat,
            title: COPY_LESSON_QUICKSTART_TITLE,
            subtitle: COPY_LESSON_QUICKSTART_SUBTITLE,
            recommended_demo: "霓虹夜行",
            steps: vec![
                TourStep {
                    id: "daw_onboarding_qs_01_audio",
                    lesson_id: OnboardingLessonId::QuickStartBeat,
                    step_index: 0,
                    anchor: TourAnchorId::AudioDeviceCheck,
                    title: "欢迎使用！先做一次音频设备自检",
                    description: "确认当前输出设备、采样率与缓冲延迟处于健康状态，并点击校准试音确保耳机或音箱能够正常发声。",
                    action_hint: "点击下方「检测音频设备」或「播放 440 Hz 校准试音」",
                    shortcut_hint: "无需快捷键 · 随时可在硬件偏好中切换声卡",
                    completion_event: StepCompletionEvent::AudioCheckPassed,
                    skippable: true,
                    estimated_seconds: 12,
                },
                TourStep {
                    id: "daw_onboarding_qs_02_project",
                    lesson_id: OnboardingLessonId::QuickStartBeat,
                    step_index: 1,
                    anchor: TourAnchorId::QuickStartCard,
                    title: "选择起步模板或加载示范工程",
                    description: "推荐先打开内置示范曲「霓虹夜行」体验完整多轨编排，也可以直接创建空白工程或节拍模板开始自由创作。",
                    action_hint: "任选一张起步卡片即可立即进入编曲界面",
                    shortcut_hint: "支持随时返回欢迎页切换其他模板",
                    completion_event: StepCompletionEvent::ProjectCreatedOrDemoLoaded,
                    skippable: true,
                    estimated_seconds: 10,
                },
                TourStep {
                    id: "daw_onboarding_qs_03_transport",
                    lesson_id: OnboardingLessonId::QuickStartBeat,
                    step_index: 2,
                    anchor: TourAnchorId::TransportBar,
                    title: "认识走带控制与多轨编排区",
                    description: "顶部走带栏集中了播放、停止、循环与速度调节；下方轨道区可以快速切换静音、独奏并拖拽编排片段。",
                    action_hint: "按下空格键试听当前工程，或调整顶部 BPM 数值",
                    shortcut_hint: "空格 播放/暂停 · L 开启循环",
                    completion_event: StepCompletionEvent::PlaybackStarted,
                    skippable: true,
                    estimated_seconds: 12,
                },
                TourStep {
                    id: "daw_onboarding_qs_04_piano_roll",
                    lesson_id: OnboardingLessonId::QuickStartBeat,
                    step_index: 3,
                    anchor: TourAnchorId::PianoRollEditor,
                    title: "在钢琴卷帘编排旋律并调节乐器",
                    description: "双击任意音符片段即可打开底部钢琴卷帘，绘制或微调音符音高与力度，并实时塑造内置合成器与效果器音色。",
                    action_hint: "在钢琴卷帘中新增或移动一个音符，聆听音色变化",
                    shortcut_hint: "Ctrl+Z 撤销 · 上下方向键移调",
                    completion_event: StepCompletionEvent::NoteEditedInPianoRoll,
                    skippable: true,
                    estimated_seconds: 14,
                },
                TourStep {
                    id: "daw_onboarding_qs_05_mixer_export",
                    lesson_id: OnboardingLessonId::QuickStartBeat,
                    step_index: 4,
                    anchor: TourAnchorId::MixerConsole,
                    title: "调音台平衡各轨电平并导出成品",
                    description: "在调音台拖动通道推子平衡鼓组、贝斯与主旋律音量，确认主输出表不削波后即可点击顶部「导出」生成高品质 WAV 音频。",
                    action_hint: "微调任一通道推子或点击「导出」预览交付选项",
                    shortcut_hint: "Ctrl+Shift+E 快速打开音频导出",
                    completion_event: StepCompletionEvent::ExportOpenedOrCompleted,
                    skippable: true,
                    estimated_seconds: 12,
                },
            ],
        },
        OnboardingLesson {
            id: OnboardingLessonId::MelodyAndInstruments,
            title: COPY_LESSON_MELODY_TITLE,
            subtitle: COPY_LESSON_MELODY_SUBTITLE,
            recommended_demo: "晨雨微醺",
            steps: vec![
                TourStep {
                    id: "daw_onboarding_mel_01_select_track",
                    lesson_id: OnboardingLessonId::MelodyAndInstruments,
                    step_index: 0,
                    anchor: TourAnchorId::TrackList,
                    title: "选中主旋律轨道",
                    description: "在左侧轨道列表中选中想要编辑的乐器轨道，所有后续音符与音色修改都会实时作用于该轨道。",
                    action_hint: "切换主旋律轨的独奏或静音按钮进行对比试听",
                    shortcut_hint: "S 独奏 · M 静音",
                    completion_event: StepCompletionEvent::TrackMuteOrSoloToggled,
                    skippable: true,
                    estimated_seconds: 10,
                },
                TourStep {
                    id: "daw_onboarding_mel_02_tempo",
                    lesson_id: OnboardingLessonId::MelodyAndInstruments,
                    step_index: 1,
                    anchor: TourAnchorId::TransportBar,
                    title: "微调作品速度与律动",
                    description: "合适的速度决定整首作品的氛围。通过走带栏加减速度按钮或直接输入 BPM，可即时感受不同律动。",
                    action_hint: "将当前工程速度微调 2 至 5 BPM",
                    shortcut_hint: "点击 BPM 数值可直接键入目标速度",
                    completion_event: StepCompletionEvent::TempoAdjusted,
                    skippable: true,
                    estimated_seconds: 10,
                },
                TourStep {
                    id: "daw_onboarding_mel_03_draw_note",
                    lesson_id: OnboardingLessonId::MelodyAndInstruments,
                    step_index: 2,
                    anchor: TourAnchorId::PianoRollEditor,
                    title: "在钢琴卷帘写入新乐句",
                    description: "借助节拍吸附网格，在钢琴卷帘点击即可落笔绘制音符，拖曳右侧边缘可精准控制音符时值。",
                    action_hint: "在钢琴卷帘中添加或调整一个音符位置",
                    shortcut_hint: "按住 Alt 可临时关闭网格吸附",
                    completion_event: StepCompletionEvent::NoteEditedInPianoRoll,
                    skippable: true,
                    estimated_seconds: 15,
                },
                TourStep {
                    id: "daw_onboarding_mel_04_tweak_synth",
                    lesson_id: OnboardingLessonId::MelodyAndInstruments,
                    step_index: 3,
                    anchor: TourAnchorId::InstrumentRack,
                    title: "塑造合成器滤波与包络",
                    description: "打开底部乐器与效果器抽屉，缓慢旋转滤波器截止频率与共鸣旋钮，让旋律从温暖柔和过渡到明亮通透。",
                    action_hint: "调节合成器截止频率或起音时间参数",
                    shortcut_hint: "按住 Shift 拖动旋钮可进入高精度微调",
                    completion_event: StepCompletionEvent::InstrumentTweaked,
                    skippable: true,
                    estimated_seconds: 15,
                },
                TourStep {
                    id: "daw_onboarding_mel_05_audition",
                    lesson_id: OnboardingLessonId::MelodyAndInstruments,
                    step_index: 4,
                    anchor: TourAnchorId::TransportBar,
                    title: "循环回放确认旋律融合度",
                    description: "开启区间循环并播放全轨，检查新写的旋律是否与低音和鼓组自然呼应，完成本节旋律进阶练习。",
                    action_hint: "启动循环播放并完整聆听一个小节",
                    shortcut_hint: "空格 播放/停止 · L 循环开关",
                    completion_event: StepCompletionEvent::PlaybackStarted,
                    skippable: true,
                    estimated_seconds: 10,
                },
            ],
        },
        OnboardingLesson {
            id: OnboardingLessonId::MixingAndExport,
            title: COPY_LESSON_MIX_TITLE,
            subtitle: COPY_LESSON_MIX_SUBTITLE,
            recommended_demo: "霓虹夜行",
            steps: vec![
                TourStep {
                    id: "daw_onboarding_mix_01_check_monitor",
                    lesson_id: OnboardingLessonId::MixingAndExport,
                    step_index: 0,
                    anchor: TourAnchorId::AudioDeviceCheck,
                    title: "校准监听音量与设备状态",
                    description: "开始混音前先确认音频设备输出稳定且监听音量适中，避免因设备采样率偏差影响听感判断。",
                    action_hint: "播放一次 440 Hz 校准试音确认左右声道平衡",
                    shortcut_hint: "建议监听保持中等舒适声压",
                    completion_event: StepCompletionEvent::TestToneAuditioned,
                    skippable: true,
                    estimated_seconds: 10,
                },
                TourStep {
                    id: "daw_onboarding_mix_02_solo_check",
                    lesson_id: OnboardingLessonId::MixingAndExport,
                    step_index: 1,
                    anchor: TourAnchorId::TrackList,
                    title: "分组独奏检查各声部清晰度",
                    description: "轮流独奏鼓组、低音与和弦轨道，排查低频重叠或声部遮蔽，为后续电平平衡打好基础。",
                    action_hint: "点击任一轨道的独奏或静音按钮进行 A/B 对比",
                    shortcut_hint: "S 独奏 · M 静音",
                    completion_event: StepCompletionEvent::TrackMuteOrSoloToggled,
                    skippable: true,
                    estimated_seconds: 12,
                },
                TourStep {
                    id: "daw_onboarding_mix_03_fader_balance",
                    lesson_id: OnboardingLessonId::MixingAndExport,
                    step_index: 2,
                    anchor: TourAnchorId::MixerConsole,
                    title: "使用调音台推子建立层次感",
                    description: "让主旋律与底鼓保持突出位置，伴奏铺底稍微退后，双击推子可一键复位到 0.0 dB 参考位。",
                    action_hint: "上下拖动调音台通道推子调整轨道音量",
                    shortcut_hint: "双击推子复位至 0.0 dB",
                    completion_event: StepCompletionEvent::MixerFaderAdjusted,
                    skippable: true,
                    estimated_seconds: 15,
                },
                TourStep {
                    id: "daw_onboarding_mix_04_fx_polish",
                    lesson_id: OnboardingLessonId::MixingAndExport,
                    step_index: 3,
                    anchor: TourAnchorId::InstrumentRack,
                    title: "检查动态与空间润色效果",
                    description: "适度微调主轨动态与空间效果参数，让整体听感紧实饱满，同时保留自然的瞬态呼吸感。",
                    action_hint: "微调任一效果器或母带参数并对比听感",
                    shortcut_hint: "可随时开关旁通按钮对比处理前后",
                    completion_event: StepCompletionEvent::InstrumentTweaked,
                    skippable: true,
                    estimated_seconds: 12,
                },
                TourStep {
                    id: "daw_onboarding_mix_05_deliver",
                    lesson_id: OnboardingLessonId::MixingAndExport,
                    step_index: 4,
                    anchor: TourAnchorId::ExportMaster,
                    title: "导出无损母带并完成首秀",
                    description: "点击导出入口选择无损 WAV 或流媒体预设，确认目标响度与真峰值安全后即可输出你的成品音乐。",
                    action_hint: "打开导出面板并确认目标音频格式",
                    shortcut_hint: "Ctrl+Shift+E 导出音频",
                    completion_event: StepCompletionEvent::ExportOpenedOrCompleted,
                    skippable: true,
                    estimated_seconds: 12,
                },
            ],
        },
    ]
}

pub fn lesson_by_id(id: OnboardingLessonId) -> OnboardingLesson {
    let mut lessons = build_builtin_lessons();
    if let Some(found) = lessons.iter().position(|lesson| lesson.id == id) {
        return lessons.swap_remove(found);
    }
    if let Some(first) = lessons.into_iter().next() {
        return first;
    }
    OnboardingLesson {
        id,
        title: "",
        subtitle: "",
        recommended_demo: "",
        steps: Vec::new(),
    }
}

pub fn total_builtin_step_count() -> usize {
    build_builtin_lessons()
        .iter()
        .map(|lesson| lesson.steps.len())
        .sum()
}

pub fn default_workspace_anchors(canvas_width: f32, canvas_height: f32) -> AnchorBoundsMap {
    let w = canvas_width.max(320.0);
    let h = canvas_height.max(220.0);
    let mut map = BTreeMap::new();

    map.insert(
        TourAnchorId::TransportBar,
        SpotlightRect::new(14.0, 12.0, (w - 28.0).max(160.0), 48.0, 8.0).clamped_to_viewport(w, h),
    );
    map.insert(
        TourAnchorId::AudioDeviceCheck,
        SpotlightRect::new(
            (w - 230.0).max(16.0),
            12.0,
            214.0_f32.min(w - 24.0),
            48.0,
            8.0,
        )
        .clamped_to_viewport(w, h),
    );
    map.insert(
        TourAnchorId::QuickStartCard,
        SpotlightRect::new(
            24.0,
            74.0,
            (w * 0.44).clamp(180.0, 380.0),
            (h * 0.36).clamp(80.0, 180.0),
            10.0,
        )
        .clamped_to_viewport(w, h),
    );
    map.insert(
        TourAnchorId::TrackList,
        SpotlightRect::new(
            14.0,
            72.0,
            (w * 0.28).clamp(130.0, 240.0),
            (h * 0.44).clamp(90.0, 220.0),
            8.0,
        )
        .clamped_to_viewport(w, h),
    );
    map.insert(
        TourAnchorId::PianoRollEditor,
        SpotlightRect::new(
            14.0,
            (h * 0.56).max(120.0),
            (w * 0.62).clamp(200.0, 560.0),
            (h * 0.36).clamp(76.0, 190.0),
            8.0,
        )
        .clamped_to_viewport(w, h),
    );
    map.insert(
        TourAnchorId::InstrumentRack,
        SpotlightRect::new(
            (w * 0.54).max(120.0),
            (h * 0.56).max(120.0),
            (w * 0.43).clamp(150.0, 380.0),
            (h * 0.36).clamp(76.0, 190.0),
            8.0,
        )
        .clamped_to_viewport(w, h),
    );
    map.insert(
        TourAnchorId::MixerConsole,
        SpotlightRect::new(
            14.0,
            (h * 0.58).max(120.0),
            (w - 28.0).max(180.0),
            (h * 0.36).clamp(80.0, 190.0),
            8.0,
        )
        .clamped_to_viewport(w, h),
    );
    map.insert(
        TourAnchorId::ExportMaster,
        SpotlightRect::new(
            (w - 170.0).max(16.0),
            12.0,
            154.0_f32.min(w - 24.0),
            48.0,
            8.0,
        )
        .clamped_to_viewport(w, h),
    );

    map
}
