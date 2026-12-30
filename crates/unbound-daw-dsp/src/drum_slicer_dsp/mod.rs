pub mod detector;
pub mod fft;
pub mod types;
pub mod wsola;

#[cfg(test)]
mod tests;

pub use detector::{DrumSlicerWorkspace, snap_to_zero_crossing};
pub use types::{
    DEFAULT_BASE_MIDI_PITCH, DEFAULT_BPM_MILLI, DEFAULT_FFT_SIZE, DEFAULT_SAMPLE_RATE,
    DetectedDrumSlice, DrumSliceAutoMapResult, DrumSlicerConfig, ExportedSliceMidiEvent,
    MAX_ANALYSIS_FRAMES, MAX_BPM_MILLI, MAX_EXPORTED_MIDI_EVENTS, MAX_FFT_SIZE, MAX_SAMPLE_RATE,
    MAX_SLICES, MAX_STRETCH_RATIO, MAX_WSOLA_WINDOW, MIN_BPM_MILLI, MIN_FFT_SIZE, MIN_SAMPLE_RATE,
    MIN_STRETCH_RATIO, SILENCE_FLOOR_LINEAR, SlicePlaybackState, sanitize_f32,
};
pub use wsola::export_midi_groove_events;

#[derive(Debug, Clone)]
pub struct DrumLoopSlicerEngine {
    workspace: DrumSlicerWorkspace,
    last_result: DrumSliceAutoMapResult,
    playback: SlicePlaybackState,
}

impl DrumLoopSlicerEngine {
    pub fn new(max_fft_size: usize) -> Self {
        Self {
            workspace: DrumSlicerWorkspace::new(max_fft_size),
            last_result: DrumSliceAutoMapResult::default(),
            playback: SlicePlaybackState::default(),
        }
    }

    pub const fn workspace(&self) -> &DrumSlicerWorkspace {
        &self.workspace
    }

    pub const fn last_result(&self) -> &DrumSliceAutoMapResult {
        &self.last_result
    }

    pub const fn playback_state(&self) -> SlicePlaybackState {
        self.playback
    }

    pub fn trigger_pad(&mut self, pad_index: u8) -> bool {
        let count = usize::from(self.last_result.slice_count).min(MAX_SLICES);
        for i in 0..count {
            if self.last_result.slices[i].assigned_pad == pad_index {
                self.playback.active_slice_index = Some(i as u8);
                self.playback.output_cursor = 0;
                return true;
            }
        }
        false
    }

    pub fn stop(&mut self) {
        self.playback.active_slice_index = None;
        self.playback.output_cursor = 0;
    }

    pub fn analyze_and_map_16_pads(
        &mut self,
        mono_samples: &[f32],
        cfg: &DrumSlicerConfig,
    ) -> DrumSliceAutoMapResult {
        let result =
            detector::analyze_and_map_16_pads_in_workspace(&mut self.workspace, mono_samples, cfg);
        self.last_result = result;
        self.playback = SlicePlaybackState::default();
        result
    }

    pub fn snap_to_zero_crossing(
        samples: &[f32],
        frame_idx: usize,
        max_radius_frames: usize,
    ) -> usize {
        detector::snap_to_zero_crossing(samples, frame_idx, max_radius_frames)
    }

    pub fn render_resynced_slice(
        &mut self,
        source_samples: &[f32],
        slice: &DetectedDrumSlice,
        stretch_ratio: f32,
        out_mono: &mut [f32],
    ) -> usize {
        wsola::render_resynced_slice_in_workspace(
            &mut self.workspace,
            source_samples,
            slice,
            stretch_ratio,
            out_mono,
        )
    }

    pub fn process_active_slice_block(
        &mut self,
        source_samples: &[f32],
        stretch_ratio: f32,
        out_mono: &mut [f32],
    ) -> usize {
        out_mono.fill(0.0);
        let Some(slice_idx) = self.playback.active_slice_index else {
            return 0;
        };
        let idx = usize::from(slice_idx);
        let count = usize::from(self.last_result.slice_count).min(MAX_SLICES);
        if idx >= count {
            self.stop();
            return 0;
        }
        let slice = self.last_result.slices[idx];
        let src_len = slice.len_frames();
        if src_len == 0 {
            self.stop();
            return 0;
        }
        let ratio = if stretch_ratio.is_finite() {
            stretch_ratio.clamp(MIN_STRETCH_RATIO, MAX_STRETCH_RATIO)
        } else {
            1.0
        };
        let total_out = ((src_len as f64) * f64::from(ratio)).round().max(1.0) as usize;
        if self.playback.output_cursor >= total_out {
            self.stop();
            return 0;
        }
        let remaining = total_out - self.playback.output_cursor;
        let to_write = remaining.min(out_mono.len());
        let src_start_offset = (((self.playback.output_cursor as f64) / f64::from(ratio)).floor()
            as usize)
            .min(src_len.saturating_sub(1));
        let sub_src_len = (((to_write as f64) / f64::from(ratio)).ceil() as usize)
            .max(1)
            .min(src_len.saturating_sub(src_start_offset));
        let sub_slice = DetectedDrumSlice {
            start_frame: slice.start_frame + src_start_offset,
            end_frame: (slice.start_frame + src_start_offset + sub_src_len).min(slice.end_frame),
            ..slice
        };
        let written = self.render_resynced_slice(
            source_samples,
            &sub_slice,
            ratio,
            &mut out_mono[..to_write],
        );
        self.playback.output_cursor = self.playback.output_cursor.saturating_add(written);
        if self.playback.output_cursor >= total_out || written == 0 {
            self.stop();
        }
        written
    }

    pub fn export_midi_groove_events(
        result: &DrumSliceAutoMapResult,
        source_frames: usize,
        cfg: &DrumSlicerConfig,
        ppq: u32,
    ) -> ([ExportedSliceMidiEvent; MAX_EXPORTED_MIDI_EVENTS], usize) {
        wsola::export_midi_groove_events(result, source_frames, cfg, ppq)
    }
}
