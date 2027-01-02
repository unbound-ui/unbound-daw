use super::*;

fn sample_region(
    id: &str,
    track: &str,
    start: u64,
    end: u64,
    channels: u16,
    fx: bool,
) -> SourceRegionSpec {
    SourceRegionSpec {
        region_id: String::from(id),
        track_id: String::from(track),
        start_frame: start,
        end_frame: end,
        channels,
        has_tail_fx: fx,
        label: String::from("测试片段"),
    }
}

#[test]
fn presets_are_valid_and_distinct() {
    let studio = BounceInPlaceConfig::studio_default();
    let reverb = BounceInPlaceConfig::reverb_tail_auto();
    let stem = BounceInPlaceConfig::stem_freeze_dry();
    let tight = BounceInPlaceConfig::tight_transient_cut();
    assert!(studio.validate().is_ok());
    assert!(reverb.validate().is_ok());
    assert!(stem.validate().is_ok());
    assert!(tight.validate().is_ok());
    assert_ne!(studio.fingerprint_fnv64(), reverb.fingerprint_fnv64());
    assert_ne!(reverb.fingerprint_fnv64(), stem.fingerprint_fnv64());
    assert_ne!(stem.fingerprint_fnv64(), tight.fingerprint_fnv64());
    assert_eq!(tight.tail_budget_frames(), 0);
}

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = BounceInPlaceConfig::studio_default();
    cfg.sample_rate_hz = 1_000;
    let err = match cfg.validate() {
        Ok(()) => return,
        Err(e) => e,
    };
    assert!(err.message_zh().contains("采样率无效"));

    let mut cfg2 = BounceInPlaceConfig::studio_default();
    cfg2.tail_mode = TailHandlingMode::HybridCap;
    cfg2.fixed_tail_ms = 5_000;
    cfg2.max_tail_ms = 1_000;
    let err2 = match cfg2.validate() {
        Ok(()) => return,
        Err(e) => e,
    };
    assert!(err2.message_zh().contains("尾音时长无效"));

    let mut cfg3 = BounceInPlaceConfig::studio_default();
    cfg3.silence_threshold_db = 3.0;
    let err3 = match cfg3.validate() {
        Ok(()) => return,
        Err(e) => e,
    };
    assert!(err3.message_zh().contains("静音阈值无效"));
}

#[test]
fn plan_orders_regions_and_computes_deterministic_fingerprint() {
    let req_a = BounceRequest {
        request_id: String::from("bip-001"),
        target_track_id: String::from("trk-bip"),
        create_new_track: true,
        regions: vec![
            sample_region("r2", "trk-1", 48_000, 96_000, 2, true),
            sample_region("r1", "trk-1", 0, 24_000, 2, false),
        ],
        selection_start_frame: None,
        selection_end_frame: None,
        config: BounceInPlaceConfig::studio_default(),
    };
    let req_b = BounceRequest {
        regions: vec![
            sample_region("r1", "trk-1", 0, 24_000, 2, false),
            sample_region("r2", "trk-1", 48_000, 96_000, 2, true),
        ],
        ..req_a.clone()
    };

    let plan_a = match plan_bounce_in_place(&req_a) {
        Ok(p) => p,
        Err(e) => panic_test_msg(&e.message_zh()),
    };
    let plan_b = match plan_bounce_in_place(&req_b) {
        Ok(p) => p,
        Err(e) => panic_test_msg(&e.message_zh()),
    };
    assert_eq!(plan_a.fingerprint, plan_b.fingerprint);
    assert_eq!(plan_a.dispositions[0].region_id, "r1");
    assert_eq!(plan_a.dispositions[1].region_id, "r2");
    assert_eq!(plan_a.render_start_frame, 0);
    assert_eq!(plan_a.content_frames, 96_000);
    assert_eq!(plan_a.tail_budget_frames, 15_000 * 48);
    assert!(plan_a.any_tail_fx);
    assert_eq!(plan_a.target_channels, 2);
}

#[test]
fn plan_rejects_duplicate_and_channel_mismatch() {
    let dup_req = BounceRequest {
        request_id: String::from("dup-1"),
        target_track_id: String::from("trk-out"),
        create_new_track: false,
        regions: vec![
            sample_region("same", "t1", 0, 100, 2, false),
            sample_region("same", "t1", 200, 300, 2, false),
        ],
        selection_start_frame: None,
        selection_end_frame: None,
        config: BounceInPlaceConfig::studio_default(),
    };
    assert!(matches!(
        plan_bounce_in_place(&dup_req),
        Err(BounceSpecError::DuplicateRegionId(_))
    ));

    let ch_req = BounceRequest {
        request_id: String::from("ch-1"),
        target_track_id: String::from("trk-out"),
        create_new_track: false,
        regions: vec![
            sample_region("a", "t1", 0, 100, 1, false),
            sample_region("b", "t1", 200, 300, 2, false),
        ],
        selection_start_frame: None,
        selection_end_frame: None,
        config: BounceInPlaceConfig::studio_default(),
    };
    assert!(matches!(
        plan_bounce_in_place(&ch_req),
        Err(BounceSpecError::ChannelMismatch { .. })
    ));
}

#[test]
fn tail_trim_auto_detects_silence_and_applies_fade() {
    let mut cfg = BounceInPlaceConfig::studio_default();
    cfg.sample_rate_hz = 8_000;
    cfg.tail_mode = TailHandlingMode::AutoDetectSilence;
    cfg.max_tail_ms = 500;
    cfg.silence_threshold_db = -40.0;
    cfg.silence_hold_ms = 50;
    cfg.tail_edge_mode = TailTrimEdgeMode::LinearFadeOut;
    cfg.fade_out_ms = 20;

    let mut buf = vec![0.0f32; 3_200];
    for s in &mut buf[0..800] {
        *s = 0.5;
    }
    for s in &mut buf[800..1_280] {
        *s = 0.2;
    }

    let report = match analyze_and_trim_tail(&buf, 1, 800, &cfg) {
        Ok(r) => r,
        Err(e) => panic_test_msg(&e.message_zh()),
    };
    assert_eq!(report.stop_reason, TailStopReason::SilenceHoldElapsed);
    assert_eq!(report.kept_tail_frames, 480);
    assert_eq!(report.output_total_frames, 1_280);
    assert_eq!(report.trimmed_frames, 1_920);
    assert_eq!(report.applied_fade_frames, 160);
    assert!(report.trimmed_samples[1_279].abs() < 1.0e-6);
}

#[test]
fn tail_trim_hybrid_cap_respects_fixed_minimum() {
    let mut cfg = BounceInPlaceConfig::studio_default();
    cfg.sample_rate_hz = 8_000;
    cfg.tail_mode = TailHandlingMode::HybridCap;
    cfg.fixed_tail_ms = 80;
    cfg.max_tail_ms = 300;
    cfg.silence_threshold_db = -40.0;
    cfg.silence_hold_ms = 20;
    cfg.fade_out_ms = 0;
    cfg.tail_edge_mode = TailTrimEdgeMode::HardCut;

    let mut buf = vec![0.0f32; 3_200];
    for s in &mut buf[0..400] {
        *s = 0.4;
    }

    let report = match analyze_and_trim_tail(&buf, 1, 400, &cfg) {
        Ok(r) => r,
        Err(e) => panic_test_msg(&e.message_zh()),
    };
    assert_eq!(report.kept_tail_frames, 640);
    assert_eq!(report.stop_reason, TailStopReason::SilenceHoldElapsed);
}

#[test]
fn normalize_peak_adjusts_gain_and_audit_warns() {
    let mut cfg = BounceInPlaceConfig::studio_default();
    cfg.sample_rate_hz = 8_000;
    cfg.tail_mode = TailHandlingMode::CutAtRegionEnd;
    cfg.tail_edge_mode = TailTrimEdgeMode::HardCut;
    cfg.fade_out_ms = 0;
    cfg.normalize_mode = NormalizeMode::PeakDb;
    cfg.normalize_target_db = -6.0;
    cfg.dither = DitherOption::Tpdf;
    cfg.source_handling = SourceHandling::DeleteOriginal;

    let buf = vec![0.25f32; 200];
    let report = match analyze_and_trim_tail(&buf, 2, 100, &cfg) {
        Ok(r) => r,
        Err(e) => panic_test_msg(&e.message_zh()),
    };
    assert!((report.peak_db_after - (-6.0)).abs() < 0.05);
    assert!(report.applied_gain_db > 5.9);

    let req = BounceRequest {
        request_id: String::from("audit-1"),
        target_track_id: String::from("trk-bip"),
        create_new_track: false,
        regions: vec![sample_region("a", "t1", 0, 100, 2, true)],
        selection_start_frame: None,
        selection_end_frame: None,
        config: cfg,
    };
    let plan = match plan_bounce_in_place(&req) {
        Ok(p) => p,
        Err(e) => panic_test_msg(&e.message_zh()),
    };
    let audit = audit_bounce_plan(&plan);
    assert!(audit.warning_count >= 2);
}

#[test]
fn manifest_manages_plans_deterministically() {
    let mut manifest = BatchBounceManifest::new();
    let req1 = BounceRequest {
        request_id: String::from("b-plan"),
        target_track_id: String::from("t-b"),
        create_new_track: true,
        regions: vec![sample_region("r1", "t1", 0, 1000, 2, false)],
        selection_start_frame: None,
        selection_end_frame: None,
        config: BounceInPlaceConfig::tight_transient_cut(),
    };
    let req2 = BounceRequest {
        request_id: String::from("a-plan"),
        target_track_id: String::from("t-a"),
        create_new_track: true,
        regions: vec![sample_region("r2", "t2", 0, 2000, 2, false)],
        selection_start_frame: None,
        selection_end_frame: None,
        config: BounceInPlaceConfig::tight_transient_cut(),
    };
    let p1 = match plan_bounce_in_place(&req1) {
        Ok(p) => p,
        Err(e) => panic_test_msg(&e.message_zh()),
    };
    let p2 = match plan_bounce_in_place(&req2) {
        Ok(p) => p,
        Err(e) => panic_test_msg(&e.message_zh()),
    };
    assert!(manifest.insert(p1).is_ok());
    assert!(manifest.insert(p2).is_ok());
    assert_eq!(manifest.len(), 2);
    assert_eq!(manifest.ordered_ids(), vec!["a-plan", "b-plan"]);
    assert_eq!(manifest.total_budget_frames(), 3000);
    assert!(manifest.remove("a-plan").is_ok());
    assert!(matches!(
        manifest.remove("missing"),
        Err(BounceSpecError::MissingPlanId(_))
    ));
}

fn panic_test_msg(msg: &str) -> ! {
    assert!(false, "{}", msg);
    loop {}
}
