use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, ui_key,
};
use unbound_daw_core::automix::{AutoMixSessionSnapshot, AutoMixStage};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::preview::PreviewSlot;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::layout::{
    BOTTOM_DRAWER_RESIZE_HANDLE_PX, BottomDrawerTab, CollabToastLayoutBudget,
    KEY_BOTTOM_DRAWER_ACOUSTIC_DRUM_STUDIO_BTN, KEY_BOTTOM_DRAWER_ADAPTIVE_MUSIC_STUDIO_BTN,
    KEY_BOTTOM_DRAWER_ANALOG_FILTERBANK_STUDIO_BTN, KEY_BOTTOM_DRAWER_AUTOMIX_BTN,
    KEY_BOTTOM_DRAWER_BROADCAST_LOUDNESS_STUDIO_BTN, KEY_BOTTOM_DRAWER_CONTROL_ROOM_STUDIO_BTN,
    KEY_BOTTOM_DRAWER_CONTROL_SURFACE_STUDIO_BTN, KEY_BOTTOM_DRAWER_DJ_STEM_STUDIO_BTN,
    KEY_BOTTOM_DRAWER_DRUM_TRIGGER_STUDIO_BTN, KEY_BOTTOM_DRAWER_ELASTIC_BTN,
    KEY_BOTTOM_DRAWER_ELECTRIC_PIANO_STUDIO_BTN, KEY_BOTTOM_DRAWER_EXPR_BTN,
    KEY_BOTTOM_DRAWER_EXPRESSION_MAP_STUDIO_BTN, KEY_BOTTOM_DRAWER_FILM_SCORING_STUDIO_BTN,
    KEY_BOTTOM_DRAWER_FM_ADDITIVE_BTN, KEY_BOTTOM_DRAWER_GRANULAR_MORPH_BTN,
    KEY_BOTTOM_DRAWER_GUITAR_TAB_STUDIO_BTN, KEY_BOTTOM_DRAWER_INSTRUMENT_BUILDER_STUDIO_BTN,
    KEY_BOTTOM_DRAWER_MASTERING_BTN, KEY_BOTTOM_DRAWER_MODFX_STUDIO_BTN,
    KEY_BOTTOM_DRAWER_MODULAR_STUDIO_BTN, KEY_BOTTOM_DRAWER_MULTIBAND_SATURATOR_BTN,
    KEY_BOTTOM_DRAWER_PERF_EXPORT_BTN, KEY_BOTTOM_DRAWER_PHYSICAL_MODEL_BTN,
    KEY_BOTTOM_DRAWER_POLYRHYTHM_STUDIO_BTN, KEY_BOTTOM_DRAWER_PRESETS_BTN,
    KEY_BOTTOM_DRAWER_RESIZE_HANDLE, KEY_BOTTOM_DRAWER_SAMPLER_BTN,
    KEY_BOTTOM_DRAWER_SESSION_STUDIO_BTN, KEY_BOTTOM_DRAWER_SOUND_LIBRARY_STUDIO_BTN,
    KEY_BOTTOM_DRAWER_SOUND_MATCH_BTN, KEY_BOTTOM_DRAWER_SPATIAL_REVERB_STUDIO_BTN,
    KEY_BOTTOM_DRAWER_SPATIAL_STUDIO_BTN, KEY_BOTTOM_DRAWER_SPECTRAL_DYNAMICS_BTN,
    KEY_BOTTOM_DRAWER_STEM_TELEMETRY_BTN, KEY_BOTTOM_DRAWER_TABS,
    KEY_BOTTOM_DRAWER_TAPE_CONSOLE_BTN, KEY_BOTTOM_DRAWER_TOGGLE,
    KEY_BOTTOM_DRAWER_TONEWHEEL_ORGAN_STUDIO_BTN, KEY_BOTTOM_DRAWER_TUNING_STUDIO_BTN,
    KEY_BOTTOM_DRAWER_VOCAL_PITCH_HARMONY_BTN, KEY_BOTTOM_DRAWER_VOCODER_STUDIO_BTN,
    KEY_COLLAB_AB_BTN, KEY_COLLAB_DIFF_BTN, KEY_COLLAB_ROLLBACK_BTN, KEY_RIGHT_INSPECTOR_TOGGLE,
    WorkspaceLayoutState,
};
use crate::views::viewmodel::WorkspaceAction;

pub fn build_bottom_drawer_resize_handle(width_px: f32, view: &mut ViewBuilder<'_>) {
    let w = width_px.max(120.0);
    let h = BOTTOM_DRAWER_RESIZE_HANDLE_PX;
    let grip_w = 48.0_f32.min(w * 0.25);
    let grip_x = (w - grip_w) * 0.5;
    let cmds = vec![
        Draw2dCommand::Rect {
            rect: Rect::new(0.0, 0.0, w, h),
            fill: Draw2dColor::Token(Token::SURFACE),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        },
        Draw2dCommand::Line {
            start: Vec2::new(0.0, h * 0.5),
            end: Vec2::new(w, h * 0.5),
            color: Draw2dColor::Token(Token::DIVIDER),
            width: 1.0,
            opacity: 0.7,
        },
        Draw2dCommand::RoundedRect {
            rect: Rect::new(grip_x, 1.5, grip_w, 3.0),
            radii: [1.5; 4],
            fill: Draw2dColor::Token(Token::OUTLINE_STRONG),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.9,
        },
    ];
    view.canvas_draw_list(KEY_BOTTOM_DRAWER_RESIZE_HANDLE, Some(Vec2::new(w, h)), cmds);
    view.declare_semantic(
        KEY_BOTTOM_DRAWER_RESIZE_HANDLE,
        Role::Slider,
        "调整底部面板高度",
    );
}

pub fn build_bottom_drawer_header(layout: &WorkspaceLayoutState, view: &mut ViewBuilder<'_>) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(32.0))
        .fill(Token::SURFACE_RAISED.raw())
        .gap(6.0);
    view.container(ui_key!("daw_drawer_header"), header_desc, |row| {
        let seg = SegmentedDesc::new(
            Rect::ZERO,
            &[
                BottomDrawerTab::PianoRoll.label(),
                BottomDrawerTab::Mixer.label(),
                BottomDrawerTab::Whitebox.label(),
            ],
        )
        .with_selected(layout.bottom_drawer_tab.index());
        row.segmented_action(KEY_BOTTOM_DRAWER_TABS, seg, |idx| {
            WorkspaceAction::SetBottomDrawerTab(BottomDrawerTab::from_index(idx))
        });
        row.declare_semantic(KEY_BOTTOM_DRAWER_TABS, Role::TabList, "底部工作区页签");

        let sm_btn = ButtonDesc::toggle_button("音色匹配", layout.sound_match_drawer_active)
            .compact()
            .with_accessible_name("打开音色匹配面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_SOUND_MATCH_BTN,
            sm_btn,
            WorkspaceAction::SelectSoundMatchTab,
        );

        let am_btn = ButtonDesc::toggle_button("智能混音", layout.automix_drawer_active)
            .compact()
            .with_accessible_name("打开智能混音面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_AUTOMIX_BTN,
            am_btn,
            WorkspaceAction::SelectAutoMixTab,
        );

        let stem_btn = ButtonDesc::toggle_button("分轨遥测", layout.stem_telemetry_drawer_active)
            .compact()
            .with_accessible_name("打开分轨响度与冻结推荐面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_STEM_TELEMETRY_BTN,
            stem_btn,
            WorkspaceAction::SelectStemTelemetryTab,
        );

        let expr_btn = ButtonDesc::toggle_button("表达轨", layout.expr_drawer_active)
            .compact()
            .with_accessible_name("打开表情与演奏微调面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_EXPR_BTN,
            expr_btn,
            WorkspaceAction::SelectMidiExprTab,
        );

        let elastic_btn = ButtonDesc::toggle_button("弹性音频", layout.elastic_drawer_active)
            .compact()
            .with_accessible_name("打开音频弹性编辑面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_ELASTIC_BTN,
            elastic_btn,
            WorkspaceAction::SelectTimelineElasticTab,
        );

        let sampler_btn = ButtonDesc::toggle_button("采样矩阵", layout.sampler_drawer_active)
            .compact()
            .with_accessible_name("打开多采样器与鼓机矩阵面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_SAMPLER_BTN,
            sampler_btn,
            WorkspaceAction::SelectSamplerMatrixTab,
        );

        let mastering_btn = ButtonDesc::toggle_button("母带链路", layout.mastering_drawer_active)
            .compact()
            .with_accessible_name("打开母带混音链与参数宏面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_MASTERING_BTN,
            mastering_btn,
            WorkspaceAction::SelectMasteringRackTab,
        );

        let tape_console_btn =
            ButtonDesc::toggle_button("磁带控台", layout.tape_console_drawer_active)
                .compact()
                .with_accessible_name("打开模拟磁带与控台工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_TAPE_CONSOLE_BTN,
            tape_console_btn,
            WorkspaceAction::SelectTapeConsoleStudioTab,
        );

        let granular_morph_btn =
            ButtonDesc::toggle_button("波表粒子", layout.granular_morph_drawer_active)
                .compact()
                .with_accessible_name("打开频谱波表粒子合成器工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_GRANULAR_MORPH_BTN,
            granular_morph_btn,
            WorkspaceAction::SelectGranularMorphStudioTab,
        );

        let phys_model_btn =
            ButtonDesc::toggle_button("物理建模", layout.physical_model_drawer_active)
                .compact()
                .with_accessible_name("打开物理建模声学合成工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_PHYSICAL_MODEL_BTN,
            phys_model_btn,
            WorkspaceAction::SelectPhysicalModelStudioTab,
        );

        let modfx_studio_btn =
            ButtonDesc::toggle_button("延迟调制", layout.modfx_studio_drawer_active)
                .compact()
                .with_accessible_name("打开多抽头模拟延迟与调制工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_MODFX_STUDIO_BTN,
            modfx_studio_btn,
            WorkspaceAction::SelectModFxStudioTab,
        );

        let fm_additive_btn =
            ButtonDesc::toggle_button("调频加性", layout.fm_additive_drawer_active)
                .compact()
                .with_accessible_name("打开通零调频与加性合成器工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_FM_ADDITIVE_BTN,
            fm_additive_btn,
            WorkspaceAction::SelectFmAdditiveStudioTab,
        );

        let vocal_harmony_btn =
            ButtonDesc::toggle_button("人声和声", layout.vocal_pitch_harmony_drawer_active)
                .compact()
                .with_accessible_name("打开多轨人声修音与四声部和声工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_VOCAL_PITCH_HARMONY_BTN,
            vocal_harmony_btn,
            WorkspaceAction::SelectVocalPitchHarmonyStudioTab,
        );

        let drum_trigger_studio_btn =
            ButtonDesc::toggle_button("鼓组触发", layout.drum_trigger_studio_drawer_active)
                .compact()
                .with_accessible_name("打开鼓组瞬态触发与多麦相位替换工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_DRUM_TRIGGER_STUDIO_BTN,
            drum_trigger_studio_btn,
            WorkspaceAction::SelectDrumTriggerStudioTab,
        );

        let dj_stem_btn = ButtonDesc::toggle_button("DJ 分轨", layout.dj_stem_studio_drawer_active)
            .compact()
            .with_accessible_name("打开 DJ 分轨演出工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_DJ_STEM_STUDIO_BTN,
            dj_stem_btn,
            WorkspaceAction::SelectDjStemStudioTab,
        );

        let saturator_btn =
            ButtonDesc::toggle_button("多段染色", layout.multiband_saturator_drawer_active)
                .compact()
                .with_accessible_name("打开多段谐波激励与电子管饱和工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_MULTIBAND_SATURATOR_BTN,
            saturator_btn,
            WorkspaceAction::SelectMultibandSaturatorStudioTab,
        );

        let vocoder_studio_btn =
            ButtonDesc::toggle_button("声码器", layout.vocoder_studio_drawer_active)
                .compact()
                .with_accessible_name("打开声码与话筒管交叉合成工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_VOCODER_STUDIO_BTN,
            vocoder_studio_btn,
            WorkspaceAction::SelectVocoderStudioTab,
        );
        let anafilt_btn =
            ButtonDesc::toggle_button("模拟滤波", layout.analog_filterbank_studio_drawer_active)
                .compact()
                .with_accessible_name("打开模拟滤波器组工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_ANALOG_FILTERBANK_STUDIO_BTN,
            anafilt_btn,
            WorkspaceAction::SelectAnalogFilterbankStudioTab,
        );
        let surface_btn =
            ButtonDesc::toggle_button("硬件控台", layout.control_surface_studio_drawer_active)
                .compact()
                .with_accessible_name("打开硬件控台与映射工作台面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_CONTROL_SURFACE_STUDIO_BTN,
            surface_btn,
            WorkspaceAction::SelectControlSurfaceStudioTab,
        );
        let loudness_btn =
            ButtonDesc::toggle_button("响度质检", layout.broadcast_loudness_studio_drawer_active)
                .compact()
                .with_accessible_name("打开广播响度与发行质检工作台面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_BROADCAST_LOUDNESS_STUDIO_BTN,
            loudness_btn,
            WorkspaceAction::SelectBroadcastLoudnessStudioTab,
        );
        let session_studio_btn =
            ButtonDesc::toggle_button("现场发射", layout.session_studio_drawer_active)
                .compact()
                .with_accessible_name("打开现场片段发射工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_SESSION_STUDIO_BTN,
            session_studio_btn,
            WorkspaceAction::SelectSessionStudioTab,
        );
        let ctrlroom_btn =
            ButtonDesc::toggle_button("控制室", layout.control_room_studio_drawer_active)
                .compact()
                .with_accessible_name("打开控制室监听与耳机声场工作台面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_CONTROL_ROOM_STUDIO_BTN,
            ctrlroom_btn,
            WorkspaceAction::SelectControlRoomStudioTab,
        );
        let library_btn =
            ButtonDesc::toggle_button("音色库", layout.sound_library_studio_drawer_active)
                .compact()
                .with_accessible_name("打开采样音色库与同步试听工作台面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_SOUND_LIBRARY_STUDIO_BTN,
            library_btn,
            WorkspaceAction::SelectSoundLibraryStudioTab,
        );
        let tuning_btn =
            ButtonDesc::toggle_button("调律工作台", layout.tuning_studio_drawer_active)
                .compact()
                .with_accessible_name("打开微分音与传统律制调律工作台面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_TUNING_STUDIO_BTN,
            tuning_btn,
            WorkspaceAction::SelectTuningStudioTab,
        );
        let spatial_btn =
            ButtonDesc::toggle_button("全景声工作台", layout.spatial_studio_drawer_active)
                .compact()
                .with_accessible_name("打开全景声环绕与双耳监听工作台面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_SPATIAL_STUDIO_BTN,
            spatial_btn,
            WorkspaceAction::SelectSpatialStudioTab,
        );
        let instrument_builder_btn =
            ButtonDesc::toggle_button("采样工坊", layout.instrument_builder_studio_drawer_active)
                .compact()
                .with_accessible_name("打开多采样乐器制作工坊面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_INSTRUMENT_BUILDER_STUDIO_BTN,
            instrument_builder_btn,
            WorkspaceAction::SelectInstrumentBuilderStudioTab,
        );

        let epno_btn =
            ButtonDesc::toggle_button("机电电钢", layout.electric_piano_studio_drawer_active)
                .compact()
                .with_accessible_name("打开经典机电电钢工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_ELECTRIC_PIANO_STUDIO_BTN,
            epno_btn,
            WorkspaceAction::SelectElectricPianoStudioTab,
        );

        let organ_studio_btn =
            ButtonDesc::toggle_button("音轮风琴", layout.tonewheel_organ_studio_drawer_active)
                .compact()
                .with_accessible_name("打开电声音轮风琴与旋转音箱工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_TONEWHEEL_ORGAN_STUDIO_BTN,
            organ_studio_btn,
            WorkspaceAction::SelectTonewheelOrganStudioTab,
        );

        let acdrum_btn =
            ButtonDesc::toggle_button("原声鼓棚", layout.acoustic_drum_studio_drawer_active)
                .compact()
                .with_accessible_name("打开原声鼓腔与串音工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_ACOUSTIC_DRUM_STUDIO_BTN,
            acdrum_btn,
            WorkspaceAction::SelectAcousticDrumStudioTab,
        );

        let guitar_tab_btn =
            ButtonDesc::toggle_button("吉他谱棚", layout.guitar_tab_studio_drawer_active)
                .compact()
                .with_accessible_name("打开吉他指板与六线谱工作台面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_GUITAR_TAB_STUDIO_BTN,
            guitar_tab_btn,
            WorkspaceAction::SelectGuitarTabStudioTab,
        );
        let expmap_btn =
            ButtonDesc::toggle_button("演奏法映射", layout.expression_map_studio_drawer_active)
                .compact()
                .with_accessible_name("打开管弦乐演奏法映射工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_EXPRESSION_MAP_STUDIO_BTN,
            expmap_btn,
            WorkspaceAction::SelectExpressionMapStudioTab,
        );
        let film_btn =
            ButtonDesc::toggle_button("影视配乐", layout.film_scoring_studio_drawer_active)
                .compact()
                .with_accessible_name("打开影视配乐与时间码工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_FILM_SCORING_STUDIO_BTN,
            film_btn,
            WorkspaceAction::SelectFilmScoringStudioTab,
        );
        let adaptive_btn =
            ButtonDesc::toggle_button("交互音乐", layout.adaptive_music_studio_drawer_active)
                .compact()
                .with_accessible_name("打开游戏交互动态音乐工作台面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_ADAPTIVE_MUSIC_STUDIO_BTN,
            adaptive_btn,
            WorkspaceAction::SelectAdaptiveMusicStudioTab,
        );

        let presets_btn = ButtonDesc::toggle_button("预设库", layout.preset_browser_active)
            .compact()
            .with_accessible_name("打开音色与母带预设库面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_PRESETS_BTN,
            presets_btn,
            WorkspaceAction::SelectPresetLibraryTab,
        );

        let perf_btn = ButtonDesc::toggle_button("性能导出", layout.perf_export_drawer_active)
            .compact()
            .with_accessible_name("打开性能监视与成品导出面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_PERF_EXPORT_BTN,
            perf_btn,
            WorkspaceAction::SelectPerfExportHudTab,
        );

        let modular_btn =
            ButtonDesc::toggle_button("模块化机架", layout.modular_studio_drawer_active)
                .compact()
                .with_accessible_name("打开模块化跳线与宏映射联合工作台");
        row.button_action(
            KEY_BOTTOM_DRAWER_MODULAR_STUDIO_BTN,
            modular_btn,
            WorkspaceAction::SelectModularStudioTab,
        );

        let polyrhythm_btn =
            ButtonDesc::toggle_button("算法复节奏", layout.polyrhythm_studio_drawer_active)
                .compact()
                .with_accessible_name("打开欧几里得复节奏与算法作曲工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_POLYRHYTHM_STUDIO_BTN,
            polyrhythm_btn,
            WorkspaceAction::SelectPolyrhythmStudioTab,
        );

        let spatial_reverb_btn =
            ButtonDesc::toggle_button("空间混响", layout.spatial_reverb_studio_drawer_active)
                .compact()
                .with_accessible_name("打开空间混响与声学房间设计工作室");
        row.button_action(
            KEY_BOTTOM_DRAWER_SPATIAL_REVERB_STUDIO_BTN,
            spatial_reverb_btn,
            WorkspaceAction::SelectSpatialReverbStudioTab,
        );

        let specdyn_btn =
            ButtonDesc::toggle_button("频谱动态", layout.spectral_dynamics_drawer_active)
                .compact()
                .with_accessible_name("打开多频段动态均衡与频谱工作室面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_SPECTRAL_DYNAMICS_BTN,
            specdyn_btn,
            WorkspaceAction::SelectSpectralDynamicsStudioTab,
        );

        for m6_tab in crate::views::groove_pool::M6DrawerTab::ALL {
            let active = layout.m6_drawer_tab == Some(m6_tab);
            let m6_btn = ButtonDesc::toggle_button(m6_tab.label(), active)
                .compact()
                .with_accessible_name(m6_tab.accessible_name());
            row.button_action(
                m6_tab.button_key(),
                m6_btn,
                WorkspaceAction::SelectM6DrawerTab(m6_tab),
            );
        }

        let toggle_label = if layout.bottom_drawer_open {
            "折叠面板"
        } else {
            "展开面板"
        };
        let toggle_btn = ButtonDesc::new(Rect::ZERO, toggle_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(toggle_label);
        row.button_action(
            KEY_BOTTOM_DRAWER_TOGGLE,
            toggle_btn,
            WorkspaceAction::ToggleBottomDrawer,
        );

        let right_label = if layout.right_inspector_open {
            "收起电平栏"
        } else {
            "展开电平栏"
        };
        let right_btn = ButtonDesc::new(Rect::ZERO, right_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(right_label);
        row.button_action(
            KEY_RIGHT_INSPECTOR_TOGGLE,
            right_btn,
            WorkspaceAction::ToggleRightInspector,
        );
    });
}

pub fn build_collab_strip(
    pending_changes: usize,
    ab_preview_active: bool,
    view: &mut ViewBuilder<'_>,
) {
    build_collab_strip_with_automix(pending_changes, ab_preview_active, None, None, view);
}

pub fn build_collab_strip_with_diff(
    pending_changes: usize,
    ab_preview_active: bool,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    build_collab_strip_with_automix(pending_changes, ab_preview_active, diff_overlay, None, view);
}

pub fn build_collab_strip_with_automix(
    pending_changes: usize,
    ab_preview_active: bool,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    automix: Option<&AutoMixSessionSnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    build_collab_strip_for_budget(
        pending_changes,
        ab_preview_active,
        diff_overlay,
        automix,
        None,
        view,
    );
}

pub fn format_collab_status_label(pending_changes: usize, compact: bool) -> String {
    if compact {
        if pending_changes > 0 {
            format!("协同 · {pending_changes} 待审")
        } else {
            "协同 · 就绪".to_string()
        }
    } else if pending_changes > 0 {
        format!("智能协同 · {pending_changes} 项待审")
    } else {
        "智能协同 · 就绪".to_string()
    }
}

pub fn format_collab_diff_label(active_slot: Option<PreviewSlot>, compact: bool) -> &'static str {
    if compact {
        match active_slot {
            Some(PreviewSlot::BaselineA) => "差异 · 基线 A",
            Some(PreviewSlot::CandidateB) => "差异 · 候选 B",
            None => "差异 · 开启",
        }
    } else {
        match active_slot {
            Some(PreviewSlot::BaselineA) => "差异幽灵层 · 基线 A",
            Some(PreviewSlot::CandidateB) => "差异幽灵层 · 候选 B",
            None => "差异幽灵层 · 已开启",
        }
    }
}

pub fn format_collab_automix_label(mix: &AutoMixSessionSnapshot, compact: bool) -> Option<String> {
    if mix.stage == AutoMixStage::Idle {
        return None;
    }
    let stage_text = if compact {
        match mix.stage {
            AutoMixStage::AnalyzingStems => "混音 · 分析",
            AutoMixStage::Optimizing => "混音 · 寻优",
            AutoMixStage::ReadyForReview => "混音 · 待对比",
            AutoMixStage::PreviewingCandidate => "混音 · 试听",
            AutoMixStage::Applied => "混音 · 已应用",
            AutoMixStage::RolledBack => "混音 · 已回滚",
            AutoMixStage::Failed => "混音 · 异常",
            AutoMixStage::Idle => "",
        }
    } else {
        match mix.stage {
            AutoMixStage::AnalyzingStems => "智能混音 · 分析分轨",
            AutoMixStage::Optimizing => "智能混音 · 寻优中",
            AutoMixStage::ReadyForReview => "智能混音 · 待对比",
            AutoMixStage::PreviewingCandidate => "智能混音 · 多轨试听",
            AutoMixStage::Applied => "智能混音 · 已应用",
            AutoMixStage::RolledBack => "智能混音 · 已回滚",
            AutoMixStage::Failed => "智能混音 · 异常",
            AutoMixStage::Idle => "",
        }
    };
    if stage_text.is_empty() {
        return None;
    }
    let adj_count = mix
        .best_candidate
        .as_ref()
        .map(|c| c.adjustments.len())
        .unwrap_or(0);
    if !compact && adj_count > 0 {
        Some(format!("{stage_text}（{adj_count} 项调校）"))
    } else {
        Some(stage_text.to_string())
    }
}

pub fn build_collab_strip_for_budget(
    pending_changes: usize,
    ab_preview_active: bool,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    automix: Option<&AutoMixSessionSnapshot>,
    budget: Option<CollabToastLayoutBudget>,
    view: &mut ViewBuilder<'_>,
) {
    let compact = budget.is_some_and(|b| b.compact_collab_badges);
    let mut strip_desc = RawNodeDesc::container()
        .row()
        .gap(if compact { 2.0 } else { 3.0 });
    if let Some(b) = budget {
        if b.toast_max_px > 0.0 {
            strip_desc = strip_desc.width(Dim::px(b.collab_max_px));
        } else {
            strip_desc = strip_desc.flex_grow(1.0);
        }
    }
    view.container(ui_key!("daw_collab_strip"), strip_desc, |row| {
        let status_text = format_collab_status_label(pending_changes, compact);
        row.badge(ui_key!("daw_collab_badge"), BadgeDesc::label(status_text));

        let diff_btn = ButtonDesc::new(Rect::ZERO, if compact { "对比" } else { "变更对比" })
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("打开变更对比");
        row.button_action(
            KEY_COLLAB_DIFF_BTN,
            diff_btn,
            WorkspaceAction::OpenCollabDiff,
        );

        let review_btn = ButtonDesc::new(Rect::ZERO, if compact { "审阅" } else { "方案审阅" })
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("打开协作方案审阅工作台");
        row.button_action(
            ui_key!("daw_collab_proposal_review_btn"),
            review_btn,
            WorkspaceAction::OpenCollabProposalReview,
        );

        let ab_btn =
            ButtonDesc::toggle_button(if compact { "A/B" } else { "A/B 试听" }, ab_preview_active)
                .compact()
                .with_accessible_name("切换 A/B 试听");
        row.button_action(
            KEY_COLLAB_AB_BTN,
            ab_btn,
            WorkspaceAction::ToggleCollabAbPreview,
        );

        let rollback_btn = ButtonDesc::new(Rect::ZERO, if compact { "回滚" } else { "一键回滚" })
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("一键回滚协同变更");
        row.button_action(
            KEY_COLLAB_ROLLBACK_BTN,
            rollback_btn,
            WorkspaceAction::RollbackLastCollab,
        );

        if let Some(overlay) = diff_overlay {
            let slot_label = format_collab_diff_label(overlay.active_slot, compact);
            row.badge(
                ui_key!("daw_collab_ghost_badge"),
                BadgeDesc::label(slot_label),
            );
        }

        if let Some(mix) = automix
            && let Some(badge_label) = format_collab_automix_label(mix, compact)
        {
            row.badge(
                ui_key!("daw_collab_automix_badge"),
                BadgeDesc::label(badge_label),
            );
        }
    });
}
