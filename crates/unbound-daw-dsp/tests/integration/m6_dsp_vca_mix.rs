use std::collections::BTreeMap;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::folder_vca::{
    FolderVcaCommand, apply_folder_vca_command, load_project_folder_vca,
};
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TimeSignature, Timebase};
use unbound_daw_dsp::vca_mix::{
    DEFAULT_VCA_SMOOTHING_TAU_MS, VcaGainProcessor, VcaMixConfig, VcaPostFaderSend,
    VcaStereoTrackSlice, compile_vca_block_ramps, render_vca_chunked_single_track,
    render_vca_offline_single_track,
};

#[test]
fn vca_gain_processor_hot_path_is_zero_alloc_and_zipper_free() {
    let config = VcaMixConfig::new(48_000.0, 8, DEFAULT_VCA_SMOOTHING_TAU_MS).expect("config");
    let mut processor = VcaGainProcessor::new(config).expect("processor");
    processor.reset_all(1.0).expect("reset");

    let mut left_a = vec![0.8_f32; 256];
    let mut right_a = vec![-0.6_f32; 256];
    let mut left_b = vec![0.5_f32; 256];
    let mut right_b = vec![0.5_f32; 256];
    let mut send_l = vec![0.0_f32; 256];
    let mut send_r = vec![0.0_f32; 256];

    assert_no_alloc(|| {
        let mut sends = [VcaPostFaderSend {
            send_linear_gain: 0.35,
            bus_left: &mut send_l,
            bus_right: &mut send_r,
        }];
        processor
            .process_track_stereo_with_sends(0, &mut left_a, &mut right_a, 0.25, 0.25, &mut sends)
            .expect("process track with sends");

        let mut slices = [VcaStereoTrackSlice {
            track_index: 1,
            start_linear_gain: 1.0,
            end_linear_gain: 0.5,
            left: &mut left_b,
            right: &mut right_b,
        }];
        processor
            .process_group_stereo(&mut slices)
            .expect("process group");
    });

    let mut max_step = 0.0_f32;
    for pair in left_a.windows(2) {
        let step = (pair[1] - pair[0]).abs();
        if step > max_step {
            max_step = step;
        }
    }
    assert!(
        max_step < 0.01,
        "expected zipper-free smooth transition, got max step {max_step}"
    );
    assert!(left_a[255] < left_a[0]);
    assert!(left_a[255] > 0.19 && left_a[255] < 0.55);

    for i in 0..256 {
        let expected_send_l = left_a[i] * 0.35_f32;
        let expected_send_r = right_a[i] * 0.35_f32;
        assert!((send_l[i] - expected_send_l).abs() <= 1e-6);
        assert!((send_r[i] - expected_send_r).abs() <= 1e-6);
    }
}

#[test]
fn vca_offline_and_realtime_chunked_render_match_within_1e6() {
    let config = VcaMixConfig::new(48_000.0, 2, 4.0).expect("config");
    let total_frames = 2048usize;
    let mut in_l = Vec::with_capacity(total_frames);
    let mut in_r = Vec::with_capacity(total_frames);
    for i in 0..total_frames {
        let phase = (i as f32) * 2.0 * std::f32::consts::PI * 440.0 / 48_000.0;
        in_l.push(phase.sin() * 0.7);
        in_r.push((phase * 0.5).cos() * 0.6);
    }

    let offline =
        render_vca_offline_single_track(config, &in_l, &in_r, 1.0, 0.2, 0.4).expect("offline");

    for block_size in [64usize, 128, 257] {
        let chunked =
            render_vca_chunked_single_track(config, &in_l, &in_r, 1.0, 0.2, 0.4, block_size)
                .expect("chunked");

        let mut max_abs_diff = 0.0_f32;
        for i in 0..total_frames {
            max_abs_diff = max_abs_diff
                .max((offline.left[i] - chunked.left[i]).abs())
                .max((offline.right[i] - chunked.right[i]).abs())
                .max((offline.send_left[i] - chunked.send_left[i]).abs())
                .max((offline.send_right[i] - chunked.send_right[i]).abs());
        }
        assert!(
            max_abs_diff <= 1e-6,
            "block_size={block_size} exceeded parity threshold: max_abs_diff={max_abs_diff}"
        );
    }
}

#[test]
fn compile_vca_block_ramps_evaluates_stacked_vca_groups_for_dsp() {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    );
    let mut project = Project::new(NonEmptyString::new("混音工程").expect("n"), timebase);
    let t1 = project.id_allocator.allocate_track().expect("t1");
    let node_id = project.id_allocator.allocate_patch_node().expect("node_id");
    project.tracks.insert(
        t1,
        Track {
            id: t1,
            name: NonEmptyString::new("主唱").expect("n"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("g"),
            pan: Pan::new(0.0).expect("p"),
            color_index: 0,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: Default::default(),
            patch: PatchGraph::new(PatchNode {
                id: node_id,
                kind: NodeKindId::new("audio.pass").expect("kind"),
                bypass: false,
                params: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            }),
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    apply_folder_vca_command(
        &mut project,
        &FolderVcaCommand::CreateVcaGroup {
            name: NonEmptyString::new("人声主控").expect("n"),
            color_index: 2,
            master_gain_db: GainDb::new(-6.0).expect("g"),
            member_track_ids: vec![t1],
        },
    )
    .expect("vca 1");
    apply_folder_vca_command(
        &mut project,
        &FolderVcaCommand::CreateVcaGroup {
            name: NonEmptyString::new("总控").expect("n"),
            color_index: 3,
            master_gain_db: GainDb::new(-6.0).expect("g"),
            member_track_ids: vec![t1],
        },
    )
    .expect("vca 2");

    let state = load_project_folder_vca(&project).expect("state");
    let ramps = compile_vca_block_ramps(&project, &state, &[t1], Tick::ZERO, Tick::new(480))
        .expect("ramps");
    assert_eq!(ramps.len(), 1);
    let expected = 10.0_f64.powf(-12.0 / 20.0);
    assert!((ramps[0].start_linear_gain - expected).abs() < 1e-6);
    assert!((ramps[0].end_linear_gain - expected).abs() < 1e-6);
}
