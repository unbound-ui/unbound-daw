use std::f64::consts::{FRAC_PI_2, PI};

use super::error::LoopSeamDspError;
use super::{MIN_LOOP_LENGTH_FRAMES, sanitize_f32};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    EqualPower,
    Linear,
    Cosine,
}

#[inline]
pub fn evaluate_loop_crossfade_gains(curve: CrossfadeCurve, u: f64) -> (f64, f64) {
    let t = if u.is_finite() {
        u.clamp(0.0, 1.0)
    } else {
        0.0
    };
    match curve {
        CrossfadeCurve::EqualPower => {
            let angle = FRAC_PI_2 * t;
            (angle.cos(), angle.sin())
        }
        CrossfadeCurve::Linear => (1.0 - t, t),
        CrossfadeCurve::Cosine => {
            let g_in = 0.5 * (1.0 - (PI * t).cos());
            let g_out = 1.0 - g_in;
            (g_out, g_in)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqualPowerLoopReader {
    loop_start: usize,
    loop_end: usize,
    crossfade_frames: usize,
    curve: CrossfadeCurve,
    cursor_frame: usize,
}

impl EqualPowerLoopReader {
    pub fn new(
        loop_start: usize,
        loop_end: usize,
        crossfade_frames: usize,
    ) -> Result<Self, LoopSeamDspError> {
        Self::with_curve(
            loop_start,
            loop_end,
            crossfade_frames,
            CrossfadeCurve::EqualPower,
        )
    }

    pub fn with_curve(
        loop_start: usize,
        loop_end: usize,
        crossfade_frames: usize,
        curve: CrossfadeCurve,
    ) -> Result<Self, LoopSeamDspError> {
        if loop_start >= loop_end || loop_end - loop_start < MIN_LOOP_LENGTH_FRAMES {
            return Err(LoopSeamDspError::InvalidLoopBounds {
                loop_start,
                loop_end,
                buffer_len: loop_end,
            });
        }
        let max_crossfade = (loop_end - loop_start) / 2;
        if crossfade_frames > max_crossfade {
            return Err(LoopSeamDspError::InvalidCrossfadeLength {
                crossfade_frames,
                max_allowed: max_crossfade,
            });
        }
        Ok(Self {
            loop_start,
            loop_end,
            crossfade_frames,
            curve,
            cursor_frame: 0,
        })
    }

    pub fn reset(&mut self, start_frame: usize) {
        if start_frame < self.loop_end {
            self.cursor_frame = start_frame;
        } else {
            let loop_len = self.loop_end - self.loop_start;
            self.cursor_frame = self.loop_start + ((start_frame - self.loop_start) % loop_len);
        }
    }

    pub const fn loop_start(&self) -> usize {
        self.loop_start
    }

    pub const fn loop_end(&self) -> usize {
        self.loop_end
    }

    pub const fn crossfade_frames(&self) -> usize {
        self.crossfade_frames
    }

    pub const fn curve(&self) -> CrossfadeCurve {
        self.curve
    }

    pub fn set_curve(&mut self, curve: CrossfadeCurve) {
        self.curve = curve;
    }

    pub const fn cursor_frame(&self) -> usize {
        self.cursor_frame
    }

    #[inline]
    fn sample_at_cursor(&self, src: &[f32], cursor: usize) -> f32 {
        let fade_start = self.loop_end - self.crossfade_frames;
        if self.crossfade_frames == 0 || cursor < fade_start {
            return sanitize_f32(src[cursor]);
        }
        let k = cursor - fade_start;
        let u = (k as f64 + 0.5) / (self.crossfade_frames as f64);
        let (g_out, g_in) = evaluate_loop_crossfade_gains(self.curve, u);
        let tail = sanitize_f32(src[cursor]) as f64;
        let head = if self.loop_start + k >= self.crossfade_frames {
            let head_idx = self.loop_start + k - self.crossfade_frames;
            sanitize_f32(src[head_idx]) as f64
        } else {
            0.0
        };
        sanitize_f32((g_out * tail + g_in * head) as f32)
    }

    #[inline]
    fn advance_cursor(&mut self) {
        self.cursor_frame += 1;
        if self.cursor_frame >= self.loop_end {
            self.cursor_frame = self.loop_start;
        }
    }

    pub fn process_block(&mut self, src: &[f32], out: &mut [f32]) -> Result<(), LoopSeamDspError> {
        if src.is_empty() {
            return Err(LoopSeamDspError::EmptyBuffer);
        }
        if src.len() < self.loop_end {
            return Err(LoopSeamDspError::InvalidLoopBounds {
                loop_start: self.loop_start,
                loop_end: self.loop_end,
                buffer_len: src.len(),
            });
        }
        for dst in out.iter_mut() {
            *dst = self.sample_at_cursor(src, self.cursor_frame);
            self.advance_cursor();
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        src_left: &[f32],
        src_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), LoopSeamDspError> {
        if src_left.len() != src_right.len() {
            return Err(LoopSeamDspError::StereoLengthMismatch {
                left_len: src_left.len(),
                right_len: src_right.len(),
            });
        }
        if out_left.len() != out_right.len() {
            return Err(LoopSeamDspError::StereoLengthMismatch {
                left_len: out_left.len(),
                right_len: out_right.len(),
            });
        }
        if src_left.is_empty() {
            return Err(LoopSeamDspError::EmptyBuffer);
        }
        if src_left.len() < self.loop_end {
            return Err(LoopSeamDspError::InvalidLoopBounds {
                loop_start: self.loop_start,
                loop_end: self.loop_end,
                buffer_len: src_left.len(),
            });
        }
        for (dst_l, dst_r) in out_left.iter_mut().zip(out_right.iter_mut()) {
            let cur = self.cursor_frame;
            *dst_l = self.sample_at_cursor(src_left, cur);
            *dst_r = self.sample_at_cursor(src_right, cur);
            self.advance_cursor();
        }
        Ok(())
    }

    pub fn render_offline(
        &mut self,
        src: &[f32],
        total_frames: usize,
        out: &mut [f32],
    ) -> Result<(), LoopSeamDspError> {
        if out.len() < total_frames {
            return Err(LoopSeamDspError::OutputBufferTooSmall {
                actual: out.len(),
                required: total_frames,
            });
        }
        self.process_block(src, &mut out[..total_frames])
    }

    pub fn render_offline_stereo(
        &mut self,
        src_left: &[f32],
        src_right: &[f32],
        total_frames: usize,
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), LoopSeamDspError> {
        if out_left.len() < total_frames {
            return Err(LoopSeamDspError::OutputBufferTooSmall {
                actual: out_left.len(),
                required: total_frames,
            });
        }
        if out_right.len() < total_frames {
            return Err(LoopSeamDspError::OutputBufferTooSmall {
                actual: out_right.len(),
                required: total_frames,
            });
        }
        self.process_block_stereo(
            src_left,
            src_right,
            &mut out_left[..total_frames],
            &mut out_right[..total_frames],
        )
    }
}

pub fn bake_loop_region(
    src: &[f32],
    loop_start: usize,
    loop_end: usize,
    crossfade_frames: usize,
    curve: CrossfadeCurve,
    out: &mut [f32],
) -> Result<(), LoopSeamDspError> {
    let mut reader =
        EqualPowerLoopReader::with_curve(loop_start, loop_end, crossfade_frames, curve)?;
    let loop_len = loop_end - loop_start;
    reader.reset(loop_start);
    reader.render_offline(src, loop_len, out)
}
