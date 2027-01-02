use std::collections::BTreeMap;
use std::f64::consts::PI;

use super::*;

fn synth_percussive_burst(
    buffer: &mut [f32],
    start_frame: usize,
    length_frames: usize,
    freq_hz: f64,
    amplitude: f64,
    sample_rate_hz: u32,
) {
    let sr = f64::from(sample_rate_hz);
    let end = (start_frame + length_frames).min(buffer.len());
    for idx in start_frame..end {
        let local = (idx - start_frame) as f64;
        let decay = (-local / (length_frames as f64 * 0.22)).exp();
        let phase = 2.0 * PI * freq_hz * (local / sr);
        let sample = (phase.sin() * amplitude * decay) as f32;
        buffer[idx] = (buffer[idx] + sample).clamp(-1.0, 1.0);
    }
}

fn build_four_hit_drum_loop(timebase: &AudioTimebase) -> Result<Vec<f32>, String> {
    let total_frames = timebase
        .ticks_to_frames(timebase.ticks_per_bar())
        .map_err(|err| err.to_string())? as usize;
    let mut buffer = vec![0.0_f32; total_frames];
    let step_ticks = timebase.grid_step_ticks(GrooveGridDivision::Quarter);
    let specs = [
        (0_u64, 90.0_f64, 0.92_f64),
        (step_ticks, 950.0_f64, 0.78_f64),
        (step_ticks * 2, 110.0_f64, 0.88_f64),
        (step_ticks * 3, 12_500.0_f64, 0.55_f64),
    ];
    for (tick, freq, amp) in specs {
        let frame = timebase
            .ticks_to_frames(tick)
            .map_err(|err| err.to_string())? as usize;
        synth_percussive_burst(
            &mut buffer,
            frame,
            3_200,
            freq,
            amp,
            timebase.sample_rate_hz,
        );
    }
    Ok(buffer)
}

#[test]
fn timebase_frame_tick_roundtrip_and_grid_math_are_deterministic() -> Result<(), String> {
    let tb = AudioTimebase::default();
    tb.validate().map_err(|err| err.to_string())?;
    assert_eq!(tb.ticks_per_bar(), 3_840);
    assert_eq!(tb.grid_step_ticks(GrooveGridDivision::Quarter), 960);
    assert_eq!(tb.grid_step_ticks(GrooveGridDivision::Eighth), 480);
    assert_eq!(tb.grid_step_ticks(GrooveGridDivision::Sixteenth), 240);
    assert_eq!(
        tb.grid_step_ticks(GrooveGridDivision::SixteenthTriplet),
        160
    );

    let frames_one_beat = tb.ticks_to_frames(960).map_err(|err| err.to_string())?;
    assert_eq!(frames_one_beat, 24_000);
    let back_ticks = tb
        .frames_to_ticks(frames_one_beat)
        .map_err(|err| err.to_string())?;
    assert_eq!(back_ticks, 960);
    Ok(())
}

#[test]
fn detect_transients_on_four_hit_loop_finds_all_hits_with_zero_crossing_snap() -> Result<(), String>
{
    let tb = AudioTimebase::default();
    let audio = build_four_hit_drum_loop(&tb)?;
    let cfg = TransientDetectionConfig::default();

    let report = TransientDetector::detect(AudioClipId(101), &audio, &tb, &cfg)
        .map_err(|err| err.to_string())?;
    assert_eq!(report.clip_id, AudioClipId(101));
    assert_eq!(report.markers.len(), 4);
    assert!(
        report
            .diagnostic_summary_zh
            .contains("检出 4 个有效瞬态切片标记")
    );

    let target_ticks = [0_u64, 960, 1_920, 2_880];
    for (marker, target_tick) in report.markers.iter().zip(target_ticks.iter()) {
        let diff = marker.tick_position.abs_diff(*target_tick);
        assert!(
            diff <= 20,
            "切片刻度 {} 偏离预期 {} 超过容差",
            marker.tick_position,
            target_tick
        );
        assert_eq!(marker.origin, SliceMarkerOrigin::AutoDetected);
        assert!(!marker.locked);
    }
    Ok(())
}

#[test]
fn detect_transients_respects_silence_and_rejects_invalid_inputs_in_chinese() -> Result<(), String>
{
    let tb = AudioTimebase::default();
    let cfg = TransientDetectionConfig::default();

    let empty_err = match TransientDetector::detect(AudioClipId(1), &[], &tb, &cfg) {
        Err(err) => err,
        Ok(_) => return Err("空缓冲区应当返回错误".to_owned()),
    };
    assert!(empty_err.to_string().contains("音频采样缓冲区为空"));

    let bad_samples = [0.0_f32, f32::NAN, 0.2_f32];
    let nan_err = match TransientDetector::detect(AudioClipId(1), &bad_samples, &tb, &cfg) {
        Err(err) => err,
        Ok(_) => return Err("包含非有限采样值时应当返回错误".to_owned()),
    };
    assert!(nan_err.to_string().contains("非有限浮点数值"));

    let silent = vec![0.0_f32; 4_096];
    let silent_report = TransientDetector::detect(AudioClipId(2), &silent, &tb, &cfg)
        .map_err(|err| err.to_string())?;
    assert!(silent_report.markers.is_empty());
    assert!(silent_report.noise_floor_dbfs <= -95.0);
    Ok(())
}

#[test]
fn min_slice_interval_suppresses_double_triggers() -> Result<(), String> {
    let tb = AudioTimebase::default();
    let mut audio = vec![0.0_f32; 48_000];
    synth_percussive_burst(&mut audio, 4_800, 1_000, 320.0, 0.9, tb.sample_rate_hz);
    synth_percussive_burst(&mut audio, 5_760, 1_000, 320.0, 0.85, tb.sample_rate_hz);
    synth_percussive_burst(&mut audio, 24_000, 1_000, 320.0, 0.9, tb.sample_rate_hz);

    let wide_cfg = TransientDetectionConfig {
        min_slice_interval_ms: 80.0,
        ..TransientDetectionConfig::default()
    };
    let wide_report = TransientDetector::detect(AudioClipId(7), &audio, &tb, &wide_cfg)
        .map_err(|err| err.to_string())?;
    assert_eq!(wide_report.markers.len(), 2);

    let tight_cfg = TransientDetectionConfig {
        min_slice_interval_ms: 10.0,
        sensitivity: 0.85,
        ..TransientDetectionConfig::default()
    };
    let tight_report = TransientDetector::detect(AudioClipId(7), &audio, &tb, &tight_cfg)
        .map_err(|err| err.to_string())?;
    assert_eq!(tight_report.markers.len(), 3);
    Ok(())
}

#[test]
fn slice_marker_session_supports_insert_move_lock_remove_and_intervals() -> Result<(), String> {
    let tb = AudioTimebase::default();
    let report = TransientAnalysisReport {
        clip_id: AudioClipId(9),
        total_frames: 48_000,
        algorithm: TransientAnalysisAlgorithm::EnergyFlux,
        markers: vec![SliceMarker {
            id: SliceMarkerId(1),
            frame_position: 12_000,
            tick_position: 480,
            peak_amplitude: 0.8,
            peak_dbfs: -1.93,
            spectral_brightness: 0.08,
            confidence: 0.95,
            locked: false,
            origin: SliceMarkerOrigin::AutoDetected,
        }],
        noise_floor_dbfs: -96.0,
        diagnostic_summary_zh: "初始测试报告".to_owned(),
    };

    let mut session =
        SliceMarkerSession::from_report(&report, tb).map_err(|err| err.to_string())?;
    let added = session
        .insert_manual_marker(24_000, 0.65, 0.35)
        .map_err(|err| err.to_string())?;
    assert_eq!(added.origin, SliceMarkerOrigin::UserInserted);
    assert_eq!(session.marker_count(), 2);

    session
        .set_marker_locked(SliceMarkerId(1), true)
        .map_err(|err| err.to_string())?;
    let lock_err = match session.move_marker(SliceMarkerId(1), 10_000) {
        Err(err) => err,
        Ok(_) => return Err("锁定标记不允许移动".to_owned()),
    };
    assert!(lock_err.to_string().contains("已锁定"));

    let moved = session
        .move_marker(added.id, 30_000)
        .map_err(|err| err.to_string())?;
    assert_eq!(moved.frame_position, 30_000);
    assert_eq!(moved.origin, SliceMarkerOrigin::UserAdjusted);

    let intervals = session.slice_intervals().map_err(|err| err.to_string())?;
    assert_eq!(intervals.len(), 2);
    assert_eq!(intervals[0].start_frame, 12_000);
    assert_eq!(intervals[0].end_frame, 30_000);
    assert_eq!(intervals[1].start_frame, 30_000);
    assert_eq!(intervals[1].end_frame, 48_000);

    let removed = session
        .remove_marker(added.id)
        .map_err(|err| err.to_string())?;
    assert_eq!(removed.id, added.id);
    assert_eq!(session.marker_count(), 1);
    Ok(())
}

#[test]
fn export_slices_spectral_drum_classification_maps_kick_snare_hihat() -> Result<(), String> {
    let tb = AudioTimebase::default();
    let audio = build_four_hit_drum_loop(&tb)?;
    let report = TransientDetector::detect(
        AudioClipId(20),
        &audio,
        &tb,
        &TransientDetectionConfig::default(),
    )
    .map_err(|err| err.to_string())?;
    let session = SliceMarkerSession::from_report(&report, tb).map_err(|err| err.to_string())?;

    let export_cfg = DrumKitExportConfig {
        mapping_mode: DrumKitMappingMode::SpectralDrumClassify {
            kick_note: 36,
            snare_note: 38,
            hihat_note: 42,
            low_split: 0.02,
            high_split: 0.25,
        },
        ..DrumKitExportConfig::default()
    };
    let plan =
        export_slices_to_midi_drum_kit(&session, &export_cfg).map_err(|err| err.to_string())?;

    assert_eq!(plan.notes.len(), 4);
    assert_eq!(plan.notes[0].role, DrumKitRole::Kick);
    assert_eq!(plan.notes[0].midi_note, 36);
    assert_eq!(plan.notes[1].role, DrumKitRole::Snare);
    assert_eq!(plan.notes[1].midi_note, 38);
    assert_eq!(plan.notes[2].role, DrumKitRole::Kick);
    assert_eq!(plan.notes[3].role, DrumKitRole::ClosedHiHat);
    assert_eq!(plan.notes[3].midi_note, 42);
    assert_eq!(plan.role_histogram.get(&DrumKitRole::Kick), Some(&2));
    assert_eq!(plan.role_histogram.get(&DrumKitRole::Snare), Some(&1));
    assert_eq!(plan.role_histogram.get(&DrumKitRole::ClosedHiHat), Some(&1));
    assert!(plan.summary_zh.contains("共映射 3 种鼓组音高"));
    Ok(())
}

#[test]
fn export_slices_chromatic_and_legato_overlap_trim_prevent_same_pitch_collision()
-> Result<(), String> {
    let tb = AudioTimebase::default();
    let report = TransientAnalysisReport {
        clip_id: AudioClipId(33),
        total_frames: 48_000,
        algorithm: TransientAnalysisAlgorithm::HighFrequencyContent,
        markers: vec![
            SliceMarker {
                id: SliceMarkerId(1),
                frame_position: 0,
                tick_position: 0,
                peak_amplitude: 0.9,
                peak_dbfs: -0.9,
                spectral_brightness: 0.1,
                confidence: 0.9,
                locked: false,
                origin: SliceMarkerOrigin::AutoDetected,
            },
            SliceMarker {
                id: SliceMarkerId(2),
                frame_position: 3_000,
                tick_position: 120,
                peak_amplitude: 0.5,
                peak_dbfs: -6.0,
                spectral_brightness: 0.1,
                confidence: 0.9,
                locked: false,
                origin: SliceMarkerOrigin::AutoDetected,
            },
        ],
        noise_floor_dbfs: -96.0,
        diagnostic_summary_zh: "重叠裁剪测试".to_owned(),
    };
    let session = SliceMarkerSession::from_report(&report, tb).map_err(|err| err.to_string())?;

    let single_cfg = DrumKitExportConfig {
        mapping_mode: DrumKitMappingMode::SingleNote {
            note: 36,
            role: DrumKitRole::Kick,
        },
        min_note_duration_ticks: 240,
        max_note_duration_ticks: 480,
        legato_trim_overlap: true,
        velocity_curve: VelocityMappingCurve::Compressed,
        ..DrumKitExportConfig::default()
    };
    let single_plan =
        export_slices_to_midi_drum_kit(&session, &single_cfg).map_err(|err| err.to_string())?;
    assert_eq!(single_plan.notes[0].duration_ticks, 120);
    assert!(single_plan.notes[0].velocity > single_plan.notes[1].velocity);

    let chrom_cfg = DrumKitExportConfig {
        mapping_mode: DrumKitMappingMode::ChromaticFromNote { base_note: 36 },
        velocity_curve: VelocityMappingCurve::Fixed(108),
        ..DrumKitExportConfig::default()
    };
    let chrom_plan =
        export_slices_to_midi_drum_kit(&session, &chrom_cfg).map_err(|err| err.to_string())?;
    assert_eq!(chrom_plan.notes[0].midi_note, 36);
    assert_eq!(chrom_plan.notes[1].midi_note, 37);
    assert_eq!(chrom_plan.notes[0].velocity, 108);
    assert_eq!(chrom_plan.notes[1].velocity, 108);
    Ok(())
}

#[test]
fn extract_groove_template_captures_swing_offsets_and_velocity_accents() -> Result<(), String> {
    let tb = AudioTimebase::default();
    let step = tb.grid_step_ticks(GrooveGridDivision::Sixteenth);
    let mut markers = Vec::new();
    let mut next_id = 1_u64;
    for slot in 0_u64..8 {
        let is_odd = slot % 2 == 1;
        let offset = if is_odd { 48_u64 } else { 0_u64 };
        let tick = slot * step + offset;
        let frame = tb.ticks_to_frames(tick).map_err(|err| err.to_string())?;
        let peak = if is_odd { 0.55 } else { 0.95 };
        markers.push(SliceMarker {
            id: SliceMarkerId(next_id),
            frame_position: frame,
            tick_position: tick,
            peak_amplitude: peak,
            peak_dbfs: -2.0,
            spectral_brightness: 0.3,
            confidence: 0.95,
            locked: false,
            origin: SliceMarkerOrigin::AutoDetected,
        });
        next_id += 1;
    }

    let report = TransientAnalysisReport {
        clip_id: AudioClipId(55),
        total_frames: tb
            .ticks_to_frames(tb.ticks_per_bar())
            .map_err(|err| err.to_string())?,
        algorithm: TransientAnalysisAlgorithm::ComplexOnsetHybrid,
        markers,
        noise_floor_dbfs: -96.0,
        diagnostic_summary_zh: "摇摆律动测试".to_owned(),
    };
    let session = SliceMarkerSession::from_report(&report, tb).map_err(|err| err.to_string())?;

    let groove_cfg = GrooveExtractConfig {
        template_id: GrooveTemplateId(8),
        name_zh: "经典十六分摇摆".to_owned(),
        grid_division: GrooveGridDivision::Sixteenth,
        pattern_bars: 1,
        max_offset_ratio: 0.45,
        reference_velocity: 100,
    };
    let template = extract_groove_template(&session, &groove_cfg).map_err(|err| err.to_string())?;

    assert_eq!(template.slots.len(), 8);
    assert!(
        (template.estimated_swing_percent - 60.0).abs() < 0.2,
        "估算摇摆度 {:.2}% 与预期 60.0% 存在偏差",
        template.estimated_swing_percent
    );
    let Some(odd_slot) = template.slots.get(&1) else {
        return Err("缺少第 1 号反拍槽位".to_owned());
    };
    assert_eq!(odd_slot.timing_offset_ticks, 48);
    assert!(odd_slot.velocity_scale < 0.8);
    assert!(template.summary_zh.contains("经典十六分摇摆"));
    Ok(())
}

#[test]
fn apply_groove_template_transfers_timing_and_velocity_with_strength_scaling() -> Result<(), String>
{
    let tb = AudioTimebase::default();
    let step = tb.grid_step_ticks(GrooveGridDivision::Sixteenth);
    let mut slots = BTreeMap::new();
    slots.insert(
        0,
        GrooveSlotOffset {
            slot_index: 0,
            timing_offset_ticks: 0,
            timing_offset_ratio: 0.0,
            velocity_scale: 1.2,
            sample_count: 2,
        },
    );
    slots.insert(
        1,
        GrooveSlotOffset {
            slot_index: 1,
            timing_offset_ticks: 40,
            timing_offset_ratio: 40.0 / (step as f64),
            velocity_scale: 0.7,
            sample_count: 2,
        },
    );
    let template = GrooveTemplate {
        id: GrooveTemplateId(12),
        name_zh: "紧凑放克律动".to_owned(),
        source_clip_id: AudioClipId(99),
        grid_division: GrooveGridDivision::Sixteenth,
        grid_step_ticks: step,
        pattern_length_ticks: tb.ticks_per_bar(),
        slots,
        estimated_swing_percent: 58.3,
        average_abs_timing_deviation_ticks: 20.0,
        summary_zh: "模板摘要".to_owned(),
    };

    let straight_notes = vec![
        MidiDrumNoteEvent {
            slice_id: SliceMarkerId(1),
            slice_index: 0,
            midi_note: 36,
            midi_channel: 9,
            role: DrumKitRole::Kick,
            start_tick: 0,
            duration_ticks: 120,
            velocity: 100,
            source_start_frame: 0,
            source_end_frame: 6_000,
        },
        MidiDrumNoteEvent {
            slice_id: SliceMarkerId(2),
            slice_index: 1,
            midi_note: 42,
            midi_channel: 9,
            role: DrumKitRole::ClosedHiHat,
            start_tick: step,
            duration_ticks: 120,
            velocity: 100,
            source_start_frame: 6_000,
            source_end_frame: 12_000,
        },
    ];

    let half_cfg = GrooveApplyConfig {
        quantize_base_strength: 1.0,
        timing_strength: 0.5,
        velocity_strength: 1.0,
    };
    let applied = apply_groove_template(&straight_notes, &template, &half_cfg)
        .map_err(|err| err.to_string())?;
    assert_eq!(applied.adjusted_note_count, 2);
    assert_eq!(applied.max_timing_shift_ticks, 20);
    assert_eq!(applied.notes[0].start_tick, 0);
    assert_eq!(applied.notes[0].velocity, 120);
    assert_eq!(applied.notes[1].start_tick, step + 20);
    assert_eq!(applied.notes[1].velocity, 70);
    assert!(applied.summary_zh.contains("紧凑放克律动"));
    Ok(())
}

#[test]
fn explicit_slice_map_and_config_validation_report_chinese_diagnostics() -> Result<(), String> {
    let tb = AudioTimebase::default();
    let report = TransientAnalysisReport {
        clip_id: AudioClipId(77),
        total_frames: 24_000,
        algorithm: TransientAnalysisAlgorithm::EnergyFlux,
        markers: vec![
            SliceMarker {
                id: SliceMarkerId(1),
                frame_position: 0,
                tick_position: 0,
                peak_amplitude: 0.85,
                peak_dbfs: -1.4,
                spectral_brightness: 0.2,
                confidence: 0.9,
                locked: false,
                origin: SliceMarkerOrigin::AutoDetected,
            },
            SliceMarker {
                id: SliceMarkerId(2),
                frame_position: 12_000,
                tick_position: 480,
                peak_amplitude: 0.6,
                peak_dbfs: -4.4,
                spectral_brightness: 0.5,
                confidence: 0.9,
                locked: false,
                origin: SliceMarkerOrigin::AutoDetected,
            },
        ],
        noise_floor_dbfs: -96.0,
        diagnostic_summary_zh: "显式映射测试".to_owned(),
    };
    let session = SliceMarkerSession::from_report(&report, tb).map_err(|err| err.to_string())?;

    let mut slice_to_note = BTreeMap::new();
    slice_to_note.insert(0, 46);
    let cfg = DrumKitExportConfig {
        mapping_mode: DrumKitMappingMode::ExplicitSliceMap { slice_to_note },
        fallback_note: 45,
        velocity_curve: VelocityMappingCurve::Logarithmic,
        ..DrumKitExportConfig::default()
    };
    let plan = export_slices_to_midi_drum_kit(&session, &cfg).map_err(|err| err.to_string())?;
    assert_eq!(plan.notes[0].midi_note, 46);
    assert_eq!(plan.notes[0].role, DrumKitRole::OpenHiHat);
    assert_eq!(plan.notes[1].midi_note, 45);
    assert_eq!(plan.notes[1].role, DrumKitRole::Tom);

    let invalid_cfg = DrumKitExportConfig {
        midi_channel: 18,
        ..DrumKitExportConfig::default()
    };
    let ch_err = match export_slices_to_midi_drum_kit(&session, &invalid_cfg) {
        Err(err) => err,
        Ok(_) => return Err("超界 MIDI 通道应当被拒绝".to_owned()),
    };
    assert!(ch_err.to_string().contains("MIDI 通道号"));

    let empty_name_cfg = GrooveExtractConfig {
        name_zh: "   ".to_owned(),
        ..GrooveExtractConfig::default()
    };
    let name_err = match extract_groove_template(&session, &empty_name_cfg) {
        Err(err) => err,
        Ok(_) => return Err("空白模板名称应当被拒绝".to_owned()),
    };
    assert!(name_err.to_string().contains("不能为空白文本"));
    Ok(())
}
