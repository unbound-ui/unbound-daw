use std::f32::consts::TAU;
use std::sync::Arc;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::comping::{
    CycleRecordingInput, CycleTakeRecorder, TakeLaneGroup, TakeLaneGroupId, TakeLaneId,
    swipe_select_on_group,
};
use unbound_daw_core::id::{AudioAssetId, TrackId};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::PPQ;
use unbound_daw_dsp::comping_render::{
    CompingAudioRenderer, CompingRenderError, TakeAudioSource, compile_comp_plan,
    equal_power_crossfade_gains,
};

fn build_two_take_group(crossfade_ms: f64) -> (TakeLaneGroup, TakeLaneId, TakeLaneId) {
    let mut recorder = CycleTakeRecorder::new(
        TakeLaneGroupId::new(1),
        TrackId::new(1),
        NonEmptyString::new("人声测试组").expect("name"),
        0,
        PPQ * 4,
        1,
        crossfade_ms,
    )
    .expect("recorder");

    let mut group = recorder
        .split_recording_into_group(&CycleRecordingInput {
            asset_id: AudioAssetId::new(1),
            total_recorded_ticks: PPQ * 8,
            total_recorded_frames: 96_000 * 2,
            sample_rate_hz: 48_000,
            bpm_milli: 120_000,
            base_source_offset_frames: 0,
        })
        .expect("group");

    let t1 = group.lanes[0].id;
    let t2 = group.lanes[1].id;
    swipe_select_on_group(&mut group, t1, 0, PPQ * 2, 120_000).expect("swipe first half");
    (group, t1, t2)
}

#[test]
fn equal_power_crossfade_preserves_constant_power_invariant() {
    for step in 0..=100 {
        let p = f64::from(step) / 100.0;
        let (g_out, g_in) = equal_power_crossfade_gains(p);
        let power = f64::from(g_out) * f64::from(g_out) + f64::from(g_in) * f64::from(g_in);
        assert!((power - 1.0).abs() < 1e-6);
    }
}

#[test]
fn seam_micro_crossfade_eliminates_step_click_between_opposite_polarity_takes() {
    let sample_rate = 48_000_u32;
    let total_frames = 96_000_usize;
    let (group, t1, t2) = build_two_take_group(10.0);

    let take1_l: Arc<[f32]> = vec![0.8_f32; total_frames].into();
    let take1_r: Arc<[f32]> = vec![0.8_f32; total_frames].into();
    let take2_l: Arc<[f32]> = vec![-0.8_f32; total_frames].into();
    let take2_r: Arc<[f32]> = vec![-0.8_f32; total_frames].into();

    let sources = vec![
        TakeAudioSource::from_stereo(t1, take1_l, take1_r, 0).expect("src1"),
        TakeAudioSource::from_stereo(t2, take2_l, take2_r, 0).expect("src2"),
    ];

    let plan = compile_comp_plan(&group, sources, sample_rate, 120_000).expect("compile");
    assert_eq!(plan.seams.len(), 1);
    let seam = plan.seams[0];
    assert_eq!(seam.end_frame - seam.start_frame, 480);

    let renderer = CompingAudioRenderer::new(plan);
    let bounce = renderer.render_offline_bounce(total_frames);

    let check_start = seam.start_frame.saturating_sub(16);
    let check_end = (seam.end_frame + 16).min(total_frames);
    let mut max_first_diff = 0.0_f32;
    for i in (check_start + 1)..check_end {
        let diff_l = (bounce.left[i] - bounce.left[i - 1]).abs();
        let diff_r = (bounce.right[i] - bounce.right[i - 1]).abs();
        max_first_diff = max_first_diff.max(diff_l).max(diff_r);
    }
    assert!(
        max_first_diff < 0.01,
        "expected smooth seam transition without click, got max_first_diff={max_first_diff}"
    );
    assert!((bounce.left[seam.start_frame - 1] - 0.8).abs() < 1e-6);
    assert!((bounce.left[seam.end_frame + 1] - (-0.8)).abs() < 1e-6);
}

#[test]
fn realtime_block_rendering_is_zero_alloc_and_matches_offline_bounce() {
    let sample_rate = 48_000_u32;
    let total_frames = 96_000_usize;
    let (group, t1, t2) = build_two_take_group(12.0);

    let take1: Vec<f32> = (0..total_frames)
        .map(|i| 0.5 * (TAU * 220.0 * (i as f32) / (sample_rate as f32)).sin())
        .collect();
    let take2: Vec<f32> = (0..total_frames)
        .map(|i| 0.5 * (TAU * 330.0 * (i as f32) / (sample_rate as f32)).sin())
        .collect();

    let sources = vec![
        TakeAudioSource::from_stereo(
            t1,
            Arc::from(take1.as_slice()),
            Arc::from(take1.as_slice()),
            0,
        )
        .expect("src1"),
        TakeAudioSource::from_stereo(
            t2,
            Arc::from(take2.as_slice()),
            Arc::from(take2.as_slice()),
            0,
        )
        .expect("src2"),
    ];

    let plan = compile_comp_plan(&group, sources, sample_rate, 120_000).expect("compile");
    let renderer = CompingAudioRenderer::new(plan);
    let offline = renderer.render_offline_bounce(total_frames);

    for block_size in [64_usize, 128, 137, 256, 512] {
        let mut rt_left = vec![0.0_f32; total_frames];
        let mut rt_right = vec![0.0_f32; total_frames];

        assert_no_alloc(|| {
            let mut offset = 0;
            while offset < total_frames {
                let end = (offset + block_size).min(total_frames);
                renderer.render_block(
                    offset,
                    &mut rt_left[offset..end],
                    &mut rt_right[offset..end],
                );
                offset = end;
            }
        });

        let mut max_abs_diff = 0.0_f32;
        for i in 0..total_frames {
            max_abs_diff = max_abs_diff
                .max((offline.left[i] - rt_left[i]).abs())
                .max((offline.right[i] - rt_right[i]).abs());
        }
        assert!(
            max_abs_diff <= 1e-6,
            "block_size={block_size} diverged by {max_abs_diff}"
        );
    }
}

#[test]
fn audition_mode_renders_selected_take_only_and_rejects_invalid_inputs() {
    let sample_rate = 48_000_u32;
    let total_frames = 96_000_usize;
    let (mut group, t1, t2) = build_two_take_group(10.0);
    group.audition_take_id = Some(t1);

    let sources = vec![
        TakeAudioSource::from_stereo(
            t1,
            vec![0.4_f32; total_frames].into(),
            vec![0.4_f32; total_frames].into(),
            0,
        )
        .expect("src1"),
        TakeAudioSource::from_stereo(
            t2,
            vec![-0.4_f32; total_frames].into(),
            vec![-0.4_f32; total_frames].into(),
            0,
        )
        .expect("src2"),
    ];

    let plan = compile_comp_plan(&group, sources, sample_rate, 120_000).expect("compile");
    let renderer = CompingAudioRenderer::new(plan);
    let bounce = renderer.render_offline_bounce(total_frames);
    assert!((bounce.left[0] - 0.4).abs() < 1e-6);
    assert!((bounce.left[total_frames - 1] - 0.4).abs() < 1e-6);
    assert_eq!(renderer.render_sample(total_frames + 100), (0.0, 0.0));

    let bad = compile_comp_plan(&group, Vec::new(), 0, 120_000).unwrap_err();
    assert!(matches!(bad, CompingRenderError::InvalidSampleRate(0)));
}
