use std::collections::BTreeSet;

use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::timebase::{RoundingMode, SampleFrame, SampleRate, Tick};
use unbound_daw_dsp::demo_songs::{
    DEMO_SONG_BARS, DEMO_SONG_TOTAL_TICKS, DemoSongGenre, DemoSongId, build_demo_song,
    demo_song_catalog,
};
use unbound_daw_dsp::{
    AcousticGatePolicy, BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DspNodeRegistry,
    OfflineRenderer, RenderKernel, RenderSeed, analyze_stereo_slices_detailed,
};

fn assert_demo_song_acoustic_quality(id: DemoSongId, seed_value: u64) {
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let project = build_demo_song(id).unwrap();
    let seed = RenderSeed::new(seed_value);
    let end_frame = project
        .timebase
        .tick_to_sample(Tick::new(DEMO_SONG_TOTAL_TICKS), sr, RoundingMode::Nearest)
        .unwrap();

    let buf =
        OfflineRenderer::render_buffer(&project, sr, seed, SampleFrame::ZERO, end_frame, &registry)
            .unwrap();
    assert_eq!(buf.left.len() as u64, end_frame.get());
    assert_eq!(buf.right.len() as u64, end_frame.get());

    let report = analyze_stereo_slices_detailed(&buf.left, &buf.right, sr);
    let gate = AcousticGatePolicy::clean_mix().evaluate(&report);
    assert!(
        gate.passed(),
        "demo song '{}' failed clean_mix acoustic gate: {:?} (lufs={:.2}, dbtp={:.2}, rms={:.2}, dc_l={:.5}, dc_r={:.5})",
        id.as_str(),
        gate.findings,
        report.integrated_lufs,
        report.true_peak_dbtp,
        report.core.rms_dbfs,
        report.core.dc_offset_l,
        report.core.dc_offset_r
    );
    assert_eq!(report.core.nan_inf_count, 0);
    assert_eq!(report.core.clip_sample_count, 0);
    assert!(report.core.dc_offset_l.abs() < 0.02);
    assert!(report.core.dc_offset_r.abs() < 0.02);
    assert!(
        report.true_peak_dbtp <= -0.5,
        "demo song '{}' true peak too hot: {:.2} dBTP",
        id.as_str(),
        report.true_peak_dbtp
    );
    assert!(report.integrated_lufs.is_finite());
    assert!(report.lufs_gated);
    assert!(
        (-22.0..=-8.0).contains(&report.integrated_lufs),
        "demo song '{}' integrated LUFS out of commercial range [-22, -8]: {:.2} LUFS",
        id.as_str(),
        report.integrated_lufs
    );
    assert!(
        (-30.0..=-6.0).contains(&report.core.rms_dbfs),
        "demo song '{}' rms_dbfs out of range: {:.2}",
        id.as_str(),
        report.core.rms_dbfs
    );
    assert!(
        report.core.band_energies.low_dbfs > -60.0,
        "demo song '{}' low band too quiet: {:.2}",
        id.as_str(),
        report.core.band_energies.low_dbfs
    );
    assert!(
        report.core.band_energies.mid_dbfs > -60.0,
        "demo song '{}' mid band too quiet: {:.2}",
        id.as_str(),
        report.core.band_energies.mid_dbfs
    );
    assert!(
        report.core.band_energies.high_dbfs > -60.0,
        "demo song '{}' high band too quiet: {:.2}",
        id.as_str(),
        report.core.band_energies.high_dbfs
    );
}

#[test]
fn catalog_lists_all_five_demo_songs_and_matches_built_projects() {
    let catalog = demo_song_catalog();
    let all = catalog.all();
    assert_eq!(all.len(), 5);
    assert_eq!(DEMO_SONG_BARS, 16);

    let mut seen_ids = BTreeSet::new();
    let mut seen_genres = BTreeSet::new();

    for meta in all {
        assert!(seen_ids.insert(meta.id));
        assert!(seen_genres.insert(meta.genre));
        assert_eq!(catalog.get(meta.id), meta);
        assert_eq!(catalog.find_by_id_str(meta.id.as_str()), Some(meta));
        assert!(!meta.title_zh.is_empty());
        assert!(!meta.title_en.is_empty());
        assert!(!meta.summary_zh.is_empty());
        assert!(!meta.summary_en.is_empty());
        assert!(meta.sections.len() >= 4);
        assert!(!meta.tags.is_empty());
        assert!(meta.bars >= 16);
        assert_eq!(meta.total_ticks, DEMO_SONG_TOTAL_TICKS);
        assert!((8..=16).contains(&meta.track_count));
        assert!(meta.bus_count >= 2);
        assert!(meta.automation_lane_count >= 3);

        let project = catalog.build_project(meta.id).unwrap();
        assert_eq!(project.tracks.len(), meta.track_count);
        assert_eq!(project.buses.len(), meta.bus_count);
        assert_eq!(project.automation_lanes.len(), meta.automation_lane_count);
        assert_eq!(project.timebase.bpm_milli().get(), meta.bpm_milli);
        assert!(project.master_fx.is_some());

        for track in project.tracks.values() {
            assert!(!track.clips.is_empty());
            let total_notes: usize = track.clips.values().map(|clip| clip.notes.len()).sum();
            assert!(
                total_notes > 0,
                "track '{}' in '{}' has no MIDI notes",
                track.name.as_str(),
                meta.title_en
            );
        }
    }

    assert_eq!(
        catalog
            .filter_by_genre(DemoSongGenre::ElectronicHouse)
            .len(),
        1
    );
    assert_eq!(catalog.filter_by_genre(DemoSongGenre::LofiHipHop).len(), 1);
    assert_eq!(catalog.filter_by_genre(DemoSongGenre::Synthwave).len(), 1);
    assert_eq!(
        catalog
            .filter_by_genre(DemoSongGenre::CinematicAmbient)
            .len(),
        1
    );
    assert_eq!(catalog.filter_by_genre(DemoSongGenre::FunkPop).len(), 1);
    assert_eq!(catalog.filter_by_tag("house").len(), 1);
    assert_eq!(catalog.filter_by_tag("SYNTHWAVE").len(), 1);
    assert_eq!(catalog.filter_by_tag("cinematic").len(), 1);
    assert_eq!(catalog.filter_by_tag("funk").len(), 1);
    assert_eq!(catalog.filter_by_tag("lofi").len(), 1);
    assert_eq!(catalog.filter_by_tag("").len(), 5);
    assert!(catalog.find_by_id_str("nonexistent_song").is_none());
}

#[test]
fn all_five_demo_songs_validate_and_roundtrip_persistence() {
    let registry = DspNodeRegistry::new();

    for id in DemoSongId::ALL {
        let project = build_demo_song(id).unwrap();
        project.validate(&registry).unwrap();

        let encoded = encode_json(&project).unwrap();
        let decoded = decode_json(&encoded, &registry).unwrap();
        assert!(
            decoded.warnings.is_empty(),
            "demo song '{}' produced persistence warnings: {:?}",
            id.as_str(),
            decoded.warnings
        );
        assert_eq!(decoded.project, *project);
        decoded.project.validate(&registry).unwrap();
    }
}

#[test]
fn electronic_house_passes_headless_acoustic_quality_gate() {
    assert_demo_song_acoustic_quality(DemoSongId::ElectronicHouse, 0x2026_0700_0001);
}

#[test]
fn lofi_hiphop_passes_headless_acoustic_quality_gate() {
    assert_demo_song_acoustic_quality(DemoSongId::LofiHipHop, 0x2026_0700_0002);
}

#[test]
fn synthwave_passes_headless_acoustic_quality_gate() {
    assert_demo_song_acoustic_quality(DemoSongId::Synthwave, 0x2026_0700_0003);
}

#[test]
fn cinematic_ambient_passes_headless_acoustic_quality_gate() {
    assert_demo_song_acoustic_quality(DemoSongId::CinematicAmbient, 0x2026_0700_0004);
}

#[test]
fn funk_pop_passes_headless_acoustic_quality_gate() {
    assert_demo_song_acoustic_quality(DemoSongId::FunkPop, 0x2026_0700_0005);
}

#[test]
fn all_five_demo_songs_offline_vs_realtime_block_parity() {
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let blocks = 64usize;
    let total_frames = (BLOCK_FRAMES * blocks) as u64;

    for (idx, id) in DemoSongId::ALL.iter().copied().enumerate() {
        let project = build_demo_song(id).unwrap();
        let seed = RenderSeed::new(0x2026_0701_0001 + idx as u64);

        let offline = OfflineRenderer::render_buffer(
            &project,
            sr,
            seed,
            SampleFrame::ZERO,
            SampleFrame::new(total_frames),
            &registry,
        )
        .unwrap();

        let mut plan = CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap();
        let mut kernel = RenderKernel::new(SampleFrame::ZERO);
        let mut block = BlockOutput::zeroed();
        let mut rt_left = Vec::with_capacity(total_frames as usize);
        let mut rt_right = Vec::with_capacity(total_frames as usize);
        for _ in 0..blocks {
            kernel.process_block(&mut plan, true, &[], &mut block);
            rt_left.extend_from_slice(&block.left);
            rt_right.extend_from_slice(&block.right);
        }

        assert_eq!(offline.left.len(), rt_left.len());
        assert_eq!(offline.right.len(), rt_right.len());

        let mut max_abs_diff = 0.0_f32;
        let mut peak = 0.0_f32;
        for i in 0..offline.left.len() {
            max_abs_diff = max_abs_diff
                .max((offline.left[i] - rt_left[i]).abs())
                .max((offline.right[i] - rt_right[i]).abs());
            peak = peak.max(rt_left[i].abs()).max(rt_right[i].abs());
        }
        assert!(
            max_abs_diff <= 1e-6,
            "demo song '{}' offline vs realtime diff exceeded tolerance: {}",
            id.as_str(),
            max_abs_diff
        );
        assert!(
            peak > 1e-4,
            "demo song '{}' rendered silent in realtime parity window",
            id.as_str()
        );
    }
}
