use super::*;
use core::f64::consts::PI;
use std::collections::{BTreeMap, BTreeSet};

fn make_sine(freq_hz: f64, sample_rate_hz: u32, frames: usize, amplitude: f64) -> Vec<f64> {
    let mut out = Vec::with_capacity(frames);
    let sr = f64::from(sample_rate_hz);
    for idx in 0..frames {
        let phase = 2.0 * PI * freq_hz * (idx as f64) / sr;
        out.push(phase.sin() * amplitude);
    }
    out
}

fn make_sample_stem_context(
    stem_id: &str,
    stem_name: &str,
    group_name: &str,
    index_one_based: usize,
    layout: ChannelLayout,
) -> StemNamingContext {
    StemNamingContext {
        stem_id: String::from(stem_id),
        project_name: String::from("交响乐 混音:主工程"),
        stem_name: String::from(stem_name),
        group_name: String::from(group_name),
        index_one_based,
        layout,
        sample_rate_hz: 48_000,
        sample_format: SampleFormat::Pcm24,
        target_lufs_tenths: Some(-140),
        take_label: String::from("Take 01"),
        date_stamp: String::from("2027-01-02"),
    }
}

#[test]
fn naming_template_validation_and_sanitization_work() -> Result<(), StemExportDitherError> {
    assert_eq!(spec_schema_version(), 1);
    assert_eq!(max_filename_length(), 180);

    let mut cfg = StemNamingConfig::default_config();
    cfg.validate()?;

    assert_eq!(
        sanitize_filename_component("Lead / Vocal:*?<>| ", true, false),
        "Lead_Vocal"
    );
    assert_eq!(sanitize_filename_component("CON", true, false), "CON_stem");
    assert_eq!(
        sanitize_filename_component("   ...___   ", true, true),
        "untitled"
    );

    cfg.template = String::from("{project}_{unknown}");
    assert!(matches!(
        cfg.validate(),
        Err(StemExportDitherError::UnknownTemplateToken(_))
    ));

    cfg.template = String::from("{project}_{stem");
    assert!(matches!(
        cfg.validate(),
        Err(StemExportDitherError::UnclosedTemplateToken(_))
    ));

    cfg.template = String::from("   ");
    assert!(matches!(
        cfg.validate(),
        Err(StemExportDitherError::EmptyTemplate)
    ));
    Ok(())
}

#[test]
fn collision_policies_resolve_deterministically() -> Result<(), StemExportDitherError> {
    let stems = vec![
        make_sample_stem_context("s1", "Drums", "Rhythm", 1, ChannelLayout::Stereo),
        make_sample_stem_context("s2", "drums", "Rhythm", 2, ChannelLayout::Stereo),
        make_sample_stem_context("s3", "DRUMS", "Rhythm", 3, ChannelLayout::Surround51),
    ];

    let mut cfg = StemNamingConfig::default_config();
    cfg.template = String::from("{stem}_{bit}");
    cfg.collision_policy = CollisionPolicy::Reject;
    assert!(matches!(
        resolve_stem_export_paths(&cfg, &stems),
        Err(StemExportDitherError::FilenameCollision(_, _, _))
    ));

    cfg.collision_policy = CollisionPolicy::AppendNumericSuffix;
    let numeric = resolve_stem_export_paths(&cfg, &stems)?;
    assert_eq!(numeric.len(), 3);
    assert_eq!(numeric[0].relative_path, "Drums_24bit.wav");
    assert!(!numeric[0].collision_resolved);
    assert_eq!(numeric[1].relative_path, "drums_24bit_02.wav");
    assert!(numeric[1].collision_resolved);
    assert_eq!(numeric[2].relative_path, "DRUMS_24bit_03.wav");

    cfg.collision_policy = CollisionPolicy::AppendChannelTagThenNumeric;
    let ch_tag = resolve_stem_export_paths(&cfg, &stems)?;
    assert_eq!(ch_tag[1].relative_path, "drums_24bit_2.0.wav");
    assert_eq!(ch_tag[2].relative_path, "DRUMS_24bit_5.1.wav");

    cfg.collision_policy = CollisionPolicy::AppendShortHash;
    cfg.subfolder_grouping = SubfolderGrouping::ByGroup;
    let hashed = resolve_stem_export_paths(&cfg, &stems)?;
    assert!(hashed[0].relative_path.starts_with("Rhythm/"));
    assert!(hashed[1].collision_resolved);
    let unique: BTreeSet<String> = hashed
        .iter()
        .map(|p| p.relative_path.to_ascii_lowercase())
        .collect();
    assert_eq!(unique.len(), 3);
    Ok(())
}

#[test]
fn container_and_channel_layout_guards_work() {
    let mut cfg = StemNamingConfig::default_config();
    cfg.container = ExportContainer::Flac;
    let mut ctx = make_sample_stem_context("s1", "Master", "Mix", 1, ChannelLayout::Stereo);
    ctx.sample_format = SampleFormat::Float32;
    assert!(matches!(
        resolve_stem_export_paths(&cfg, &[ctx]),
        Err(StemExportDitherError::InvalidDitherConfiguration(_))
    ));

    assert!(matches!(
        ChannelLayout::Custom(0).validate(),
        Err(StemExportDitherError::InvalidChannelLayout(0))
    ));
    assert_eq!(ChannelLayout::Atmos714.channel_labels().len(), 12);
    assert_eq!(ChannelLayout::Atmos714.loudness_channel_weights()[3], 0.0);
}

#[test]
fn dither_plan_selection_handles_bit_depth_and_high_sample_rate()
-> Result<(), StemExportDitherError> {
    let req_16_48k = DitherSelectionRequest {
        source_format: SampleFormat::Float32,
        target_format: SampleFormat::Pcm16,
        sample_rate_hz: 48_000,
        requested_mode: None,
        requested_shaping: None,
        auto_gate_silence: true,
        master_seed: 42,
    };
    let plan_16 = select_dither_plan(&req_16_48k)?;
    assert_eq!(plan_16.effective_mode, DitherMode::HighPassTpdf);
    assert_eq!(
        plan_16.effective_shaping,
        NoiseShapingProfile::ModifiedEWeighted
    );
    assert!(plan_16.dither_applied);

    let req_16_96k = DitherSelectionRequest {
        source_format: SampleFormat::Float64,
        target_format: SampleFormat::Pcm16,
        sample_rate_hz: 96_000,
        requested_mode: Some(DitherMode::Tpdf),
        requested_shaping: Some(NoiseShapingProfile::FWeighted),
        auto_gate_silence: false,
        master_seed: 99,
    };
    let plan_96k = select_dither_plan(&req_16_96k)?;
    assert_eq!(plan_96k.effective_shaping, NoiseShapingProfile::FirstOrder);
    assert!(plan_96k.rationale.contains("高采样率"));

    let req_float = DitherSelectionRequest {
        source_format: SampleFormat::Float64,
        target_format: SampleFormat::Float32,
        sample_rate_hz: 48_000,
        requested_mode: None,
        requested_shaping: None,
        auto_gate_silence: false,
        master_seed: 1,
    };
    let plan_float = select_dither_plan(&req_float)?;
    assert!(!plan_float.dither_applied);
    assert_eq!(plan_float.effective_mode, DitherMode::None);

    let invalid_float_dither = DitherSelectionRequest {
        requested_mode: Some(DitherMode::Tpdf),
        ..req_float
    };
    assert!(matches!(
        select_dither_plan(&invalid_float_dither),
        Err(StemExportDitherError::InvalidDitherConfiguration(_))
    ));

    let invalid_shaping = DitherSelectionRequest {
        source_format: SampleFormat::Float32,
        target_format: SampleFormat::Pcm24,
        sample_rate_hz: 48_000,
        requested_mode: Some(DitherMode::None),
        requested_shaping: Some(NoiseShapingProfile::FirstOrder),
        auto_gate_silence: false,
        master_seed: 7,
    };
    assert!(matches!(
        select_dither_plan(&invalid_shaping),
        Err(StemExportDitherError::InvalidDitherConfiguration(_))
    ));
    Ok(())
}

#[test]
fn dither_quantizer_pcm16_pcm24_float_and_determinism() -> Result<(), StemExportDitherError> {
    let left = make_sine(1_000.0, 48_000, 1_024, 0.5);
    let right = make_sine(440.0, 48_000, 1_024, 0.35);

    let req = DitherSelectionRequest {
        source_format: SampleFormat::Float64,
        target_format: SampleFormat::Pcm16,
        sample_rate_hz: 48_000,
        requested_mode: Some(DitherMode::Tpdf),
        requested_shaping: Some(NoiseShapingProfile::SecondOrder),
        auto_gate_silence: true,
        master_seed: 0x1234_5678,
    };
    let plan = select_dither_plan(&req)?;

    let mut q_a = DitherQuantizer::new(SampleFormat::Pcm16, 2, plan.clone())?;
    let mut q_b = DitherQuantizer::new(SampleFormat::Pcm16, 2, plan)?;
    let res_a = q_a.process_block(&[&left, &right], 1.0)?;
    let res_b = q_b.process_block(&[&left, &right], 1.0)?;
    assert_eq!(res_a.block_checksum, res_b.block_checksum);
    assert_eq!(res_a.encoded, res_b.encoded);
    assert_eq!(res_a.stats.clipped_samples, 0);
    assert!(res_a.stats.quantization_error_rms() < 0.0005);

    for sample in [-8_388_608_i32, -1_234_567, 0, 1, 8_388_607] {
        assert_eq!(decode_i24_le(encode_i24_le(sample)), sample);
    }

    let req24 = DitherSelectionRequest {
        source_format: SampleFormat::Float64,
        target_format: SampleFormat::Pcm24,
        sample_rate_hz: 48_000,
        requested_mode: Some(DitherMode::Tpdf),
        requested_shaping: Some(NoiseShapingProfile::Flat),
        auto_gate_silence: true,
        master_seed: 77,
    };
    let plan24 = select_dither_plan(&req24)?;
    let mut q24 = DitherQuantizer::new(SampleFormat::Pcm24, 2, plan24)?;
    let mut dirty = vec![0.0_f64; 64];
    dirty[0] = f64::NAN;
    dirty[1] = f64::INFINITY;
    dirty[2] = 1.5;
    dirty[3] = -1.5;
    let res24 = q24.process_block(&[&dirty, &dirty], 1.0)?;
    assert_eq!(res24.stats.sanitized_non_finite_samples, 4);
    assert_eq!(res24.stats.clipped_samples, 4);
    assert!(res24.stats.silence_gated_samples >= 100);
    if let EncodedAudioBlock::Pcm24LeBytes(ch_bytes) = res24.encoded {
        assert_eq!(ch_bytes[0].len(), 64 * 3);
        assert_eq!(
            decode_i24_le([ch_bytes[0][6], ch_bytes[0][7], ch_bytes[0][8]]),
            8_388_607
        );
        assert_eq!(
            decode_i24_le([ch_bytes[0][9], ch_bytes[0][10], ch_bytes[0][11]]),
            -8_388_608
        );
    } else {
        return Err(StemExportDitherError::InvalidDitherConfiguration(
            String::from("期望输出 24-bit PCM 字节块"),
        ));
    }

    let plan_f32 = select_dither_plan(&DitherSelectionRequest {
        source_format: SampleFormat::Float64,
        target_format: SampleFormat::Float32,
        sample_rate_hz: 48_000,
        requested_mode: None,
        requested_shaping: None,
        auto_gate_silence: false,
        master_seed: 5,
    })?;
    let mut q_f32 = DitherQuantizer::new(SampleFormat::Float32, 1, plan_f32)?;
    let res_f32 = q_f32.process_block(&[&left[..32]], 0.5)?;
    assert!(matches!(res_f32.encoded, EncodedAudioBlock::Float32(_)));
    Ok(())
}

#[test]
fn loudness_analysis_and_normalization_gain_respect_true_peak_ceiling()
-> Result<(), StemExportDitherError> {
    let sr = 48_000;
    let frames = 48_000;
    let left = make_sine(1_000.0, sr, frames, 0.25);
    let right = make_sine(1_000.0, sr, frames, 0.25);
    let analysis = analyze_multichannel_loudness(&[&left, &right], ChannelLayout::Stereo, sr)?;

    assert!(analysis.integrated_lufs > -16.0 && analysis.integrated_lufs < -9.0);
    assert!(analysis.true_peak_dbtp >= analysis.sample_peak_dbfs - 0.05);
    assert!(analysis.gated_block_count >= 5);

    let policy_backoff = NormalizationPolicy {
        mode: NormalizationMode::IntegratedLufsWithTruePeakCeiling,
        standard: LoudnessStandard::StreamingStandard,
        max_boost_db: 18.0,
        max_cut_db: 18.0,
        allow_gain_backoff_for_true_peak: true,
    };
    let decision = compute_normalization_gain(&analysis, &policy_backoff)?;
    assert!(decision.predicted_true_peak_dbtp <= -1.0 + 1e-6);

    let hot_analysis = LoudnessAnalysis {
        integrated_lufs: -20.0,
        momentary_max_lufs: -18.0,
        sample_peak_dbfs: -2.0,
        true_peak_dbtp: -1.5,
        gated_block_count: 10,
    };
    let backed = compute_normalization_gain(&hot_analysis, &policy_backoff)?;
    assert_eq!(backed.peak_protection, PeakProtectionAction::GainBackedOff);
    assert!((backed.predicted_true_peak_dbtp - (-1.0)).abs() < 1e-6);

    let policy_limiter = NormalizationPolicy {
        allow_gain_backoff_for_true_peak: false,
        ..policy_backoff.clone()
    };
    let limited = compute_normalization_gain(&hot_analysis, &policy_limiter)?;
    assert_eq!(
        limited.peak_protection,
        PeakProtectionAction::SoftLimiterRequired
    );
    assert!(limited.required_limiter_reduction_db > 5.0);

    let off_policy = NormalizationPolicy {
        mode: NormalizationMode::Off,
        ..policy_backoff
    };
    let off_dec = compute_normalization_gain(&hot_analysis, &off_policy)?;
    assert_eq!(off_dec.applied_gain_db, 0.0);
    assert_eq!(off_dec.applied_linear_gain, 1.0);
    Ok(())
}

#[test]
fn batch_relative_normalization_preserves_inter_stem_balance() -> Result<(), StemExportDitherError>
{
    let mut analyses = BTreeMap::new();
    analyses.insert(
        String::from("drums"),
        LoudnessAnalysis {
            integrated_lufs: -18.0,
            momentary_max_lufs: -15.0,
            sample_peak_dbfs: -4.0,
            true_peak_dbtp: -3.5,
            gated_block_count: 12,
        },
    );
    analyses.insert(
        String::from("vocal"),
        LoudnessAnalysis {
            integrated_lufs: -22.0,
            momentary_max_lufs: -19.0,
            sample_peak_dbfs: -9.0,
            true_peak_dbtp: -8.5,
            gated_block_count: 12,
        },
    );

    let policy = NormalizationPolicy {
        mode: NormalizationMode::BatchRelativeGroup,
        standard: LoudnessStandard::StreamingStandard,
        max_boost_db: 12.0,
        max_cut_db: 12.0,
        allow_gain_backoff_for_true_peak: true,
    };
    let decisions = compute_batch_relative_gains(&analyses, Some("drums"), &policy)?;
    let drums_dec = match decisions.get("drums") {
        Some(d) => d,
        None => return Err(StemExportDitherError::JobNotFound(String::from("drums"))),
    };
    let vocal_dec = match decisions.get("vocal") {
        Some(d) => d,
        None => return Err(StemExportDitherError::JobNotFound(String::from("vocal"))),
    };

    assert!((drums_dec.applied_gain_db - vocal_dec.applied_gain_db).abs() < 1e-9);
    assert!(drums_dec.predicted_true_peak_dbtp <= -1.0 + 1e-6);
    assert!(
        ((drums_dec.predicted_integrated_lufs - vocal_dec.predicted_integrated_lufs) - 4.0).abs()
            < 1e-6
    );
    Ok(())
}

#[test]
fn surround_51_lfe_channel_has_zero_loudness_weight() {
    let sr = 48_000;
    let frames = 24_000;
    let silence = vec![0.0_f64; frames];
    let lfe_burst = make_sine(60.0, sr, frames, 0.9);
    let res = analyze_multichannel_loudness(
        &[&silence, &silence, &silence, &lfe_burst, &silence, &silence],
        ChannelLayout::Surround51,
        sr,
    );
    assert!(matches!(
        res,
        Err(StemExportDitherError::SilentProgramMaterial)
    ));
}

#[test]
fn manifest_state_machine_checkpoint_resume_and_integrity() -> Result<(), StemExportDitherError> {
    let naming = StemNamingConfig::default_config();
    let policy = NormalizationPolicy {
        mode: NormalizationMode::IntegratedLufsWithTruePeakCeiling,
        standard: LoudnessStandard::EbuR128,
        max_boost_db: 12.0,
        max_cut_db: 12.0,
        allow_gain_backoff_for_true_peak: true,
    };
    let fp = compute_config_fingerprint(
        &naming,
        SampleFormat::Pcm24,
        48_000,
        DitherMode::Tpdf,
        NoiseShapingProfile::Flat,
        &policy,
    );

    let mut manifest = ExportManifest::new(
        String::from("batch-20270102-001"),
        String::from("电影配乐总谱"),
        String::from("exports/stems"),
        fp,
        1_700_000_000_000,
    )?;

    let make_job = |id: &str, name: &str| StemExportJob {
        job_id: String::from(id),
        stem_name: String::from(name),
        relative_output_path: format!("{name}.wav"),
        layout: ChannelLayout::Stereo,
        sample_rate_hz: 48_000,
        sample_format: SampleFormat::Pcm24,
        total_frames: 96_000,
        state: JobState::Pending,
        attempt_count: 0,
        max_retries: 2,
        applied_gain_db: Some(-1.25),
        checkpoint: None,
        final_checksum: None,
    };

    manifest.add_job(make_job("job-1", "Strings"), 1_700_000_000_100)?;
    manifest.add_job(make_job("job-2", "Brass"), 1_700_000_000_200)?;
    manifest.add_job(make_job("job-3", "Percussion"), 1_700_000_000_300)?;
    manifest.add_job(make_job("job-4", "Choir"), 1_700_000_000_400)?;

    assert!(matches!(
        manifest.transition_job("job-1", JobState::Completed, 1_700_000_000_500),
        Err(StemExportDitherError::InvalidStateTransition(_, _, _))
    ));

    manifest.transition_job("job-1", JobState::Analyzing, 1_700_000_001_000)?;
    manifest.transition_job("job-1", JobState::Rendering, 1_700_000_002_000)?;
    manifest.transition_job("job-1", JobState::Verifying, 1_700_000_003_000)?;
    manifest.mark_completed("job-1", 0xdead_beef_cafe_0001, 1_700_000_004_000)?;

    manifest.transition_job("job-2", JobState::Rendering, 1_700_000_005_000)?;
    manifest.record_checkpoint(
        "job-2",
        ExportCheckpoint {
            completed_frames: 48_000,
            total_frames: 96_000,
            last_chunk_index: 11,
            rolling_checksum: 0x0011_2233_4455_6677,
            dither_rng_states: vec![0xaaaa, 0xbbbb],
            temp_output_path: String::from("exports/stems/.tmp/Brass.part"),
            updated_epoch_ms: 1_700_000_006_000,
        },
    )?;
    assert!(matches!(
        manifest.record_checkpoint(
            "job-2",
            ExportCheckpoint {
                completed_frames: 32_000,
                total_frames: 96_000,
                last_chunk_index: 12,
                rolling_checksum: 0x0011_2233_4455_6678,
                dither_rng_states: vec![0xaaab, 0xbbbc],
                temp_output_path: String::from("exports/stems/.tmp/Brass.part"),
                updated_epoch_ms: 1_700_000_007_000,
            },
        ),
        Err(StemExportDitherError::CheckpointValidationFailed(_, _))
    ));
    manifest.transition_job("job-2", JobState::Paused, 1_700_000_008_000)?;

    manifest.transition_job("job-3", JobState::Rendering, 1_700_000_009_000)?;
    manifest.transition_job(
        "job-3",
        JobState::Failed {
            error_code: String::from("IO_DISK_FULL"),
            message: String::from("目标磁盘可用空间不足"),
            retryable: false,
        },
        1_700_000_010_000,
    )?;

    let digest = manifest.manifest_digest();
    manifest.verify_integrity(digest)?;
    assert!(matches!(
        manifest.verify_integrity(digest ^ 0xff),
        Err(StemExportDitherError::ManifestIntegrityMismatch(_, _))
    ));

    let mut temp_files = BTreeSet::new();
    temp_files.insert(String::from("exports/stems/.tmp/Brass.part"));

    assert!(matches!(
        manifest.plan_resume(fp ^ 1, &temp_files),
        Err(StemExportDitherError::ManifestFingerprintMismatch(_, _))
    ));

    let plan = manifest.plan_resume(fp, &temp_files)?;
    assert_eq!(plan.completed_count, 1);
    assert_eq!(plan.resumable_count, 1);
    assert_eq!(plan.restart_count, 1);
    assert_eq!(plan.blocked_count, 1);
    assert_eq!(
        plan.actions.get("job-2"),
        Some(&ResumeAction::ResumeFromCheckpoint {
            resume_frame: 48_000,
            next_chunk_index: 12,
        })
    );

    let summary = manifest.progress_summary();
    assert_eq!(summary.total_jobs, 4);
    assert_eq!(summary.completed_jobs, 1);
    assert_eq!(summary.failed_jobs, 1);
    assert_eq!(summary.completed_frames, 96_000 + 48_000);
    assert!(summary.estimated_remaining_bytes > 0);
    Ok(())
}

#[test]
fn all_error_display_messages_are_simplified_chinese() {
    let samples = vec![
        StemExportDitherError::EmptyTemplate,
        StemExportDitherError::UnclosedTemplateToken(3),
        StemExportDitherError::UnknownTemplateToken(String::from("foo")),
        StemExportDitherError::InvalidExportPath(String::from("路径非法")),
        StemExportDitherError::FilenameCollision(
            String::from("a.wav"),
            String::from("s1"),
            String::from("s2"),
        ),
        StemExportDitherError::InvalidSampleRate(1_000),
        StemExportDitherError::InvalidChannelLayout(0),
        StemExportDitherError::ChannelCountMismatch(2, 1),
        StemExportDitherError::FrameCountMismatch(1, 128, 64),
        StemExportDitherError::EmptyAudioBuffer,
        StemExportDitherError::SilentProgramMaterial,
        StemExportDitherError::DuplicateJobId(String::from("j1")),
        StemExportDitherError::JobNotFound(String::from("j2")),
        StemExportDitherError::ManifestIntegrityMismatch(1, 2),
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
