use std::f32::consts::TAU;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role, Token,
    Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::forensic_custody_audit_view::{
    CustodyEventRowVm, FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET, FORENSIC_ENF_COMBINED_DRAW2D_BUDGET,
    ForensicCustodyAuditAction, ForensicCustodyAuditState, UI_COPY_CATALOG as CUSTODY_COPY_CATALOG,
    build_forensic_custody_audit_commands, reduce_forensic_custody_audit_action,
};
use unbound_daw::views::forensic_enf_timeline_view::{
    EnfAnomalyPinVm, EnfTimelinePointVm, FORENSIC_ENF_TIMELINE_DRAW2D_BUDGET,
    ForensicEnfTimelineAction, ForensicEnfTimelineState, UI_COPY_CATALOG as TIMELINE_COPY_CATALOG,
    build_forensic_enf_timeline_commands, reduce_forensic_enf_timeline_action,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::forensic_custody_case_model::{
    CustodyActionKind, EnhancementRecipeSnapshot, append_custody_event, audit_custody_chain,
    default_forensic_custody_case_plan,
};
use unbound_daw_core::forensic_enf_auth_model::{
    EnfSamplePoint, FORENSIC_ENF_SCHEMA_VERSION, ForensicEnfAuthPlan, PowerGridNominalStandard,
    analyze_forensic_enf_authenticity, compute_enf_plan_checksum, default_enf_detection_thresholds,
    nominal_frequency_hz,
};
use unbound_daw_dsp::forensic_enf_enhance_rt_dsp::{
    ForensicAuditionMode, ForensicEnfEnhanceRtConfig, ForensicEnfEnhanceRtProcessor,
};

struct ForensicWorkbenchHarnessApp {
    timeline: ForensicEnfTimelineState,
    custody: ForensicCustodyAuditState,
    theme: DawThemeId,
    width: f32,
    height: f32,
}

impl Application for ForensicWorkbenchHarnessApp {
    type State = ();

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {}

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, _state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let left_w = (self.width * 0.58).floor();
        let right_w = (self.width - left_w).max(320.0);
        let (left_cmds, _) =
            build_forensic_enf_timeline_commands(&self.timeline, self.theme, left_w, self.height);
        let (right_cmds, _) =
            build_forensic_custody_audit_commands(&self.custody, self.theme, right_w, self.height);

        let root_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(self.width))
            .height(Dim::px(self.height))
            .fill(Token::SURFACE_SUNKEN.raw());

        builder.container(0xF0E5_0001, root_desc, |root| {
            root.canvas_draw_list(0xF0E5_0002, Some(Vec2::new(left_w, self.height)), left_cmds);
            root.declare_semantic(0xF0E5_0002, Role::Region, "司法音频电网频率鉴真时间轴");
            root.canvas_draw_list(
                0xF0E5_0003,
                Some(Vec2::new(right_w, self.height)),
                right_cmds,
            );
            root.declare_semantic(0xF0E5_0003, Role::Region, "司法证据保管链审计台");
        });
    }
}

fn build_combined_showcase_states() -> (ForensicEnfTimelineState, ForensicCustodyAuditState) {
    let mut custody =
        default_forensic_custody_case_plan("案号 2026-1461", "司法声像鉴定中心", "主检人甲");
    let original_hash = custody
        .exhibits
        .get("EX-001")
        .map(|rec| rec.original_payload_fnv1a_64)
        .unwrap_or(0);
    let recipe = EnhancementRecipeSnapshot {
        nominal_grid_hz: 50,
        notch_harmonics: 4,
        notch_depth_db: -36.0,
        bandpass_low_hz: 300.0,
        bandpass_high_hz: 3400.0,
        presence_boost_db: 3.0,
    };
    let _ = append_custody_event(
        &mut custody,
        "EX-001",
        1_700_000_010,
        "证号-01",
        CustodyActionKind::ExhibitIngested,
        "原始录音检材只读登记完成",
        original_hash,
        None,
    );
    let _ = append_custody_event(
        &mut custody,
        "EX-001",
        1_700_000_025,
        "证号-02",
        CustodyActionKind::FilterRecipeApplied,
        "应用四阶工频陷波与人声带通聚焦",
        original_hash,
        Some(recipe.clone()),
    );
    let _ = append_custody_event(
        &mut custody,
        "EX-001",
        1_700_000_040,
        "证号-02",
        CustodyActionKind::HashVerified,
        "检材完整性哈希复核通过",
        original_hash,
        None,
    );
    let audit = audit_custody_chain(&custody).ok();

    let base_hz = nominal_frequency_hz(PowerGridNominalStandard::Grid50Hz);
    let mut ref_grid = Vec::with_capacity(240);
    for idx in 0..240 {
        let t = idx as f64;
        ref_grid.push(base_hz + (t * 0.04).sin() * 0.025 + (t * 0.09).cos() * 0.012);
    }
    let mut extracted = Vec::with_capacity(64);
    for idx in 0..64 {
        let mut freq_hz = ref_grid[60 + idx];
        if idx == 36 {
            freq_hz += 0.22;
        }
        extracted.push(EnfSamplePoint {
            frame_index: idx as u32,
            time_sec: idx as f64,
            freq_hz,
            phase_rad: if idx == 36 { 1.4 } else { 0.04 },
            snr_db: 21.5,
            noise_floor_dbfs: -66.0,
            dc_offset_linear: 0.0004,
        });
    }
    let mut enf_plan = ForensicEnfAuthPlan {
        schema_version: FORENSIC_ENF_SCHEMA_VERSION,
        exhibit_id: "EX-001".to_string(),
        region_grid_label: "华东电网基准库".to_string(),
        nominal_standard: PowerGridNominalStandard::Grid50Hz,
        frame_hop_sec: 1.0,
        ref_start_epoch_s: 1_700_000_000,
        reference_grid_hz: ref_grid.clone(),
        extracted_enf: extracted.clone(),
        thresholds: default_enf_detection_thresholds(),
        checksum_fnv1a_64: 0,
    };
    enf_plan.checksum_fnv1a_64 = compute_enf_plan_checksum(&enf_plan);
    let report = analyze_forensic_enf_authenticity(&enf_plan).ok();

    let dsp_cfg = ForensicEnfEnhanceRtConfig {
        sample_rate_hz: 48_000.0,
        nominal_grid_hz: recipe.nominal_grid_hz as f32,
        notch_harmonics: usize::from(recipe.notch_harmonics),
        notch_q: 12.0,
        notch_enabled: true,
        speech_hpf_hz: recipe.bandpass_low_hz as f32,
        speech_lpf_hz: recipe.bandpass_high_hz as f32,
        presence_boost_db: recipe.presence_boost_db as f32,
        limiter_enabled: true,
        audition_mode: ForensicAuditionMode::EnhancedSpeech,
        ab_crossfade_ms: 10.0,
    };
    let signal: Vec<f32> = (0..512)
        .map(|idx| {
            let t = idx as f32 / 48_000.0;
            (TAU * 50.0 * t).sin() * 0.35 + (TAU * 1000.0 * t).sin() * 0.25
        })
        .collect();
    let _ = ForensicEnfEnhanceRtProcessor::render_offline_reference(dsp_cfg, &signal);

    let mut points = Vec::with_capacity(extracted.len());
    for (idx, pt) in extracted.iter().enumerate() {
        points.push(EnfTimelinePointVm {
            time_sec: pt.time_sec as f32,
            extracted_offset_mhz: ((pt.freq_hz - base_hz) * 1000.0) as f32,
            reference_offset_mhz: ((ref_grid[60 + idx] - base_hz) * 1000.0) as f32,
            snr_db: pt.snr_db as f32,
            has_anomaly: idx == 36,
        });
    }

    let anomaly_pins = report
        .as_ref()
        .map(|rep| {
            rep.anomalies
                .iter()
                .enumerate()
                .take(8)
                .map(|(idx, finding)| EnfAnomalyPinVm {
                    frame_index: finding.frame_index,
                    norm_x: finding.frame_index as f32 / 64.0,
                    kind_label_zh: finding.description_zh.clone(),
                    severity_0_100: finding.severity_score_0_100,
                    selected: idx == 0,
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let ncc_score = report
        .as_ref()
        .and_then(|rep| rep.grid_match.as_ref())
        .map(|gm| gm.normalized_cross_corr as f32)
        .unwrap_or(0.0);
    let mean_snr_db = report
        .as_ref()
        .map(|rep| rep.mean_enf_snr_db as f32)
        .unwrap_or(0.0);

    let timeline_state = ForensicEnfTimelineState {
        exhibit_label: "一号原始录音检材".to_string(),
        grid_standard_label_zh: "五十赫兹交流电网制式".to_string(),
        verdict_label_zh: "鉴真结论：检出疑似剪辑或相位断层".to_string(),
        verdict_tampered: true,
        ncc_score,
        mean_snr_db,
        audition_mode_index: 1,
        selected_pin_index: Some(0),
        points,
        anomaly_pins,
    };

    let events = custody
        .ledger
        .iter()
        .map(|ev| CustodyEventRowVm {
            seq_index: ev.seq_index,
            action_label_zh: match ev.action {
                CustodyActionKind::ExhibitIngested => "原始检材登记".to_string(),
                CustodyActionKind::WorkingCopyDerived => "派生只读副本".to_string(),
                CustodyActionKind::HashVerified => "检材哈希核验".to_string(),
                CustodyActionKind::FilterRecipeApplied => "应用滤波配方".to_string(),
                CustodyActionKind::CustodyTransferred => "保管权移交".to_string(),
                CustodyActionKind::CourtReportSealed => "质证报告封存".to_string(),
            },
            operator_badge_id: ev.operator_badge_id.clone(),
            summary_zh: ev.summary_zh.clone(),
            link_hash_short_hex: format!("{:08X}", (ev.link_hash & 0xFFFF_FFFF) as u32),
            verified: true,
        })
        .collect();

    let custody_state = ForensicCustodyAuditState {
        case_number: custody.case_number,
        laboratory_name: custody.laboratory_name,
        exhibit_readonly_locked: audit
            .as_ref()
            .map(|rep| rep.all_originals_read_only)
            .unwrap_or(true),
        chain_intact: audit.as_ref().map(|rep| rep.chain_intact).unwrap_or(true),
        sealed: custody.sealed,
        notch_enabled: true,
        notch_harmonics: recipe.notch_harmonics,
        presence_boost_db: recipe.presence_boost_db as f32,
        selected_event_index: Some(1),
        events,
    };

    (timeline_state, custody_state)
}

#[test]
fn forensic_enf_wave2_combined_views_budget_and_four_themes() {
    assert!(!TIMELINE_COPY_CATALOG.is_empty());
    assert!(!CUSTODY_COPY_CATALOG.is_empty());

    let (mut timeline, mut custody) = build_combined_showcase_states();
    reduce_forensic_enf_timeline_action(
        &mut timeline,
        ForensicEnfTimelineAction::SwitchAuditionMode(2),
    );
    assert_eq!(timeline.audition_mode_index, 2);

    reduce_forensic_custody_audit_action(
        &mut custody,
        ForensicCustodyAuditAction::AdjustPresenceBoostDb(1.5),
    );
    assert!((custody.presence_boost_db - 4.5).abs() <= 1.0e-5);

    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme in themes {
        let (left_cmds, left_stats) =
            build_forensic_enf_timeline_commands(&timeline, theme, 740.0, 760.0);
        let (right_cmds, right_stats) =
            build_forensic_custody_audit_commands(&custody, theme, 540.0, 760.0);
        assert!(!left_cmds.is_empty());
        assert!(!right_cmds.is_empty());
        assert!(left_stats.within_budget);
        assert!(right_stats.within_budget);
        assert!(left_stats.primitive_count <= FORENSIC_ENF_TIMELINE_DRAW2D_BUDGET);
        assert!(right_stats.primitive_count <= FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET);
        let combined = left_stats.primitive_count + right_stats.primitive_count;
        assert!(combined <= FORENSIC_ENF_COMBINED_DRAW2D_BUDGET);
        assert!(combined <= 2400);
    }
}

#[test]
fn forensic_enf_wave2_dark_1280x760_offscreen_preview() {
    let (timeline, custody) = build_combined_showcase_states();
    let app = ForensicWorkbenchHarnessApp {
        timeline,
        custody,
        theme: DawThemeId::Dark,
        width: 1280.0,
        height: 760.0,
    };
    let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 760) else {
        return;
    };
    harness
        .runtime_mut()
        .set_theme(DawThemeId::Dark.theme_kind());
    let Ok(img) = harness.render_frame(0.0) else {
        return;
    };
    if let Some(dir) = std::env::var_os("FORENSIC_CAPTURE_DIR").map(PathBuf::from) {
        let _ = fs::create_dir_all(&dir);
        let _ = img.save_png(dir.join("forensic_enf_wave2_dark_1280x760.png"));
    }
}
