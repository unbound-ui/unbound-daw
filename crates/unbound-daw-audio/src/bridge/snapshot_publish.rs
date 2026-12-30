use unbound_daw_dsp::{BLOCK_FRAMES, BlockOutput, linear_to_dbfs};

use super::AudioRenderProcessor;
use crate::snapshot::{
    ChannelMeterSnapshot, EngineSnapshot, M6EngineTelemetry, MAX_METER_BUSES, MAX_METER_TRACKS,
    ModularEngineTelemetry, SpatialReverbEngineTelemetry, TrackPerfSnapshot,
};

impl AudioRenderProcessor {
    pub(super) fn publish_snapshot(&mut self, out: &BlockOutput) {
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

            let clean_l = if l.is_finite() {
                let a = l.abs();
                if a > peak_l {
                    peak_l = a;
                }
                if a >= 1.0 {
                    self.clip_count = self.clip_count.saturating_add(1);
                }
                sq_l += l * l;
                l
            } else {
                self.nan_inf_count = self.nan_inf_count.saturating_add(1);
                0.0
            };

            let clean_r = if r.is_finite() {
                let a = r.abs();
                if a > peak_r {
                    peak_r = a;
                }
                if a >= 1.0 {
                    self.clip_count = self.clip_count.saturating_add(1);
                }
                sq_r += r * r;
                r
            } else {
                self.nan_inf_count = self.nan_inf_count.saturating_add(1);
                0.0
            };

            let mono = 0.5 * (clean_l + clean_r);
            let (low, mid, high) = self.crossover.process_mono(mono);
            low_sq += low * low;
            mid_sq += mid * mid;
            high_sq += high * high;
        }

        let frames_f64 = BLOCK_FRAMES as f64;
        let rms_l = (sq_l / frames_f64).sqrt();
        let rms_r = (sq_r / frames_f64).sqrt();

        let mut track_meters = [ChannelMeterSnapshot::silent(); MAX_METER_TRACKS];
        let mut track_meter_count = 0usize;
        let mut bus_meters = [ChannelMeterSnapshot::silent(); MAX_METER_BUSES];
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
                track_meters[track_meter_count] = ChannelMeterSnapshot {
                    id: meter.id,
                    peak_dbfs_l: linear_to_dbfs(f64::from(meter.peak_l)) as f32,
                    peak_dbfs_r: linear_to_dbfs(f64::from(meter.peak_r)) as f32,
                    rms_dbfs_l: linear_to_dbfs(f64::from(meter.rms_l)) as f32,
                    rms_dbfs_r: linear_to_dbfs(f64::from(meter.rms_r)) as f32,
                    clipped: meter.clipped,
                };
                track_meter_count += 1;
            }
            for meter in active.bus_meters().take(MAX_METER_BUSES) {
                bus_meters[bus_meter_count] = ChannelMeterSnapshot {
                    id: meter.id,
                    peak_dbfs_l: linear_to_dbfs(f64::from(meter.peak_l)) as f32,
                    peak_dbfs_r: linear_to_dbfs(f64::from(meter.peak_r)) as f32,
                    rms_dbfs_l: linear_to_dbfs(f64::from(meter.rms_l)) as f32,
                    rms_dbfs_r: linear_to_dbfs(f64::from(meter.rms_r)) as f32,
                    clipped: meter.clipped,
                };
                bus_meter_count += 1;
            }
        }

        let snapshot = EngineSnapshot {
            playhead_frame: self.kernel.playhead().get(),
            active_revision: self.active_plan.as_ref().map_or(0, |p| p.revision().get()),
            is_playing: self.is_playing,
            loop_enabled: self.kernel.loop_region().is_some(),
            peak_l: peak_l as f32,
            peak_r: peak_r as f32,
            rms_l: rms_l as f32,
            rms_r: rms_r as f32,
            master_peak_dbfs_l: linear_to_dbfs(peak_l) as f32,
            master_peak_dbfs_r: linear_to_dbfs(peak_r) as f32,
            master_rms_dbfs_l: linear_to_dbfs(rms_l) as f32,
            master_rms_dbfs_r: linear_to_dbfs(rms_r) as f32,
            clip_count: self.clip_count,
            nan_inf_count: self.nan_inf_count,
            xrun_count: self.xrun_count,
            block_counter: self.block_counter,
            swap_deferred_count: self.swap_deferred_count,
            low_energy_dbfs: linear_to_dbfs((low_sq / frames_f64).sqrt()) as f32,
            mid_energy_dbfs: linear_to_dbfs((mid_sq / frames_f64).sqrt()) as f32,
            high_energy_dbfs: linear_to_dbfs((high_sq / frames_f64).sqrt()) as f32,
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
