use unbound_daw_dsp::{BLOCK_FRAMES, BlockOutput};

use super::{AudioRenderProcessor, LinearChannelMeter, LinearEngineSnapshot};
use crate::snapshot::{
    M6EngineTelemetry, MAX_METER_BUSES, MAX_METER_TRACKS, ModularEngineTelemetry,
    SpatialReverbEngineTelemetry, TrackPerfSnapshot,
};

impl AudioRenderProcessor {
    pub(super) fn publish_snapshot(&mut self, out: &mut BlockOutput) {
        let fw_stats = self
            .output_firewall
            .sanitize_stereo_in_place(&mut out.left, &mut out.right);
        self.nan_inf_count = self
            .nan_inf_count
            .saturating_add(fw_stats.sanitized_non_finite);
        self.clip_count = self.clip_count.saturating_add(fw_stats.clamped_samples);

        let mut peak_l = 0.0_f64;
        let mut peak_r = 0.0_f64;
        let mut sq_l = 0.0_f64;
        let mut sq_r = 0.0_f64;
        let mut low_sq = 0.0_f64;
        let mut mid_sq = 0.0_f64;
        let mut high_sq = 0.0_f64;

        for i in 0..BLOCK_FRAMES {
            let l = f64::from(out.left[i]);
            let r = f64::from(out.right[i]);

            let al = l.abs();
            if al > peak_l {
                peak_l = al;
            }
            if al >= 1.0 && fw_stats.clamped_samples == 0 {
                self.clip_count = self.clip_count.saturating_add(1);
            }
            sq_l += l * l;

            let ar = r.abs();
            if ar > peak_r {
                peak_r = ar;
            }
            if ar >= 1.0 && fw_stats.clamped_samples == 0 {
                self.clip_count = self.clip_count.saturating_add(1);
            }
            sq_r += r * r;

            let mono = 0.5 * (l + r);
            let (low, mid, high) = self.crossover.process_mono(mono);
            low_sq += low * low;
            mid_sq += mid * mid;
            high_sq += high * high;
        }

        let frames_f64 = BLOCK_FRAMES as f64;
        let rms_l = (sq_l / frames_f64).sqrt();
        let rms_r = (sq_r / frames_f64).sqrt();
        let low_rms_linear = (low_sq / frames_f64).sqrt() as f32;
        let mid_rms_linear = (mid_sq / frames_f64).sqrt() as f32;
        let high_rms_linear = (high_sq / frames_f64).sqrt() as f32;

        self.linear_telemetry_tx
            .accumulate_master_stereo(&out.left[..BLOCK_FRAMES], &out.right[..BLOCK_FRAMES]);
        let _ = self.linear_telemetry_tx.finish_block();

        let mut track_meters = [LinearChannelMeter::silent(); MAX_METER_TRACKS];
        let mut track_meter_count = 0usize;
        let mut bus_meters = [LinearChannelMeter::silent(); MAX_METER_BUSES];
        let mut bus_meter_count = 0usize;
        let mut frozen_bypass_track_count = 0u8;
        let mut active_track_dsp_nodes = 0u32;
        let mut active_voices = 0u32;
        let mut track_perfs = [TrackPerfSnapshot::empty(); MAX_METER_TRACKS];
        let mut track_perf_count = 0usize;
        let mut m6 = M6EngineTelemetry::initial();
        let mut modular = ModularEngineTelemetry::initial();
        let mut spatial_reverb = SpatialReverbEngineTelemetry::initial();

        if let Some(active) = self.active_plan.as_deref() {
            m6 = active.m6_telemetry_snapshot();
            modular = active.modular_dsp_telemetry();
            spatial_reverb = active.spatial_reverb_dsp_telemetry();
            frozen_bypass_track_count =
                active.frozen_bypass_track_count().min(usize::from(u8::MAX)) as u8;
            active_track_dsp_nodes =
                active.total_active_track_dsp_nodes().min(u32::MAX as usize) as u32;
            active_voices = active.total_active_voices().min(u32::MAX as usize) as u32;
            for metric in active.track_load_metrics().take(MAX_METER_TRACKS) {
                track_perfs[track_perf_count] = TrackPerfSnapshot {
                    track_id: metric.track_id,
                    active_voices: metric.active_voices,
                    active_dsp_nodes: metric.active_dsp_nodes,
                    frozen: metric.frozen,
                    render_us: metric.render_us,
                };
                track_perf_count += 1;
            }
            for meter in active.track_meters().take(MAX_METER_TRACKS) {
                track_meters[track_meter_count] = LinearChannelMeter {
                    id: meter.id,
                    peak_l: meter.peak_l,
                    peak_r: meter.peak_r,
                    rms_l: meter.rms_l,
                    rms_r: meter.rms_r,
                    clipped: meter.clipped,
                };
                track_meter_count += 1;
            }
            for meter in active.bus_meters().take(MAX_METER_BUSES) {
                bus_meters[bus_meter_count] = LinearChannelMeter {
                    id: meter.id,
                    peak_l: meter.peak_l,
                    peak_r: meter.peak_r,
                    rms_l: meter.rms_l,
                    rms_r: meter.rms_r,
                    clipped: meter.clipped,
                };
                bus_meter_count += 1;
            }
        }

        let snapshot = LinearEngineSnapshot {
            playhead_frame: self.kernel.playhead().get(),
            active_revision: self.active_plan.as_ref().map_or(0, |p| p.revision().get()),
            is_playing: self.is_playing,
            loop_enabled: self.kernel.loop_region().is_some(),
            peak_l: peak_l as f32,
            peak_r: peak_r as f32,
            rms_l: rms_l as f32,
            rms_r: rms_r as f32,
            clip_count: self.clip_count,
            nan_inf_count: self.nan_inf_count,
            xrun_count: self.xrun_count,
            block_counter: self.block_counter,
            swap_deferred_count: self.swap_deferred_count,
            low_rms_linear,
            mid_rms_linear,
            high_rms_linear,
            track_meter_count: track_meter_count as u8,
            track_meters,
            bus_meter_count: bus_meter_count as u8,
            bus_meters,
            cpu_load_ratio: self.cpu_load_ratio,
            cpu_load_peak_ratio: self.cpu_load_peak_ratio,
            last_callback_frames: self.last_callback_frames,
            callback_frame_min: self.callback_frame_min,
            callback_frame_max: self.callback_frame_max,
            frozen_bypass_track_count,
            active_track_dsp_nodes,
            active_voices,
            track_perf_count: track_perf_count as u8,
            track_perfs,
            m6,
            modular,
            spatial_reverb,
        };
        self.active_voices = active_voices;
        self.last_snapshot = snapshot;
        self.snapshot_tx.write(snapshot);

        if let Some(active) = self.active_plan.as_deref() {
            for (track_id, gr_db) in active.track_gain_reductions().take(MAX_METER_TRACKS) {
                self.telemetry_fft_tx
                    .report_track_gain_reduction(track_id.get(), gr_db);
            }
        }
        self.telemetry_fft_tx
            .push_stereo_slices(&out.left[..BLOCK_FRAMES], &out.right[..BLOCK_FRAMES]);
    }
}
