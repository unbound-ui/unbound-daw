use std::f64::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use unbound_daw_core::id::TrackId;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};

use crate::RenderSeed;
use crate::freeze::compute_wav_sha256_hex;
use crate::read_wav_stereo;
use crate::telemetry::analyze_stereo_slices_detailed;

use super::{
    DEFAULT_CHUNK_FRAMES, DEFAULT_DISK_SAFETY_MARGIN_PERCENT, DEFAULT_TRUE_PEAK_CEILING_DBTP,
    DiskSpacePrecheck, ExportCancellationToken, ExportCheckpointJournal, ExportPass, ExportStage,
    FixedDiskSpaceProbe, LoudnessTarget, PEAK_BUFFER_BUDGET_BYTES, StemTargetDescriptor,
    StreamDitherMode, StreamingBitDepth, StreamingDitherState, StreamingStemExportError,
    StreamingStemExportSpec, StreamingStemPipeline, StreamingStemSource, TailTrimConfig,
};

struct TempTestDir {
    path: PathBuf,
}

impl TempTestDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("unbound_daw_sse_{label}_{pid}_{nanos}"));
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempTestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct SineStemSource {
    sample_rate: u32,
    amplitude: f32,
    inject_nan_at: Option<u64>,
    render_calls: AtomicUsize,
}

impl SineStemSource {
    fn new(sample_rate: u32, amplitude: f32) -> Self {
        Self {
            sample_rate,
            amplitude,
            inject_nan_at: None,
            render_calls: AtomicUsize::new(0),
        }
    }
}

impl StreamingStemSource for SineStemSource {
    fn begin_pass(
        &mut self,
        _stem: &StemTargetDescriptor,
        _pass: ExportPass,
    ) -> Result<(), StreamingStemExportError> {
        Ok(())
    }

    fn render_chunk(
        &mut self,
        stem: &StemTargetDescriptor,
        frame_offset: u64,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), StreamingStemExportError> {
        self.render_calls.fetch_add(1, Ordering::Relaxed);
        let freq = if stem.is_master { 440.0 } else { 330.0 };
        let sr = f64::from(self.sample_rate);
        for i in 0..left.len() {
            let f = frame_offset + i as u64;
            let t = (f as f64) / sr;
            let s = (2.0 * PI * freq * t).sin() as f32 * self.amplitude;
            left[i] = s;
            right[i] = s * 0.95;
            if self.inject_nan_at == Some(f) {
                left[i] = f32::NAN;
                right[i] = f32::INFINITY;
            }
        }
        Ok(())
    }
}

struct ReverbDecaySource {
    sample_rate: u32,
    decay_to_minus80_secs: f64,
}

impl StreamingStemSource for ReverbDecaySource {
    fn begin_pass(
        &mut self,
        _stem: &StemTargetDescriptor,
        _pass: ExportPass,
    ) -> Result<(), StreamingStemExportError> {
        Ok(())
    }

    fn render_chunk(
        &mut self,
        _stem: &StemTargetDescriptor,
        frame_offset: u64,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), StreamingStemExportError> {
        let sr = f64::from(self.sample_rate);
        for i in 0..left.len() {
            let t = ((frame_offset + i as u64) as f64) / sr;
            let db = -80.0 * (t / self.decay_to_minus80_secs);
            let env = if db < -120.0 {
                0.0
            } else {
                0.8 * 10.0_f64.powf(db / 20.0)
            };
            let carrier = (2.0 * PI * 440.0 * t).sin();
            let sample = (carrier * env) as f32;
            left[i] = sample;
            right[i] = sample;
        }
        Ok(())
    }
}

struct BurstThenSilenceSource {
    sample_rate: u32,
    active_frames: u64,
}

impl StreamingStemSource for BurstThenSilenceSource {
    fn begin_pass(
        &mut self,
        _stem: &StemTargetDescriptor,
        _pass: ExportPass,
    ) -> Result<(), StreamingStemExportError> {
        Ok(())
    }

    fn render_chunk(
        &mut self,
        _stem: &StemTargetDescriptor,
        frame_offset: u64,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), StreamingStemExportError> {
        let sr = f64::from(self.sample_rate);
        for i in 0..left.len() {
            let f = frame_offset + i as u64;
            if f < self.active_frames {
                let t = (f as f64) / sr;
                let s = ((2.0 * PI * 523.25 * t).sin() * 0.4) as f32;
                left[i] = s;
                right[i] = s;
            } else {
                left[i] = 0.0;
                right[i] = 0.0;
            }
        }
        Ok(())
    }
}

fn make_65_stems() -> Vec<StemTargetDescriptor> {
    let mut stems = Vec::with_capacity(65);
    for idx in 1..=64_u64 {
        stems.push(StemTargetDescriptor::track(
            format!("track_{idx:02}"),
            format!("Track {idx:02}"),
            TrackId::new(idx),
        ));
    }
    stems.push(StemTargetDescriptor::master());
    stems
}

fn base_spec(
    output_dir: PathBuf,
    stems: Vec<StemTargetDescriptor>,
    end_frames: u64,
) -> StreamingStemExportSpec {
    let sample_rate = match SampleRate::new(48_000) {
        Ok(sr) => sr,
        Err(err) => panic!("48000 Hz must be valid: {err}"),
    };
    StreamingStemExportSpec {
        chunk_frames: DEFAULT_CHUNK_FRAMES,
        sample_rate,
        start: SampleFrame::new(0),
        end: SampleFrame::new(end_frames),
        bit_depth: StreamingBitDepth::Pcm16,
        dither_mode: StreamDitherMode::Tpdf,
        loudness_target: LoudnessTarget::StreamingMinus14,
        true_peak_ceiling_dbtp: DEFAULT_TRUE_PEAK_CEILING_DBTP,
        tail_trim: TailTrimConfig::disabled(),
        disk_safety_margin_percent: DEFAULT_DISK_SAFETY_MARGIN_PERCENT,
        seed: RenderSeed::new(42),
        output_dir,
        file_prefix: String::from("session"),
        stems,
        resume_from_checkpoint: false,
    }
}

#[test]
fn ac1_64_tracks_plus_master_5_minutes_peak_memory_within_32_mib() {
    let tmp_full = TempTestDir::new("ac1_65stems");
    let five_min_frames: u64 = 300 * 48_000;
    let spec_5min_65 = base_spec(
        tmp_full.path().to_path_buf(),
        make_65_stems(),
        five_min_frames,
    );
    let (estimates, raw_bytes, required_bytes) =
        DiskSpacePrecheck::estimate_required(&spec_5min_65);
    assert_eq!(estimates.len(), 65);
    assert!(raw_bytes > 3_700_000_000);
    assert!(required_bytes > raw_bytes);

    let tmp_long = TempTestDir::new("ac1_5min_single");
    let spec_5min = base_spec(
        tmp_long.path().to_path_buf(),
        vec![StemTargetDescriptor::master()],
        five_min_frames,
    );
    let mut source_long = SineStemSource::new(48_000, 0.25);
    let probe_huge = FixedDiskSpaceProbe::new(u64::MAX);
    let token = ExportCancellationToken::new();
    let report_long =
        StreamingStemPipeline::execute(&spec_5min, &mut source_long, &probe_huge, &token, |_| {});
    assert!(report_long.is_ok());
    if let Ok(rep) = report_long {
        assert_eq!(rep.artifacts.len(), 1);
        assert_eq!(rep.artifacts[0].frames_written, five_min_frames);
        assert!(
            rep.peak_buffer_bytes <= PEAK_BUFFER_BUDGET_BYTES,
            "peak_buffer_bytes {} exceeded 32 MiB budget",
            rep.peak_buffer_bytes
        );
    }

    let spec_65 = base_spec(tmp_full.path().to_path_buf(), make_65_stems(), 48_000);
    let mut source_65 = SineStemSource::new(48_000, 0.2);
    let report_65 =
        StreamingStemPipeline::execute(&spec_65, &mut source_65, &probe_huge, &token, |_| {});
    assert!(report_65.is_ok());
    if let Ok(rep) = report_65 {
        assert_eq!(rep.artifacts.len(), 65);
        assert!(
            rep.peak_buffer_bytes <= PEAK_BUFFER_BUDGET_BYTES,
            "peak_buffer_bytes {} exceeded 32 MiB budget",
            rep.peak_buffer_bytes
        );
        for art in &rep.artifacts {
            assert!(art.output_path.exists());
            assert_eq!(art.frames_written, 48_000);
        }
    }
}

#[test]
fn ac2_disk_space_precheck_aborts_before_frame_zero_with_zero_residuals() {
    let tmp = TempTestDir::new("ac2_disk_low");
    let spec = base_spec(tmp.path().to_path_buf(), make_65_stems(), 300 * 48_000);
    let mut source = SineStemSource::new(48_000, 0.3);
    let probe = FixedDiskSpaceProbe::new(1024);
    let token = ExportCancellationToken::new();
    let mut stages = Vec::new();

    let result = StreamingStemPipeline::execute(&spec, &mut source, &probe, &token, |ev| {
        stages.push(ev.stage);
    });

    match result {
        Err(StreamingStemExportError::InsufficientDiskSpace {
            required_bytes,
            available_bytes,
        }) => {
            assert_eq!(available_bytes, 1024);
            assert!(required_bytes > available_bytes);
        }
        other => panic!("expected InsufficientDiskSpace, got {other:?}"),
    }
    assert_eq!(source.render_calls.load(Ordering::Relaxed), 0);
    assert_eq!(stages, vec![ExportStage::Preflight]);
    assert!(!tmp.path().exists());
}

#[test]
fn ac3_cancellation_at_chunk_boundary_exits_within_one_chunk_and_cleans_temps() {
    let tmp = TempTestDir::new("ac3_cancel");
    let stems = vec![
        StemTargetDescriptor::track("stem_a", "Stem A", TrackId::new(1)),
        StemTargetDescriptor::track("stem_b", "Stem B", TrackId::new(2)),
        StemTargetDescriptor::track("stem_c", "Stem C", TrackId::new(3)),
        StemTargetDescriptor::master(),
    ];
    let total_frames = (DEFAULT_CHUNK_FRAMES as u64) * 8;
    let mut spec = base_spec(tmp.path().to_path_buf(), stems, total_frames);
    let mut source = SineStemSource::new(48_000, 0.25);
    let probe = FixedDiskSpaceProbe::new(1_000_000_000);
    let token = ExportCancellationToken::new();
    let cancel_trigger = token.clone();
    let mut chunks_after_cancel = 0_u64;
    let mut cancel_issued = false;

    let result = StreamingStemPipeline::execute(&spec, &mut source, &probe, &token, |ev| {
        if cancel_issued && ev.stage == ExportStage::Pass2StreamRender {
            chunks_after_cancel += 1;
        }
        if !cancel_issued
            && ev.stage == ExportStage::Pass2StreamRender
            && ev.stem_index == 2
            && ev.completed_frames >= (DEFAULT_CHUNK_FRAMES as u64) * 3
        {
            cancel_issued = true;
            cancel_trigger.cancel();
        }
    });

    match result {
        Err(StreamingStemExportError::Cancelled {
            completed_stems,
            total_stems,
            ..
        }) => {
            assert_eq!(completed_stems, 2);
            assert_eq!(total_stems, 4);
        }
        other => panic!("expected Cancelled, got {other:?}"),
    }
    assert!(chunks_after_cancel <= 1);

    let entries: Vec<PathBuf> = fs::read_dir(tmp.path())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    for entry in &entries {
        let name = entry
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().to_string());
        assert!(!name.ends_with(".tmp"), "leftover tmp file: {name}");
    }

    let journal_path = StreamingStemPipeline::checkpoint_journal_path(&spec);
    assert!(journal_path.exists());
    let journal = ExportCheckpointJournal::load_or_new(journal_path);
    assert!(journal.is_ok());
    if let Ok(j) = journal {
        assert_eq!(j.completed_count(), 2);
        assert!(j.is_completed("stem_a"));
        assert!(j.is_completed("stem_b"));
        assert!(!j.is_completed("stem_c"));
    }

    token.reset();
    spec.resume_from_checkpoint = true;
    let mut resume_source = SineStemSource::new(48_000, 0.25);
    let resumed = StreamingStemPipeline::execute(&spec, &mut resume_source, &probe, &token, |_| {});
    assert!(resumed.is_ok());
    if let Ok(rep) = resumed {
        assert_eq!(rep.artifacts.len(), 4);
        assert!(rep.artifacts[0].resumed_from_checkpoint);
        assert!(rep.artifacts[1].resumed_from_checkpoint);
        assert!(!rep.artifacts[2].resumed_from_checkpoint);
        assert!(!rep.artifacts[3].resumed_from_checkpoint);
        for art in &rep.artifacts {
            assert!(art.output_path.exists());
        }
    }
}

#[test]
fn ac4_reverb_tail_extension_smooth_fadeout_and_silence_trim() {
    let tmp_tail = TempTestDir::new("ac4_reverb_tail");
    let mut spec_tail = base_spec(
        tmp_tail.path().to_path_buf(),
        vec![StemTargetDescriptor::master()],
        48_000,
    );
    spec_tail.bit_depth = StreamingBitDepth::Float32;
    spec_tail.dither_mode = StreamDitherMode::Off;
    spec_tail.loudness_target = LoudnessTarget::Bypass;
    spec_tail.tail_trim = TailTrimConfig {
        enabled: true,
        threshold_dbfs: -80.0,
        max_tail_secs: 10.0,
        silence_hold_ms: 150.0,
        fade_out_ms: 25.0,
    };

    let mut reverb_source = ReverbDecaySource {
        sample_rate: 48_000,
        decay_to_minus80_secs: 4.0,
    };
    let probe = FixedDiskSpaceProbe::new(1_000_000_000);
    let token = ExportCancellationToken::new();
    let res =
        StreamingStemPipeline::execute(&spec_tail, &mut reverb_source, &probe, &token, |_| {});
    assert!(res.is_ok());
    if let Ok(rep) = res {
        let art = &rep.artifacts[0];
        assert!(art.tail_decision.extended_frames > 100_000);
        assert!(art.frames_written >= 180_000);
        assert!(art.frames_written <= 210_000);

        let wav = read_wav_stereo(&art.output_path);
        assert!(wav.is_ok());
        if let Ok((_sr, left, right)) = wav {
            assert_eq!(left.len() as u64, art.frames_written);
            let last_l = left.last().copied().unwrap_or(1.0).abs();
            let last_r = right.last().copied().unwrap_or(1.0).abs();
            assert!(last_l < 1e-4, "tail end left not faded smoothly: {last_l}");
            assert!(last_r < 1e-4, "tail end right not faded smoothly: {last_r}");
            let fade_tail_start = left.len().saturating_sub(1_200);
            let mut max_step = 0.0_f32;
            for i in (fade_tail_start + 1)..left.len() {
                max_step = max_step.max((left[i] - left[i - 1]).abs());
            }
            assert!(
                max_step < 1e-2,
                "hard-cut pop detected: max_step={max_step}"
            );
        }
    }

    let tmp_trim = TempTestDir::new("ac4_silence_trim");
    let mut spec_trim = base_spec(
        tmp_trim.path().to_path_buf(),
        vec![StemTargetDescriptor::master()],
        48_000 * 4,
    );
    spec_trim.bit_depth = StreamingBitDepth::Float32;
    spec_trim.dither_mode = StreamDitherMode::Off;
    spec_trim.loudness_target = LoudnessTarget::Bypass;
    spec_trim.tail_trim = TailTrimConfig::default_reverb_tail();

    let mut burst_source = BurstThenSilenceSource {
        sample_rate: 48_000,
        active_frames: 48_000,
    };
    let res_trim =
        StreamingStemPipeline::execute(&spec_trim, &mut burst_source, &probe, &token, |_| {});
    assert!(res_trim.is_ok());
    if let Ok(rep) = res_trim {
        let art = &rep.artifacts[0];
        assert!(art.tail_decision.trimmed_frames > 48_000 * 2);
        assert!(art.frames_written <= 50_000);
        assert!(art.frames_written >= 48_000);
    }
}

#[test]
fn ac5_continuous_tpdf_dither_across_chunks_and_acoustic_purity() {
    let total = 10_000_usize;
    let mut left = Vec::with_capacity(total);
    let mut right = Vec::with_capacity(total);
    for i in 0..total {
        let t = (i as f64) / 48_000.0;
        left.push(((2.0 * PI * 997.0 * t).sin() * 0.15) as f32);
        right.push(((2.0 * PI * 1_237.0 * t).sin() * 0.12) as f32);
    }

    for bit_depth in [StreamingBitDepth::Pcm16, StreamingBitDepth::Pcm24] {
        for mode in [StreamDitherMode::Tpdf, StreamDitherMode::TpdfNoiseShaped] {
            let mut single = StreamingDitherState::new(bit_depth, mode, RenderSeed::new(777), 3);
            let mut ref_l = Vec::new();
            let mut ref_r = Vec::new();
            single.quantize_chunk_to_i32(&left, &right, &mut ref_l, &mut ref_r);

            for chunk_size in [128_usize, 1_024, 4_096, 4_097] {
                let mut stream =
                    StreamingDitherState::new(bit_depth, mode, RenderSeed::new(777), 3);
                let mut acc_l = Vec::with_capacity(total);
                let mut acc_r = Vec::with_capacity(total);
                let mut tmp_l = Vec::new();
                let mut tmp_r = Vec::new();
                let mut offset = 0;
                while offset < total {
                    let end = (offset + chunk_size).min(total);
                    stream.quantize_chunk_to_i32(
                        &left[offset..end],
                        &right[offset..end],
                        &mut tmp_l,
                        &mut tmp_r,
                    );
                    acc_l.extend_from_slice(&tmp_l);
                    acc_r.extend_from_slice(&tmp_r);
                    offset = end;
                }
                assert_eq!(acc_l, ref_l);
                assert_eq!(acc_r, ref_r);
            }
        }
    }

    for (bit_depth, dither_mode) in [
        (StreamingBitDepth::Pcm16, StreamDitherMode::Tpdf),
        (StreamingBitDepth::Pcm24, StreamDitherMode::TpdfNoiseShaped),
        (StreamingBitDepth::Float32, StreamDitherMode::Off),
    ] {
        let tmp = TempTestDir::new(bit_depth.label());
        let mut spec = base_spec(
            tmp.path().to_path_buf(),
            vec![StemTargetDescriptor::master()],
            48_000 * 2,
        );
        spec.bit_depth = bit_depth;
        spec.dither_mode = dither_mode;
        spec.true_peak_ceiling_dbtp = -1.0;

        let mut source = SineStemSource::new(48_000, 1.8);
        source.inject_nan_at = Some(5_000);
        let probe = FixedDiskSpaceProbe::new(1_000_000_000);
        let token = ExportCancellationToken::new();

        let res = StreamingStemPipeline::execute(&spec, &mut source, &probe, &token, |_| {});
        assert!(res.is_ok());
        if let Ok(rep) = res {
            let art = &rep.artifacts[0];
            assert_eq!(art.nan_inf_count, 0);
            assert_eq!(art.clip_sample_count, 0);
            assert!(
                art.post_true_peak_dbtp <= spec.true_peak_ceiling_dbtp + 0.01,
                "post_true_peak_dbtp {} exceeded ceiling + 0.01",
                art.post_true_peak_dbtp
            );

            let raw = fs::read(&art.output_path);
            assert!(raw.is_ok());
            if let Ok(bytes) = raw {
                assert_eq!(art.sha256_hex, compute_wav_sha256_hex(&bytes));
            }

            let decoded = read_wav_stereo(&art.output_path);
            assert!(decoded.is_ok());
            if let Ok((sr, dec_l, dec_r)) = decoded {
                assert_eq!(sr.get(), 48_000);
                let detailed = analyze_stereo_slices_detailed(&dec_l, &dec_r, sr);
                assert_eq!(detailed.core.nan_inf_count, 0);
                assert_eq!(detailed.core.clip_sample_count, 0);
                assert!(
                    detailed.true_peak_dbtp <= spec.true_peak_ceiling_dbtp + 0.01,
                    "decoded true_peak_dbtp {} exceeded ceiling + 0.01",
                    detailed.true_peak_dbtp
                );
            }
        }
    }
}

#[test]
fn spec_validation_rejects_invalid_configs() {
    let tmp = TempTestDir::new("validation");
    let mut spec = base_spec(
        tmp.path().to_path_buf(),
        vec![StemTargetDescriptor::master()],
        48_000,
    );
    spec.chunk_frames = 16;
    assert!(matches!(
        spec.validate(),
        Err(StreamingStemExportError::InvalidChunkFrames { .. })
    ));

    spec.chunk_frames = DEFAULT_CHUNK_FRAMES;
    spec.end = SampleFrame::new(0);
    assert!(matches!(
        spec.validate(),
        Err(StreamingStemExportError::InvalidRenderRange { .. })
    ));

    spec.end = SampleFrame::new(48_000);
    spec.stems = vec![
        StemTargetDescriptor::master(),
        StemTargetDescriptor::master(),
    ];
    assert!(matches!(
        spec.validate(),
        Err(StreamingStemExportError::DuplicateStemId(_))
    ));
}
