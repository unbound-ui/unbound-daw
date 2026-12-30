use std::collections::BTreeMap;

use unbound_daw_core::id::{BusId, TrackId};
use unbound_daw_core::model::{BusTarget, Project};
use unbound_daw_core::timebase::SampleRate;

use crate::BLOCK_FRAMES;
use crate::kernel::{BlockOutput, KernelEvent, RenderKernel};
use crate::plan::{ChannelBlockMeter, CompiledRenderPlan, CompiledTrack};

use super::engine::{GroupBusMixEngine, GroupBusOfflineRenderOutput};
use super::plan::{
    CompiledGroupBusPlan, GroupBusMixConfig, GroupBusMixError, GroupBusNodeSpec, GroupBusTrackSpec,
};

const DENORMAL_THRESHOLD_F64: f64 = 1e-18;

#[inline]
fn sanitize_f64_to_f32(sample: f64) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_THRESHOLD_F64 {
        return 0.0;
    }
    let value = sample as f32;
    if !value.is_finite() || value.is_subnormal() {
        0.0
    } else {
        value
    }
}

#[inline]
fn sanitize_f32_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.is_subnormal() {
        0.0
    } else {
        sample
    }
}

#[inline]
fn sanitize_f32_slice(samples: &mut [f32]) {
    for sample in samples {
        *sample = sanitize_f32_sample(*sample);
    }
}

#[inline]
fn sanitize_block_output(out: &mut BlockOutput) {
    sanitize_f32_slice(&mut out.left);
    sanitize_f32_slice(&mut out.right);
}

#[inline]
fn clear_block_output(out: &mut BlockOutput) {
    out.left.fill(0.0);
    out.right.fill(0.0);
}

#[derive(Debug, Clone)]
pub struct GroupBusMixAdapter {
    engine: GroupBusMixEngine,
    bridge_track_l: Vec<[f32; BLOCK_FRAMES]>,
    bridge_track_r: Vec<[f32; BLOCK_FRAMES]>,
    seen_slot_stamps: Vec<u64>,
    seen_generation: u64,
}

impl GroupBusMixAdapter {
    pub fn compile_from_specs(
        track_specs: &[GroupBusTrackSpec],
        bus_specs: &[GroupBusNodeSpec],
        config: GroupBusMixConfig,
    ) -> Result<CompiledGroupBusPlan, GroupBusMixError> {
        CompiledGroupBusPlan::compile(track_specs, bus_specs, config)
    }

    pub fn compile_from_project(
        project: &Project,
        sample_rate: SampleRate,
        track_latencies: &BTreeMap<TrackId, usize>,
        bus_latencies: &BTreeMap<BusId, usize>,
    ) -> Result<CompiledGroupBusPlan, GroupBusMixError> {
        let config = GroupBusMixConfig::new(sample_rate)?;
        let mut tracks = Vec::with_capacity(project.tracks.len());
        for track in project.tracks.values() {
            let target_bus_id = match track.output_target {
                BusTarget::Master => None,
                BusTarget::Bus(bus_id) => Some(bus_id),
            };
            tracks.push(GroupBusTrackSpec::new(
                track.id,
                target_bus_id,
                track.gain_db.get(),
                track.pan.get(),
                track.mute,
                track.solo,
                track_latencies.get(&track.id).copied().unwrap_or(0),
            ));
        }

        let mut buses = Vec::with_capacity(project.buses.len());
        for bus in project.buses.values() {
            let parent_bus_id = match bus.output_target {
                BusTarget::Master => None,
                BusTarget::Bus(parent_id) => Some(parent_id),
            };
            buses.push(GroupBusNodeSpec::new(
                bus.id,
                parent_bus_id,
                bus.gain_db.get(),
                bus.pan.get(),
                bus.mute,
                bus.solo,
                bus_latencies.get(&bus.id).copied().unwrap_or(0),
            ));
        }

        CompiledGroupBusPlan::compile(&tracks, &buses, config)
    }

    pub fn from_compiled_plan(plan: CompiledGroupBusPlan) -> Self {
        let track_count = plan.track_count();
        let engine = GroupBusMixEngine::new(plan);
        Self {
            engine,
            bridge_track_l: vec![[0.0_f32; BLOCK_FRAMES]; track_count],
            bridge_track_r: vec![[0.0_f32; BLOCK_FRAMES]; track_count],
            seen_slot_stamps: vec![0_u64; track_count],
            seen_generation: 0,
        }
    }

    pub fn from_project(
        project: &Project,
        sample_rate: SampleRate,
        track_latencies: &BTreeMap<TrackId, usize>,
        bus_latencies: &BTreeMap<BusId, usize>,
    ) -> Result<Self, GroupBusMixError> {
        let plan =
            Self::compile_from_project(project, sample_rate, track_latencies, bus_latencies)?;
        Ok(Self::from_compiled_plan(plan))
    }

    pub fn plan(&self) -> &CompiledGroupBusPlan {
        self.engine.plan()
    }

    pub fn engine(&self) -> &GroupBusMixEngine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut GroupBusMixEngine {
        &mut self.engine
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        for buf in &mut self.bridge_track_l {
            buf.fill(0.0);
        }
        for buf in &mut self.bridge_track_r {
            buf.fill(0.0);
        }
        self.seen_slot_stamps.fill(0);
        self.seen_generation = 0;
    }

    pub const fn total_latency_samples(&self) -> usize {
        self.engine.plan().total_master_latency_samples()
    }

    pub fn mix_block_from_slices(
        &mut self,
        track_inputs: &[(&[f32], &[f32])],
        out: &mut BlockOutput,
    ) -> Result<(), GroupBusMixError> {
        match self.engine.process_block(track_inputs, out) {
            Ok(()) => {
                sanitize_block_output(out);
                Ok(())
            }
            Err(err) => {
                clear_block_output(out);
                Err(err)
            }
        }
    }

    pub fn mix_block_from_render_plan(
        &mut self,
        render_plan: &CompiledRenderPlan,
        out: &mut BlockOutput,
    ) -> Result<(), GroupBusMixError> {
        self.mix_block_from_tracks(&render_plan.tracks, out)
    }

    pub(crate) fn mix_block_from_tracks(
        &mut self,
        tracks: &[CompiledTrack],
        out: &mut BlockOutput,
    ) -> Result<(), GroupBusMixError> {
        let track_count = self.engine.plan().track_count();
        if tracks.len() != track_count {
            clear_block_output(out);
            return Err(GroupBusMixError::TrackInputCountMismatch {
                provided: tracks.len(),
                expected: track_count,
            });
        }
        if self.bridge_track_l.len() != track_count
            || self.bridge_track_r.len() != track_count
            || self.seen_slot_stamps.len() != track_count
        {
            clear_block_output(out);
            return Err(GroupBusMixError::TrackInputCountMismatch {
                provided: self
                    .bridge_track_l
                    .len()
                    .min(self.bridge_track_r.len())
                    .min(self.seen_slot_stamps.len()),
                expected: track_count,
            });
        }

        let generation = self.next_seen_generation();
        for track in tracks {
            let Some(slot) = self.engine.plan().track_index(track.id) else {
                clear_block_output(out);
                return Err(GroupBusMixError::TrackNotFound { track_id: track.id });
            };
            let Some(stamp) = self.seen_slot_stamps.get_mut(slot) else {
                clear_block_output(out);
                return Err(GroupBusMixError::TrackNotFound { track_id: track.id });
            };
            if *stamp == generation {
                clear_block_output(out);
                return Err(GroupBusMixError::DuplicateTrackId { track_id: track.id });
            }
            *stamp = generation;

            let out_idx = track.output_buffer_idx;
            let (Some(src_l), Some(src_r)) =
                (track.scratch_l.get(out_idx), track.scratch_r.get(out_idx))
            else {
                clear_block_output(out);
                return Err(GroupBusMixError::TrackSliceLengthMismatch {
                    track_id: track.id,
                    left_len: track.scratch_l.len(),
                    right_len: track.scratch_r.len(),
                    expected_frames: out_idx.saturating_add(1),
                });
            };
            let (Some(dst_l), Some(dst_r)) = (
                self.bridge_track_l.get_mut(slot),
                self.bridge_track_r.get_mut(slot),
            ) else {
                clear_block_output(out);
                return Err(GroupBusMixError::TrackNotFound { track_id: track.id });
            };
            for i in 0..BLOCK_FRAMES {
                dst_l[i] = sanitize_f64_to_f32(src_l[i]);
                dst_r[i] = sanitize_f64_to_f32(src_r[i]);
            }
        }

        self.process_bridge_buffers(out)
    }

    pub fn render_kernel_block_through_group_buses(
        &mut self,
        kernel: &mut RenderKernel,
        render_plan: &mut CompiledRenderPlan,
        is_playing: bool,
        events: &[KernelEvent],
        out: &mut BlockOutput,
    ) -> Result<(), GroupBusMixError> {
        let mut kernel_scratch = BlockOutput::zeroed();
        kernel.process_block(render_plan, is_playing, events, &mut kernel_scratch);
        self.mix_block_from_render_plan(render_plan, out)
    }

    pub fn render_offline(
        &mut self,
        track_inputs: &[(&[f32], &[f32])],
        total_frames: usize,
    ) -> Result<GroupBusOfflineRenderOutput, GroupBusMixError> {
        let mut output = self.engine.render_offline(track_inputs, total_frames)?;
        sanitize_f32_slice(&mut output.master_left);
        sanitize_f32_slice(&mut output.master_right);
        for (stem_l, stem_r) in output.bus_stems.values_mut() {
            sanitize_f32_slice(stem_l);
            sanitize_f32_slice(stem_r);
        }
        Ok(output)
    }

    pub fn set_bus_gain_pan(
        &mut self,
        bus_id: BusId,
        gain_db: f64,
        pan: f64,
    ) -> Result<(), GroupBusMixError> {
        self.engine.set_bus_gain_pan(bus_id, gain_db, pan)
    }

    pub fn set_bus_mute(&mut self, bus_id: BusId, mute: bool) -> Result<(), GroupBusMixError> {
        self.engine.set_bus_mute(bus_id, mute)
    }

    pub fn set_bus_solo(&mut self, bus_id: BusId, solo: bool) -> Result<(), GroupBusMixError> {
        self.engine.set_bus_solo(bus_id, solo)
    }

    pub fn set_track_gain_pan(
        &mut self,
        track_id: TrackId,
        gain_db: f64,
        pan: f64,
    ) -> Result<(), GroupBusMixError> {
        self.engine.set_track_gain_pan(track_id, gain_db, pan)
    }

    pub fn set_track_mute(
        &mut self,
        track_id: TrackId,
        mute: bool,
    ) -> Result<(), GroupBusMixError> {
        self.engine.set_track_mute(track_id, mute)
    }

    pub fn set_track_solo(
        &mut self,
        track_id: TrackId,
        solo: bool,
    ) -> Result<(), GroupBusMixError> {
        self.engine.set_track_solo(track_id, solo)
    }

    pub fn bus_meters(&self) -> impl Iterator<Item = ChannelBlockMeter> + '_ {
        self.engine.bus_meters()
    }

    pub fn track_meters(&self) -> impl Iterator<Item = ChannelBlockMeter> + '_ {
        self.engine.track_meters()
    }

    pub const fn master_meter(&self) -> ChannelBlockMeter {
        self.engine.master_meter()
    }

    pub fn bus_post_stereo(
        &self,
        bus_id: BusId,
    ) -> Option<(&[f64; BLOCK_FRAMES], &[f64; BLOCK_FRAMES])> {
        self.engine.bus_post_stereo(bus_id)
    }

    fn next_seen_generation(&mut self) -> u64 {
        let next = self.seen_generation.wrapping_add(1);
        if next == 0 {
            self.seen_slot_stamps.fill(0);
            self.seen_generation = 1;
            1
        } else {
            self.seen_generation = next;
            next
        }
    }

    fn process_bridge_buffers(&mut self, out: &mut BlockOutput) -> Result<(), GroupBusMixError> {
        match self
            .engine
            .process_block_fixed(&self.bridge_track_l, &self.bridge_track_r, out)
        {
            Ok(()) => {
                sanitize_block_output(out);
                Ok(())
            }
            Err(err) => {
                clear_block_output(out);
                Err(err)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::plan::DEFAULT_MAX_PDC_LATENCY_SAMPLES;
    use super::*;
    use crate::smoother::ParamSmoother;

    fn sample_rate_48k() -> SampleRate {
        SampleRate::new(48_000).unwrap()
    }

    fn make_config() -> GroupBusMixConfig {
        let mut cfg = GroupBusMixConfig::new(sample_rate_48k()).unwrap();
        cfg.dc_block_enabled = false;
        cfg.safety_limiter_enabled = false;
        cfg
    }

    fn make_compiled_track(
        id: TrackId,
        scratch_l: Vec<[f64; BLOCK_FRAMES]>,
        scratch_r: Vec<[f64; BLOCK_FRAMES]>,
        output_buffer_idx: usize,
    ) -> CompiledTrack {
        CompiledTrack {
            id,
            audible: true,
            gain_linear: 1.0,
            pan_l: 1.0,
            pan_r: 1.0,
            gain_smoother: ParamSmoother::new(1.0, 1.0, 48_000.0),
            pan_l_smoother: ParamSmoother::new(1.0, 1.0, 48_000.0),
            pan_r_smoother: ParamSmoother::new(1.0, 1.0, 48_000.0),
            output_target: None,
            sends: Vec::new(),
            nodes: Vec::new(),
            output_buffer_idx,
            events: Vec::new(),
            audio_clips: Vec::new(),
            has_audio_clip_injection_node: false,
            frozen_bypass: None,
            audio_clip_l: [0.0; BLOCK_FRAMES],
            audio_clip_r: [0.0; BLOCK_FRAMES],
            scratch_l,
            scratch_r,
            in_mix_l: [0.0; BLOCK_FRAMES],
            in_mix_r: [0.0; BLOCK_FRAMES],
            post_l: [0.0; BLOCK_FRAMES],
            post_r: [0.0; BLOCK_FRAMES],
            meter: ChannelBlockMeter::default(),
            last_render_us: 0.0,
        }
    }

    fn assert_block_clean(out: &BlockOutput) {
        for &s in out.left.iter().chain(out.right.iter()) {
            assert!(s.is_finite());
            assert!(!s.is_subnormal());
        }
    }

    fn assert_block_zero(out: &BlockOutput) {
        for &s in out.left.iter().chain(out.right.iter()) {
            assert_eq!(s, 0.0);
        }
    }

    #[test]
    fn empty_plan_mix_block_and_slices_produce_silence() {
        let plan = GroupBusMixAdapter::compile_from_specs(&[], &[], make_config()).unwrap();
        let mut adapter = GroupBusMixAdapter::from_compiled_plan(plan);
        assert_eq!(adapter.total_latency_samples(), 0);

        let mut out = BlockOutput {
            left: [1.0; BLOCK_FRAMES],
            right: [-1.0; BLOCK_FRAMES],
        };
        adapter.mix_block_from_slices(&[], &mut out).unwrap();
        assert_block_zero(&out);

        out.left.fill(0.5);
        out.right.fill(-0.5);
        adapter.mix_block_from_tracks(&[], &mut out).unwrap();
        assert_block_zero(&out);
    }

    #[test]
    fn pdc_alignment_impulse_matches_across_buses_and_direct_track() {
        let bus_a = BusId::new(10);
        let bus_b = BusId::new(20);
        let t1 = TrackId::new(1);
        let t2 = TrackId::new(2);
        let t3 = TrackId::new(3);

        let tracks = [
            GroupBusTrackSpec::new(t1, None, 0.0, 0.0, false, false, 0),
            GroupBusTrackSpec::new(t2, Some(bus_a), 0.0, 0.0, false, false, 10),
            GroupBusTrackSpec::new(t3, Some(bus_b), 0.0, 0.0, false, false, 5),
        ];
        let buses = [
            GroupBusNodeSpec::new(bus_a, None, 0.0, 0.0, false, false, 25),
            GroupBusNodeSpec::new(bus_b, Some(bus_a), 0.0, 0.0, false, false, 40),
        ];
        let plan = GroupBusMixAdapter::compile_from_specs(&tracks, &buses, make_config()).unwrap();
        let mut adapter = GroupBusMixAdapter::from_compiled_plan(plan);

        assert_eq!(adapter.total_latency_samples(), 70);
        assert_eq!(
            adapter
                .plan()
                .track_node(t1)
                .unwrap()
                .compensation_delay_samples,
            70
        );
        assert_eq!(
            adapter
                .plan()
                .track_node(t2)
                .unwrap()
                .compensation_delay_samples,
            35
        );
        assert_eq!(
            adapter
                .plan()
                .track_node(t3)
                .unwrap()
                .compensation_delay_samples,
            0
        );

        let total_frames = 128;
        let mut in1 = vec![0.0_f32; total_frames];
        let mut in2 = vec![0.0_f32; total_frames];
        let mut in3 = vec![0.0_f32; total_frames];
        in1[0] = 1.0;
        in2[35] = 1.0;
        in3[70] = 1.0;

        let out = adapter
            .render_offline(
                &[
                    (in1.as_slice(), in1.as_slice()),
                    (in2.as_slice(), in2.as_slice()),
                    (in3.as_slice(), in3.as_slice()),
                ],
                total_frames,
            )
            .unwrap();

        let (peak_idx, peak_val) = out.master_left.iter().copied().enumerate().fold(
            (0usize, 0.0_f32),
            |(bi, bv), (i, v)| {
                if v.abs() > bv.abs() { (i, v) } else { (bi, bv) }
            },
        );
        assert_eq!(peak_idx, 70);
        let center_gain = crate::plan::equal_power_pan_gains(0.0).0 as f32;
        let expected_peak =
            center_gain + center_gain * center_gain + center_gain * center_gain * center_gain;
        assert!(
            (peak_val - expected_peak).abs() < 1e-5,
            "expected peak {expected_peak}, got {peak_val}"
        );
        for (i, &v) in out.master_left.iter().enumerate() {
            if i != 70 {
                assert!(v.abs() < 1e-6, "unexpected sample at {i}: {v}");
            }
        }
    }

    #[test]
    fn compile_from_specs_rejects_latency_overflow_and_exceeding_max() {
        let bus_a = BusId::new(1);
        let t1 = TrackId::new(1);

        let overflow_tracks = [GroupBusTrackSpec::new(
            t1,
            Some(bus_a),
            0.0,
            0.0,
            false,
            false,
            usize::MAX,
        )];
        let overflow_buses = [GroupBusNodeSpec::new(
            bus_a, None, 0.0, 0.0, false, false, 1,
        )];
        let err = GroupBusMixAdapter::compile_from_specs(
            &overflow_tracks,
            &overflow_buses,
            make_config(),
        )
        .unwrap_err();
        assert!(matches!(err, GroupBusMixError::MaxLatencyExceeded { .. }));

        let too_large_tracks = [GroupBusTrackSpec::new(
            t1,
            None,
            0.0,
            0.0,
            false,
            false,
            DEFAULT_MAX_PDC_LATENCY_SAMPLES + 1,
        )];
        let err = GroupBusMixAdapter::compile_from_specs(&too_large_tracks, &[], make_config())
            .unwrap_err();
        assert!(matches!(err, GroupBusMixError::MaxLatencyExceeded { .. }));
    }

    #[test]
    fn compile_from_specs_rejects_non_finite_gain_and_invalid_pan() {
        let t1 = TrackId::new(1);
        for gain in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let tracks = [GroupBusTrackSpec::new(t1, None, gain, 0.0, false, false, 0)];
            let err =
                GroupBusMixAdapter::compile_from_specs(&tracks, &[], make_config()).unwrap_err();
            assert!(matches!(err, GroupBusMixError::InvalidGainDb { .. }));
        }
        for pan in [-1.01, 1.01, f64::NAN, f64::INFINITY] {
            let tracks = [GroupBusTrackSpec::new(t1, None, 0.0, pan, false, false, 0)];
            let err =
                GroupBusMixAdapter::compile_from_specs(&tracks, &[], make_config()).unwrap_err();
            assert!(matches!(err, GroupBusMixError::InvalidPan { .. }));
        }
    }

    #[test]
    fn mix_block_from_slices_sanitizes_nan_inf_and_subnormal() {
        let t1 = TrackId::new(1);
        let tracks = [GroupBusTrackSpec::new(t1, None, 0.0, 0.0, false, false, 0)];
        let plan = GroupBusMixAdapter::compile_from_specs(&tracks, &[], make_config()).unwrap();
        let mut adapter = GroupBusMixAdapter::from_compiled_plan(plan);

        let mut in_l = [0.0_f32; BLOCK_FRAMES];
        let mut in_r = [0.0_f32; BLOCK_FRAMES];
        in_l[0] = f32::NAN;
        in_l[1] = f32::INFINITY;
        in_l[2] = f32::NEG_INFINITY;
        in_l[3] = f32::MIN_POSITIVE / 4.0;
        in_l[4] = 0.5;
        in_r[0] = f32::NEG_INFINITY;
        in_r[1] = f32::NAN;
        in_r[4] = -0.5;

        let mut out = BlockOutput::zeroed();
        adapter
            .mix_block_from_slices(&[(&in_l, &in_r)], &mut out)
            .unwrap();
        assert_block_clean(&out);
        assert!(out.left[4] > 0.0);
        assert!(out.right[4] < 0.0);
    }

    #[test]
    fn mix_block_from_slices_clears_output_on_error() {
        let t1 = TrackId::new(1);
        let tracks = [GroupBusTrackSpec::new(t1, None, 0.0, 0.0, false, false, 0)];
        let plan = GroupBusMixAdapter::compile_from_specs(&tracks, &[], make_config()).unwrap();
        let mut adapter = GroupBusMixAdapter::from_compiled_plan(plan);

        let short = [0.25_f32; BLOCK_FRAMES - 1];
        let mut out = BlockOutput {
            left: [1.0; BLOCK_FRAMES],
            right: [-1.0; BLOCK_FRAMES],
        };
        let err = adapter
            .mix_block_from_slices(&[(&short, &short)], &mut out)
            .unwrap_err();
        assert!(matches!(
            err,
            GroupBusMixError::TrackSliceLengthMismatch { .. }
        ));
        assert_block_zero(&out);

        out.left.fill(0.75);
        out.right.fill(-0.75);
        let err = adapter.mix_block_from_slices(&[], &mut out).unwrap_err();
        assert!(matches!(
            err,
            GroupBusMixError::TrackInputCountMismatch { .. }
        ));
        assert_block_zero(&out);
    }

    #[test]
    fn mix_block_from_tracks_rejects_out_of_bounds_output_buffer_idx() {
        let t1 = TrackId::new(1);
        let tracks = [GroupBusTrackSpec::new(t1, None, 0.0, 0.0, false, false, 0)];
        let plan = GroupBusMixAdapter::compile_from_specs(&tracks, &[], make_config()).unwrap();
        let mut adapter = GroupBusMixAdapter::from_compiled_plan(plan);

        let bad_left = make_compiled_track(t1, Vec::new(), vec![[0.0; BLOCK_FRAMES]], 0);
        let mut out = BlockOutput {
            left: [0.5; BLOCK_FRAMES],
            right: [-0.5; BLOCK_FRAMES],
        };
        let err = adapter
            .mix_block_from_tracks(&[bad_left], &mut out)
            .unwrap_err();
        assert!(matches!(
            err,
            GroupBusMixError::TrackSliceLengthMismatch { .. }
        ));
        assert_block_zero(&out);

        let bad_right = make_compiled_track(t1, vec![[0.0; BLOCK_FRAMES]], Vec::new(), 0);
        out.left.fill(0.5);
        out.right.fill(-0.5);
        let err = adapter
            .mix_block_from_tracks(&[bad_right], &mut out)
            .unwrap_err();
        assert!(matches!(
            err,
            GroupBusMixError::TrackSliceLengthMismatch { .. }
        ));
        assert_block_zero(&out);
    }

    #[test]
    fn mix_block_from_tracks_rejects_duplicate_track_id() {
        let t1 = TrackId::new(1);
        let t2 = TrackId::new(2);
        let tracks = [
            GroupBusTrackSpec::new(t1, None, 0.0, 0.0, false, false, 0),
            GroupBusTrackSpec::new(t2, None, 0.0, 0.0, false, false, 0),
        ];
        let plan = GroupBusMixAdapter::compile_from_specs(&tracks, &[], make_config()).unwrap();
        let mut adapter = GroupBusMixAdapter::from_compiled_plan(plan);

        let c1 = make_compiled_track(
            t1,
            vec![[0.25; BLOCK_FRAMES]],
            vec![[0.25; BLOCK_FRAMES]],
            0,
        );
        let mut out = BlockOutput {
            left: [1.0; BLOCK_FRAMES],
            right: [1.0; BLOCK_FRAMES],
        };
        let err = adapter
            .mix_block_from_tracks(&[c1.clone(), c1], &mut out)
            .unwrap_err();
        assert_eq!(err, GroupBusMixError::DuplicateTrackId { track_id: t1 });
        assert_block_zero(&out);
    }

    #[test]
    fn mix_block_from_tracks_rejects_unknown_track_and_count_mismatch() {
        let t1 = TrackId::new(1);
        let t2 = TrackId::new(2);
        let t_unknown = TrackId::new(99);
        let tracks = [
            GroupBusTrackSpec::new(t1, None, 0.0, 0.0, false, false, 0),
            GroupBusTrackSpec::new(t2, None, 0.0, 0.0, false, false, 0),
        ];
        let plan = GroupBusMixAdapter::compile_from_specs(&tracks, &[], make_config()).unwrap();
        let mut adapter = GroupBusMixAdapter::from_compiled_plan(plan);

        let c1 = make_compiled_track(t1, vec![[0.1; BLOCK_FRAMES]], vec![[0.1; BLOCK_FRAMES]], 0);
        let c_unknown = make_compiled_track(
            t_unknown,
            vec![[0.1; BLOCK_FRAMES]],
            vec![[0.1; BLOCK_FRAMES]],
            0,
        );

        let mut out = BlockOutput {
            left: [0.9; BLOCK_FRAMES],
            right: [-0.9; BLOCK_FRAMES],
        };
        let err = adapter
            .mix_block_from_tracks(&[c1.clone(), c_unknown], &mut out)
            .unwrap_err();
        assert_eq!(
            err,
            GroupBusMixError::TrackNotFound {
                track_id: t_unknown
            }
        );
        assert_block_zero(&out);

        out.left.fill(0.9);
        out.right.fill(-0.9);
        let err = adapter.mix_block_from_tracks(&[c1], &mut out).unwrap_err();
        assert_eq!(
            err,
            GroupBusMixError::TrackInputCountMismatch {
                provided: 1,
                expected: 2
            }
        );
        assert_block_zero(&out);
    }

    #[test]
    fn mix_block_from_tracks_sanitizes_non_finite_huge_and_subnormal_values() {
        let t1 = TrackId::new(1);
        let tracks = [GroupBusTrackSpec::new(t1, None, 0.0, 0.0, false, false, 0)];
        let plan = GroupBusMixAdapter::compile_from_specs(&tracks, &[], make_config()).unwrap();
        let mut adapter = GroupBusMixAdapter::from_compiled_plan(plan);

        let mut l = [0.0_f64; BLOCK_FRAMES];
        let mut r = [0.0_f64; BLOCK_FRAMES];
        l[0] = f64::NAN;
        l[1] = f64::INFINITY;
        l[2] = f64::NEG_INFINITY;
        l[3] = 1e300;
        l[4] = -1e300;
        l[5] = 1e-30;
        l[6] = 0.25;
        r[0] = f64::NEG_INFINITY;
        r[3] = -1e300;
        r[5] = -1e-30;
        r[6] = -0.25;

        let c1 = make_compiled_track(t1, vec![l], vec![r], 0);
        let mut out = BlockOutput::zeroed();
        adapter.mix_block_from_tracks(&[c1], &mut out).unwrap();
        assert_block_clean(&out);
        for i in 0..6 {
            assert_eq!(out.left[i], 0.0);
            assert_eq!(out.right[i], 0.0);
        }
        assert!(out.left[6] > 0.0);
        assert!(out.right[6] < 0.0);
    }

    #[test]
    fn reset_and_generation_wraparound_are_deterministic() {
        let t1 = TrackId::new(1);
        let t2 = TrackId::new(2);
        let tracks = [
            GroupBusTrackSpec::new(t1, None, 0.0, -0.5, false, false, 0),
            GroupBusTrackSpec::new(t2, None, -3.0, 0.5, false, false, 16),
        ];
        let plan = GroupBusMixAdapter::compile_from_specs(&tracks, &[], make_config()).unwrap();
        let mut adapter = GroupBusMixAdapter::from_compiled_plan(plan);

        let mut l1 = [0.0_f64; BLOCK_FRAMES];
        let mut l2 = [0.0_f64; BLOCK_FRAMES];
        for i in 0..BLOCK_FRAMES {
            l1[i] = ((i as f64) * 0.1).sin() * 0.4;
            l2[i] = ((i as f64) * 0.2).cos() * 0.3;
        }
        let c1 = make_compiled_track(t1, vec![l1], vec![l1], 0);
        let c2 = make_compiled_track(t2, vec![l2], vec![l2], 0);

        let mut out_a = BlockOutput::zeroed();
        adapter
            .mix_block_from_tracks(&[c1.clone(), c2.clone()], &mut out_a)
            .unwrap();
        assert_block_clean(&out_a);

        adapter.reset();
        adapter.seen_generation = u64::MAX;
        let mut out_b = BlockOutput::zeroed();
        adapter
            .mix_block_from_tracks(&[c1.clone(), c2], &mut out_b)
            .unwrap();
        assert_eq!(out_a.left, out_b.left);
        assert_eq!(out_a.right, out_b.right);

        let err = adapter
            .mix_block_from_tracks(&[c1.clone(), c1], &mut out_b)
            .unwrap_err();
        assert_eq!(err, GroupBusMixError::DuplicateTrackId { track_id: t1 });
        assert_block_zero(&out_b);
    }

    #[test]
    fn render_offline_sanitizes_inputs_and_is_deterministic_after_reset() {
        let t1 = TrackId::new(1);
        let tracks = [GroupBusTrackSpec::new(t1, None, 0.0, 0.0, false, false, 8)];
        let plan = GroupBusMixAdapter::compile_from_specs(&tracks, &[], make_config()).unwrap();
        let mut adapter = GroupBusMixAdapter::from_compiled_plan(plan);

        let total_frames = 200;
        let mut in_l = vec![0.0_f32; total_frames];
        let mut in_r = vec![0.0_f32; total_frames];
        for i in 0..total_frames {
            in_l[i] = ((i as f32) * 0.05).sin() * 0.5;
            in_r[i] = ((i as f32) * 0.05).cos() * 0.5;
        }
        in_l[5] = f32::NAN;
        in_l[10] = f32::INFINITY;
        in_r[15] = f32::NEG_INFINITY;
        in_r[20] = f32::MIN_POSITIVE / 8.0;

        let out_1 = adapter
            .render_offline(&[(&in_l, &in_r)], total_frames)
            .unwrap();
        for &s in out_1.master_left.iter().chain(out_1.master_right.iter()) {
            assert!(s.is_finite());
            assert!(!s.is_subnormal());
        }

        adapter.reset();
        let out_2 = adapter
            .render_offline(&[(&in_l, &in_r)], total_frames)
            .unwrap();
        assert_eq!(out_1.master_left, out_2.master_left);
        assert_eq!(out_1.master_right, out_2.master_right);
    }
}
