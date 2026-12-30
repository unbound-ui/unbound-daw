use std::collections::VecDeque;
use std::f64::consts::PI;
use std::fs;
use std::mem::size_of;
use std::path::{Path, PathBuf};

use unbound_daw_core::timebase::SampleRate;

use crate::delivery_export::sanitize_file_slug;
use crate::telemetry::{KWeightingFilter, SILENCE_DBFS};

use super::chunk_writer::StreamingWavWriter;
use super::dither_stream::StreamingDitherState;
use super::error::StreamingStemExportError;
use super::preflight::{DiskSpacePrecheck, DiskSpacePrecheckReport, DiskSpaceProbe};
use super::progress::{
    ExportCancellationToken, ExportCheckpointEntry, ExportCheckpointJournal, ExportProgressEvent,
    ExportStage,
};
use super::spec::{StemTargetDescriptor, StreamingBitDepth, StreamingStemExportSpec};
use super::tail_trim::{TailTrimDecision, TailTrimScanner, apply_tail_fade_in_place};

const OVERSAMPLE_PHASES: usize = 4;
const PHASE_TAPS: usize = 12;
const TOTAL_TAPS: usize = OVERSAMPLE_PHASES * PHASE_TAPS;
const MAX_BOOST_DB: f64 = 24.0;
const MAX_ATTEN_DB: f64 = -48.0;
const SILENCE_GATE_MARGIN_DB: f64 = 0.5;
const LIMITER_LOOKAHEAD_MS: f64 = 5.0;
const LIMITER_RELEASE_MS: f64 = 80.0;
const LIMITER_CEILING_GUARD_DB: f64 = 0.12;
const LIMITER_HARD_GUARD_DB: f64 = 0.02;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportPass {
    Pass1LoudnessScan,
    Pass2StreamRender,
}

pub trait StreamingStemSource {
    fn begin_pass(
        &mut self,
        stem: &StemTargetDescriptor,
        pass: ExportPass,
    ) -> Result<(), StreamingStemExportError>;

    fn render_chunk(
        &mut self,
        stem: &StemTargetDescriptor,
        frame_offset: u64,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), StreamingStemExportError>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemExportArtifact {
    pub stem_id: String,
    pub display_name: String,
    pub is_master: bool,
    pub output_path: PathBuf,
    pub sha256_hex: String,
    pub frames_written: u64,
    pub bytes_written: u64,
    pub pre_lufs: f64,
    pub pre_true_peak_dbtp: f64,
    pub post_true_peak_dbtp: f64,
    pub applied_gain_db: f64,
    pub limiter_engaged: bool,
    pub nan_inf_count: u64,
    pub clip_sample_count: u64,
    pub resumed_from_checkpoint: bool,
    pub tail_decision: TailTrimDecision,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StreamingStemExportReport {
    pub precheck: DiskSpacePrecheckReport,
    pub artifacts: Vec<StemExportArtifact>,
    pub checkpoint_journal_path: PathBuf,
    pub total_bytes_written: u64,
    pub peak_buffer_bytes: usize,
    pub total_chunks_processed: u64,
}

struct Polyphase4xPeakDetector {
    kernels: [[f64; PHASE_TAPS]; OVERSAMPLE_PHASES],
    ring_l: [f64; PHASE_TAPS],
    ring_r: [f64; PHASE_TAPS],
    write_pos: usize,
}

impl Polyphase4xPeakDetector {
    fn new() -> Self {
        let mut kernels = [[0.0_f64; PHASE_TAPS]; OVERSAMPLE_PHASES];
        let center = (TOTAL_TAPS as f64 - 1.0) * 0.5;
        let denom = (TOTAL_TAPS - 1) as f64;
        for (phase, kernel) in kernels.iter_mut().enumerate() {
            let mut sum = 0.0_f64;
            for (tap, slot) in kernel.iter_mut().enumerate() {
                let k = tap * OVERSAMPLE_PHASES + phase;
                let x = (k as f64 - center) * 0.25;
                let sinc = if x.abs() < 1e-12 {
                    1.0
                } else {
                    (PI * x).sin() / (PI * x)
                };
                let w = 0.42 - 0.5 * (2.0 * PI * k as f64 / denom).cos()
                    + 0.08 * (4.0 * PI * k as f64 / denom).cos();
                let coeff = sinc * w;
                *slot = coeff;
                sum += coeff;
            }
            if sum.abs() > 1e-12 {
                for slot in kernel.iter_mut() {
                    *slot /= sum;
                }
            }
        }
        Self {
            kernels,
            ring_l: [0.0; PHASE_TAPS],
            ring_r: [0.0; PHASE_TAPS],
            write_pos: 0,
        }
    }

    fn process_frame(&mut self, l: f64, r: f64) -> f64 {
        self.ring_l[self.write_pos] = l;
        self.ring_r[self.write_pos] = r;
        let mut max_abs = l.abs().max(r.abs());
        for kernel in &self.kernels {
            let mut acc_l = 0.0_f64;
            let mut acc_r = 0.0_f64;
            let mut idx = self.write_pos;
            for &coeff in kernel {
                acc_l += self.ring_l[idx] * coeff;
                acc_r += self.ring_r[idx] * coeff;
                idx = if idx == 0 { PHASE_TAPS - 1 } else { idx - 1 };
            }
            max_abs = max_abs.max(acc_l.abs()).max(acc_r.abs());
        }
        self.write_pos = (self.write_pos + 1) % PHASE_TAPS;
        max_abs
    }
}

struct StreamingLoudnessMeter {
    filter_l: KWeightingFilter,
    filter_r: KWeightingFilter,
    sub_block_frames: usize,
    sub_pos: usize,
    sub_sum_sq: f64,
    ring_sub_energy: [f64; 4],
    ring_count: usize,
    ring_idx: usize,
    gated_blocks: Vec<f64>,
    total_energy: f64,
    total_frames: u64,
    tp_detector: Polyphase4xPeakDetector,
    max_true_peak_linear: f64,
}

impl StreamingLoudnessMeter {
    fn new(sample_rate: SampleRate) -> Self {
        let sub_block_frames = ((sample_rate.get() as usize) / 10).max(1);
        Self {
            filter_l: KWeightingFilter::new(sample_rate),
            filter_r: KWeightingFilter::new(sample_rate),
            sub_block_frames,
            sub_pos: 0,
            sub_sum_sq: 0.0,
            ring_sub_energy: [0.0; 4],
            ring_count: 0,
            ring_idx: 0,
            gated_blocks: Vec::new(),
            total_energy: 0.0,
            total_frames: 0,
            tp_detector: Polyphase4xPeakDetector::new(),
            max_true_peak_linear: 0.0,
        }
    }

    fn observe_chunk(&mut self, left: &[f32], right: &[f32]) {
        let frames = left.len().min(right.len());
        for i in 0..frames {
            let l = if left[i].is_finite() {
                f64::from(left[i])
            } else {
                0.0
            };
            let r = if right[i].is_finite() {
                f64::from(right[i])
            } else {
                0.0
            };
            let tp = self.tp_detector.process_frame(l, r);
            if tp > self.max_true_peak_linear {
                self.max_true_peak_linear = tp;
            }
            let kl = self.filter_l.process(l);
            let kr = self.filter_r.process(r);
            let e = kl * kl + kr * kr;
            self.sub_sum_sq += e;
            self.total_energy += e;
            self.sub_pos += 1;
            self.total_frames = self.total_frames.saturating_add(1);
            if self.sub_pos >= self.sub_block_frames {
                let mean_sub = self.sub_sum_sq / (self.sub_block_frames as f64);
                self.ring_sub_energy[self.ring_idx] = mean_sub;
                self.ring_idx = (self.ring_idx + 1) % 4;
                if self.ring_count < 4 {
                    self.ring_count += 1;
                }
                if self.ring_count == 4 {
                    let block_energy = 0.25
                        * (self.ring_sub_energy[0]
                            + self.ring_sub_energy[1]
                            + self.ring_sub_energy[2]
                            + self.ring_sub_energy[3]);
                    if block_energy > 1e-12 {
                        let block_lufs = -0.691 + 10.0 * block_energy.log10();
                        if block_lufs > -70.0 {
                            self.gated_blocks.push(block_energy);
                        }
                    }
                }
                self.sub_pos = 0;
                self.sub_sum_sq = 0.0;
            }
        }
    }

    fn buffer_bytes(&self) -> usize {
        self.gated_blocks
            .capacity()
            .saturating_mul(size_of::<f64>())
    }

    fn finalize_metrics(&self) -> (f64, f64) {
        let true_peak_dbtp = if self.max_true_peak_linear <= 1e-12 {
            SILENCE_DBFS
        } else {
            20.0 * self.max_true_peak_linear.log10()
        };

        let lufs = if self.gated_blocks.is_empty() {
            if self.total_frames == 0 {
                SILENCE_DBFS
            } else {
                let mean = self.total_energy / (self.total_frames as f64);
                if mean <= 1e-12 {
                    SILENCE_DBFS
                } else {
                    (-0.691 + 10.0 * mean.log10()).max(SILENCE_DBFS)
                }
            }
        } else {
            let abs_mean = self.gated_blocks.iter().sum::<f64>() / (self.gated_blocks.len() as f64);
            let rel_threshold_lufs = -0.691 + 10.0 * abs_mean.log10() - 10.0;
            let rel_threshold_energy = 10.0_f64.powf((rel_threshold_lufs + 0.691) / 10.0);
            let mut sum = 0.0_f64;
            let mut count = 0_usize;
            for &energy in &self.gated_blocks {
                if energy >= rel_threshold_energy {
                    sum += energy;
                    count += 1;
                }
            }
            if count == 0 {
                (-0.691 + 10.0 * abs_mean.log10()).max(SILENCE_DBFS)
            } else {
                let rel_mean = sum / (count as f64);
                (-0.691 + 10.0 * rel_mean.log10()).max(SILENCE_DBFS)
            }
        };

        (lufs, true_peak_dbtp)
    }
}

struct StreamingLookaheadLimiter {
    detector: Polyphase4xPeakDetector,
    delay_l: VecDeque<f64>,
    delay_r: VecDeque<f64>,
    peak_deque: VecDeque<(u64, f64)>,
    total_delay: usize,
    window_len: u64,
    ceiling_linear: f64,
    hard_limit: f64,
    release_coeff: f64,
    current_gain: f64,
    frame_counter: u64,
    engaged: bool,
}

impl StreamingLookaheadLimiter {
    fn new(sample_rate: SampleRate, ceiling_dbtp: f64) -> Self {
        let sr = f64::from(sample_rate.get()).max(1.0);
        let lookahead_frames = ((LIMITER_LOOKAHEAD_MS * 0.001 * sr).round() as usize).max(1);
        let group_delay = PHASE_TAPS / 2;
        let total_delay = lookahead_frames + group_delay;
        let ceiling_linear = db_to_linear(ceiling_dbtp - LIMITER_CEILING_GUARD_DB).min(0.9990);
        let hard_limit = db_to_linear(ceiling_dbtp - LIMITER_HARD_GUARD_DB).min(0.9995);
        let release_coeff = (-1.0 / (LIMITER_RELEASE_MS * 0.001 * sr)).exp();
        Self {
            detector: Polyphase4xPeakDetector::new(),
            delay_l: VecDeque::with_capacity(total_delay + 1),
            delay_r: VecDeque::with_capacity(total_delay + 1),
            peak_deque: VecDeque::with_capacity(total_delay + 1),
            total_delay,
            window_len: total_delay as u64,
            ceiling_linear,
            hard_limit,
            release_coeff,
            current_gain: 1.0,
            frame_counter: 0,
            engaged: false,
        }
    }

    fn buffer_bytes(&self) -> usize {
        self.delay_l.capacity().saturating_mul(size_of::<f64>())
            + self.delay_r.capacity().saturating_mul(size_of::<f64>())
            + self
                .peak_deque
                .capacity()
                .saturating_mul(size_of::<(u64, f64)>())
    }

    fn push_frame(&mut self, l: f64, r: f64) -> Option<(f32, f32)> {
        let clean_l = if l.is_finite() { l } else { 0.0 };
        let clean_r = if r.is_finite() { r } else { 0.0 };
        let oversampled = self.detector.process_frame(clean_l, clean_r);
        let peak = oversampled.max(clean_l.abs()).max(clean_r.abs());
        let idx = self.frame_counter;
        self.frame_counter = self.frame_counter.saturating_add(1);

        while let Some(&(_, back_peak)) = self.peak_deque.back() {
            if back_peak <= peak {
                let _ = self.peak_deque.pop_back();
            } else {
                break;
            }
        }
        self.peak_deque.push_back((idx, peak));
        let min_valid_idx = idx.saturating_sub(self.window_len);
        while let Some(&(front_idx, _)) = self.peak_deque.front() {
            if front_idx < min_valid_idx {
                let _ = self.peak_deque.pop_front();
            } else {
                break;
            }
        }

        self.delay_l.push_back(clean_l);
        self.delay_r.push_back(clean_r);

        if self.delay_l.len() <= self.total_delay {
            return None;
        }
        let dl = self.delay_l.pop_front().unwrap_or(0.0);
        let dr = self.delay_r.pop_front().unwrap_or(0.0);
        let win_peak = self
            .peak_deque
            .front()
            .map_or(0.0, |&(_, p)| p)
            .max(dl.abs())
            .max(dr.abs());

        let target_gain = if win_peak > self.ceiling_linear && win_peak > 0.0 {
            self.engaged = true;
            (self.ceiling_linear / win_peak).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if target_gain < self.current_gain {
            self.current_gain = target_gain;
        } else {
            self.current_gain =
                target_gain + (self.current_gain - target_gain) * self.release_coeff;
        }
        let out_l = (dl * self.current_gain).clamp(-self.hard_limit, self.hard_limit) as f32;
        let out_r = (dr * self.current_gain).clamp(-self.hard_limit, self.hard_limit) as f32;
        Some((out_l, out_r))
    }

    fn process_chunk(
        &mut self,
        left: &[f32],
        right: &[f32],
        out_l: &mut Vec<f32>,
        out_r: &mut Vec<f32>,
    ) {
        let frames = left.len().min(right.len());
        out_l.clear();
        out_r.clear();
        for i in 0..frames {
            if let Some((ol, or)) = self.push_frame(f64::from(left[i]), f64::from(right[i])) {
                out_l.push(ol);
                out_r.push(or);
            }
        }
    }

    fn flush(&mut self, out_l: &mut Vec<f32>, out_r: &mut Vec<f32>) {
        out_l.clear();
        out_r.clear();
        let remaining = self.delay_l.len();
        for _ in 0..remaining {
            if let Some((ol, or)) = self.push_frame(0.0, 0.0) {
                out_l.push(ol);
                out_r.push(or);
            }
        }
    }

    const fn engaged(&self) -> bool {
        self.engaged
    }
}

struct PostRenderMetrics {
    tp_detector: Polyphase4xPeakDetector,
    max_true_peak_linear: f64,
    nan_inf_count: u64,
    clip_sample_count: u64,
}

impl PostRenderMetrics {
    fn new() -> Self {
        Self {
            tp_detector: Polyphase4xPeakDetector::new(),
            max_true_peak_linear: 0.0,
            nan_inf_count: 0,
            clip_sample_count: 0,
        }
    }

    fn observe_chunk(&mut self, left: &[f32], right: &[f32]) {
        let frames = left.len().min(right.len());
        for i in 0..frames {
            let ls = left[i];
            let rs = right[i];
            let l = if ls.is_finite() {
                if ls.abs() >= 1.0 {
                    self.clip_sample_count = self.clip_sample_count.saturating_add(1);
                }
                f64::from(ls)
            } else {
                self.nan_inf_count = self.nan_inf_count.saturating_add(1);
                0.0
            };
            let r = if rs.is_finite() {
                if rs.abs() >= 1.0 {
                    self.clip_sample_count = self.clip_sample_count.saturating_add(1);
                }
                f64::from(rs)
            } else {
                self.nan_inf_count = self.nan_inf_count.saturating_add(1);
                0.0
            };
            let tp = self.tp_detector.process_frame(l, r);
            if tp > self.max_true_peak_linear {
                self.max_true_peak_linear = tp;
            }
        }
    }

    fn true_peak_dbtp(&self) -> f64 {
        if self.max_true_peak_linear <= 1e-12 {
            SILENCE_DBFS
        } else {
            20.0 * self.max_true_peak_linear.log10()
        }
    }
}

pub struct StreamingStemPipeline;

impl StreamingStemPipeline {
    pub fn checkpoint_journal_path(spec: &StreamingStemExportSpec) -> PathBuf {
        spec.output_dir
            .join(format!("{}.checkpoint.journal", spec.file_prefix))
    }

    pub fn stem_output_path(
        spec: &StreamingStemExportSpec,
        stem: &StemTargetDescriptor,
    ) -> PathBuf {
        let slug = sanitize_file_slug(&stem.stem_id);
        spec.output_dir
            .join(format!("{}_{}.wav", spec.file_prefix, slug))
    }

    pub fn execute<S, F>(
        spec: &StreamingStemExportSpec,
        source: &mut S,
        disk_probe: &dyn DiskSpaceProbe,
        cancel_token: &ExportCancellationToken,
        mut on_progress: F,
    ) -> Result<StreamingStemExportReport, StreamingStemExportError>
    where
        S: StreamingStemSource,
        F: FnMut(ExportProgressEvent),
    {
        spec.validate()?;

        let total_stems = spec.stems.len();
        let nominal_frames = spec.nominal_frames();
        on_progress(ExportProgressEvent {
            stage: ExportStage::Preflight,
            stem_index: 0,
            total_stems,
            stem_id: None,
            completed_frames: 0,
            total_frames: nominal_frames,
            progress_percent: 0.0,
            bytes_written: 0,
        });

        let precheck = DiskSpacePrecheck::verify(spec, disk_probe)?;

        if cancel_token.is_cancelled() {
            on_progress(ExportProgressEvent {
                stage: ExportStage::Cancelled,
                stem_index: 0,
                total_stems,
                stem_id: None,
                completed_frames: 0,
                total_frames: nominal_frames,
                progress_percent: 0.0,
                bytes_written: 0,
            });
            return Err(StreamingStemExportError::Cancelled {
                completed_stems: 0,
                total_stems,
                completed_frames: 0,
            });
        }

        fs::create_dir_all(&spec.output_dir)?;
        let journal_path = Self::checkpoint_journal_path(spec);
        let mut journal = if spec.resume_from_checkpoint {
            ExportCheckpointJournal::load_or_new(journal_path.clone())?
        } else {
            ExportCheckpointJournal::new(journal_path.clone())
        };

        let chunk_frames = spec.chunk_frames;
        let mut chunk_l = vec![0.0_f32; chunk_frames];
        let mut chunk_r = vec![0.0_f32; chunk_frames];
        let mut lim_l = Vec::with_capacity(chunk_frames);
        let mut lim_r = Vec::with_capacity(chunk_frames);
        let mut pcm_l = Vec::with_capacity(chunk_frames);
        let mut pcm_r = Vec::with_capacity(chunk_frames);

        let base_buf_bytes = chunk_l.capacity().saturating_mul(size_of::<f32>())
            + chunk_r.capacity().saturating_mul(size_of::<f32>())
            + lim_l.capacity().saturating_mul(size_of::<f32>())
            + lim_r.capacity().saturating_mul(size_of::<f32>())
            + pcm_l.capacity().saturating_mul(size_of::<i32>())
            + pcm_r.capacity().saturating_mul(size_of::<i32>());

        let mut peak_buffer_bytes = base_buf_bytes;
        let mut total_bytes_written = 0_u64;
        let mut total_chunks_processed = 0_u64;
        let mut artifacts = Vec::with_capacity(total_stems);

        for (stem_idx, stem) in spec.stems.iter().enumerate() {
            let output_path = Self::stem_output_path(spec, stem);
            if spec.resume_from_checkpoint
                && let Some(entry) = journal.get(&stem.stem_id).cloned()
                && entry.output_path.exists()
            {
                total_bytes_written = total_bytes_written.saturating_add(entry.bytes_written);
                artifacts.push(StemExportArtifact {
                    stem_id: stem.stem_id.clone(),
                    display_name: stem.display_name.clone(),
                    is_master: stem.is_master,
                    output_path: entry.output_path,
                    sha256_hex: entry.sha256_hex,
                    frames_written: entry.frames_written,
                    bytes_written: entry.bytes_written,
                    pre_lufs: SILENCE_DBFS,
                    pre_true_peak_dbtp: SILENCE_DBFS,
                    post_true_peak_dbtp: SILENCE_DBFS,
                    applied_gain_db: 0.0,
                    limiter_engaged: false,
                    nan_inf_count: 0,
                    clip_sample_count: 0,
                    resumed_from_checkpoint: true,
                    tail_decision: TailTrimDecision {
                        nominal_frames,
                        effective_end_frame: entry.frames_written,
                        fade_start_frame: entry.frames_written,
                        fade_frames: 0,
                        extended_frames: entry.frames_written.saturating_sub(nominal_frames),
                        trimmed_frames: nominal_frames.saturating_sub(entry.frames_written),
                    },
                });
                continue;
            }

            source.begin_pass(stem, ExportPass::Pass1LoudnessScan)?;
            let mut meter = StreamingLoudnessMeter::new(spec.sample_rate);
            let mut tail_scanner =
                TailTrimScanner::new(spec.tail_trim, nominal_frames, spec.sample_rate);
            let max_scan_frames = tail_scanner.max_total_frames();
            let mut scan_offset = 0_u64;

            while scan_offset < max_scan_frames && !tail_scanner.should_stop_tail_scan() {
                if cancel_token.is_cancelled() {
                    cleanup_prefix_temps(&spec.output_dir, &spec.file_prefix);
                    if journal.completed_count() > 0 {
                        let _ = journal.persist_atomic();
                    }
                    on_progress(ExportProgressEvent {
                        stage: ExportStage::Cancelled,
                        stem_index: stem_idx,
                        total_stems,
                        stem_id: Some(stem.stem_id.clone()),
                        completed_frames: scan_offset,
                        total_frames: max_scan_frames,
                        progress_percent: compute_overall_percent(
                            stem_idx,
                            total_stems,
                            0,
                            scan_offset,
                            max_scan_frames,
                        ),
                        bytes_written: total_bytes_written,
                    });
                    return Err(StreamingStemExportError::Cancelled {
                        completed_stems: journal.completed_count(),
                        total_stems,
                        completed_frames: scan_offset,
                    });
                }

                let remaining = (max_scan_frames - scan_offset) as usize;
                let n = remaining.min(chunk_frames);
                chunk_l[..n].fill(0.0);
                chunk_r[..n].fill(0.0);
                source.render_chunk(stem, scan_offset, &mut chunk_l[..n], &mut chunk_r[..n])?;
                meter.observe_chunk(&chunk_l[..n], &chunk_r[..n]);
                tail_scanner.observe_chunk(&chunk_l[..n], &chunk_r[..n]);
                scan_offset = scan_offset.saturating_add(n as u64);
                total_chunks_processed = total_chunks_processed.saturating_add(1);

                let current_buf = base_buf_bytes.saturating_add(meter.buffer_bytes());
                if current_buf > peak_buffer_bytes {
                    peak_buffer_bytes = current_buf;
                }

                on_progress(ExportProgressEvent {
                    stage: ExportStage::Pass1LoudnessScan,
                    stem_index: stem_idx,
                    total_stems,
                    stem_id: Some(stem.stem_id.clone()),
                    completed_frames: scan_offset,
                    total_frames: max_scan_frames,
                    progress_percent: compute_overall_percent(
                        stem_idx,
                        total_stems,
                        0,
                        scan_offset,
                        max_scan_frames,
                    ),
                    bytes_written: total_bytes_written,
                });
            }

            let tail_decision = tail_scanner.finalize();
            let (pre_lufs, pre_true_peak_dbtp) = meter.finalize_metrics();
            let applied_gain_db = if let Some(target_lufs) = spec.loudness_target.target_lufs()
                && pre_lufs > SILENCE_DBFS + SILENCE_GATE_MARGIN_DB
                && pre_lufs.is_finite()
            {
                (target_lufs - pre_lufs).clamp(MAX_ATTEN_DB, MAX_BOOST_DB)
            } else {
                0.0
            };
            let gain_linear = db_to_linear(applied_gain_db);

            source.begin_pass(stem, ExportPass::Pass2StreamRender)?;
            let mut writer = StreamingWavWriter::create(
                output_path.clone(),
                spec.sample_rate,
                spec.bit_depth,
                chunk_frames,
            )?;
            let mut limiter =
                StreamingLookaheadLimiter::new(spec.sample_rate, spec.true_peak_ceiling_dbtp);
            let mut dither = StreamingDitherState::new(
                spec.bit_depth,
                spec.dither_mode,
                spec.seed,
                stem_idx as u64,
            );
            let mut post_metrics = PostRenderMetrics::new();

            let pass2_buf = base_buf_bytes
                .saturating_add(writer.buffer_capacity_bytes())
                .saturating_add(limiter.buffer_bytes());
            if pass2_buf > peak_buffer_bytes {
                peak_buffer_bytes = pass2_buf;
            }

            let effective_frames = tail_decision.effective_end_frame;
            let mut render_offset = 0_u64;
            let mut emitted_frames = 0_u64;

            while render_offset < effective_frames {
                if cancel_token.is_cancelled() {
                    writer.abort_and_cleanup();
                    cleanup_prefix_temps(&spec.output_dir, &spec.file_prefix);
                    if journal.completed_count() > 0 {
                        let _ = journal.persist_atomic();
                    }
                    on_progress(ExportProgressEvent {
                        stage: ExportStage::Cancelled,
                        stem_index: stem_idx,
                        total_stems,
                        stem_id: Some(stem.stem_id.clone()),
                        completed_frames: render_offset,
                        total_frames: effective_frames,
                        progress_percent: compute_overall_percent(
                            stem_idx,
                            total_stems,
                            1,
                            render_offset,
                            effective_frames,
                        ),
                        bytes_written: total_bytes_written,
                    });
                    return Err(StreamingStemExportError::Cancelled {
                        completed_stems: journal.completed_count(),
                        total_stems,
                        completed_frames: render_offset,
                    });
                }

                let remaining = (effective_frames - render_offset) as usize;
                let n = remaining.min(chunk_frames);
                chunk_l[..n].fill(0.0);
                chunk_r[..n].fill(0.0);
                if let Err(err) =
                    source.render_chunk(stem, render_offset, &mut chunk_l[..n], &mut chunk_r[..n])
                {
                    writer.abort_and_cleanup();
                    return Err(err);
                }
                for i in 0..n {
                    let l = if chunk_l[i].is_finite() {
                        f64::from(chunk_l[i]) * gain_linear
                    } else {
                        0.0
                    };
                    let r = if chunk_r[i].is_finite() {
                        f64::from(chunk_r[i]) * gain_linear
                    } else {
                        0.0
                    };
                    chunk_l[i] = l as f32;
                    chunk_r[i] = r as f32;
                }

                limiter.process_chunk(&chunk_l[..n], &chunk_r[..n], &mut lim_l, &mut lim_r);
                if !lim_l.is_empty() {
                    apply_tail_fade_in_place(tail_decision, emitted_frames, &mut lim_l, &mut lim_r);
                    post_metrics.observe_chunk(&lim_l, &lim_r);
                    if let Err(err) = write_processed_chunk(
                        &mut writer,
                        spec.bit_depth,
                        &mut dither,
                        &lim_l,
                        &lim_r,
                        &mut pcm_l,
                        &mut pcm_r,
                    ) {
                        writer.abort_and_cleanup();
                        return Err(err);
                    }
                    emitted_frames = emitted_frames.saturating_add(lim_l.len() as u64);
                }

                render_offset = render_offset.saturating_add(n as u64);
                total_chunks_processed = total_chunks_processed.saturating_add(1);

                let current_buf = base_buf_bytes
                    .saturating_add(writer.buffer_capacity_bytes())
                    .saturating_add(limiter.buffer_bytes());
                if current_buf > peak_buffer_bytes {
                    peak_buffer_bytes = current_buf;
                }

                on_progress(ExportProgressEvent {
                    stage: ExportStage::Pass2StreamRender,
                    stem_index: stem_idx,
                    total_stems,
                    stem_id: Some(stem.stem_id.clone()),
                    completed_frames: render_offset,
                    total_frames: effective_frames,
                    progress_percent: compute_overall_percent(
                        stem_idx,
                        total_stems,
                        1,
                        render_offset,
                        effective_frames,
                    ),
                    bytes_written: total_bytes_written.saturating_add(writer.bytes_written()),
                });
            }

            limiter.flush(&mut lim_l, &mut lim_r);
            if !lim_l.is_empty() {
                let allowed = effective_frames.saturating_sub(emitted_frames) as usize;
                let flush_n = lim_l.len().min(allowed);
                if flush_n > 0 {
                    lim_l.truncate(flush_n);
                    lim_r.truncate(flush_n);
                    apply_tail_fade_in_place(tail_decision, emitted_frames, &mut lim_l, &mut lim_r);
                    post_metrics.observe_chunk(&lim_l, &lim_r);
                    if let Err(err) = write_processed_chunk(
                        &mut writer,
                        spec.bit_depth,
                        &mut dither,
                        &lim_l,
                        &lim_r,
                        &mut pcm_l,
                        &mut pcm_r,
                    ) {
                        writer.abort_and_cleanup();
                        return Err(err);
                    }
                }
            }

            on_progress(ExportProgressEvent {
                stage: ExportStage::Finalizing,
                stem_index: stem_idx,
                total_stems,
                stem_id: Some(stem.stem_id.clone()),
                completed_frames: effective_frames,
                total_frames: effective_frames,
                progress_percent: compute_overall_percent(
                    stem_idx,
                    total_stems,
                    1,
                    effective_frames,
                    effective_frames.max(1),
                ),
                bytes_written: total_bytes_written.saturating_add(writer.bytes_written()),
            });

            let finalized = writer.finalize()?;
            total_bytes_written = total_bytes_written.saturating_add(finalized.bytes_written);

            journal.record_completed(ExportCheckpointEntry {
                stem_id: stem.stem_id.clone(),
                output_path: finalized.output_path.clone(),
                sha256_hex: finalized.sha256_hex.clone(),
                bytes_written: finalized.bytes_written,
                frames_written: finalized.frames_written,
            });
            journal.persist_atomic()?;

            artifacts.push(StemExportArtifact {
                stem_id: stem.stem_id.clone(),
                display_name: stem.display_name.clone(),
                is_master: stem.is_master,
                output_path: finalized.output_path,
                sha256_hex: finalized.sha256_hex,
                frames_written: finalized.frames_written,
                bytes_written: finalized.bytes_written,
                pre_lufs,
                pre_true_peak_dbtp,
                post_true_peak_dbtp: post_metrics.true_peak_dbtp(),
                applied_gain_db,
                limiter_engaged: limiter.engaged(),
                nan_inf_count: post_metrics.nan_inf_count,
                clip_sample_count: post_metrics.clip_sample_count,
                resumed_from_checkpoint: false,
                tail_decision,
            });
        }

        on_progress(ExportProgressEvent {
            stage: ExportStage::Completed,
            stem_index: total_stems,
            total_stems,
            stem_id: None,
            completed_frames: nominal_frames,
            total_frames: nominal_frames,
            progress_percent: 100.0,
            bytes_written: total_bytes_written,
        });

        Ok(StreamingStemExportReport {
            precheck,
            artifacts,
            checkpoint_journal_path: journal_path,
            total_bytes_written,
            peak_buffer_bytes,
            total_chunks_processed,
        })
    }
}

fn write_processed_chunk(
    writer: &mut StreamingWavWriter,
    bit_depth: StreamingBitDepth,
    dither: &mut StreamingDitherState,
    left: &[f32],
    right: &[f32],
    pcm_l: &mut Vec<i32>,
    pcm_r: &mut Vec<i32>,
) -> Result<(), StreamingStemExportError> {
    match bit_depth {
        StreamingBitDepth::Float32 => {
            let _ = writer.write_f32_chunk(left, right)?;
        }
        StreamingBitDepth::Pcm16 | StreamingBitDepth::Pcm24 => {
            dither.quantize_chunk_to_i32(left, right, pcm_l, pcm_r);
            let _ = writer.write_pcm_i32_chunk(pcm_l, pcm_r)?;
        }
    }
    Ok(())
}

fn cleanup_prefix_temps(dir: &Path, prefix: &str) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let stem_prefix = format!("{prefix}_");
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with(&stem_prefix) && name_str.ends_with(".tmp") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn compute_overall_percent(
    stem_index: usize,
    total_stems: usize,
    pass_idx: usize,
    completed_frames: u64,
    total_frames: u64,
) -> f64 {
    if total_stems == 0 {
        return 100.0;
    }
    let frac = if total_frames == 0 {
        1.0
    } else {
        (completed_frames as f64 / total_frames as f64).clamp(0.0, 1.0)
    };
    let stem_progress = (pass_idx as f64 + frac) * 0.5;
    let overall = ((stem_index as f64) + stem_progress) / (total_stems as f64);
    (overall * 100.0).clamp(0.0, 100.0)
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}
