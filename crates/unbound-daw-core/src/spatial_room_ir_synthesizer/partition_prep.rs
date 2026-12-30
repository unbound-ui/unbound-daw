use std::f64::consts::PI;

use super::{SpatialIrSynthError, SynthesizedIrBuffer, UniformIrPartitionSet};

pub(crate) fn radix2_fft_in_place(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    if n <= 1 || im.len() != n || !n.is_power_of_two() {
        return;
    }

    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle_step = -2.0 * PI / (len as f64);
        let w_len_re = angle_step.cos();
        let w_len_im = angle_step.sin();
        let mut start = 0usize;
        while start < n {
            let mut w_re = 1.0_f64;
            let mut w_im = 0.0_f64;
            for k in 0..half {
                let u_idx = start + k;
                let v_idx = u_idx + half;
                let u_re = re[u_idx];
                let u_im = im[u_idx];
                let v_re = re[v_idx] * w_re - im[v_idx] * w_im;
                let v_im = re[v_idx] * w_im + im[v_idx] * w_re;
                re[u_idx] = u_re + v_re;
                im[u_idx] = u_im + v_im;
                re[v_idx] = u_re - v_re;
                im[v_idx] = u_im - v_im;
                let next_w_re = w_re * w_len_re - w_im * w_len_im;
                let next_w_im = w_re * w_len_im + w_im * w_len_re;
                w_re = next_w_re;
                w_im = next_w_im;
            }
            start += len;
        }
        len <<= 1;
    }
}

pub fn prepare_uniform_partitions(
    ir: &SynthesizedIrBuffer,
    block_size: usize,
) -> Result<UniformIrPartitionSet, SpatialIrSynthError> {
    if !(8_000..=384_000).contains(&ir.sample_rate) {
        return Err(SpatialIrSynthError::InvalidSampleRate(ir.sample_rate));
    }
    if ir.frame_count == 0 || ir.left.len() != ir.frame_count || ir.right.len() != ir.frame_count {
        return Err(SpatialIrSynthError::InvalidIrBuffer(
            "mismatched or empty stereo channel buffers",
        ));
    }
    if !(16..=8192).contains(&block_size) || !block_size.is_power_of_two() {
        return Err(SpatialIrSynthError::InvalidBlockSize(block_size));
    }

    let fft_size = block_size * 2;
    let half_bins = fft_size / 2 + 1;
    let partition_count = ir.frame_count.div_ceil(block_size).max(1);
    let total_bins = partition_count * half_bins;

    let mut bins_l_re = Vec::with_capacity(total_bins);
    let mut bins_l_im = Vec::with_capacity(total_bins);
    let mut bins_r_re = Vec::with_capacity(total_bins);
    let mut bins_r_im = Vec::with_capacity(total_bins);

    let mut re_buf = vec![0.0_f64; fft_size];
    let mut im_buf = vec![0.0_f64; fft_size];

    for p in 0..partition_count {
        let start = p * block_size;
        let end = (start + block_size).min(ir.frame_count);

        re_buf.fill(0.0);
        im_buf.fill(0.0);
        for (i, &sample) in ir.left[start..end].iter().enumerate() {
            re_buf[i] = if sample.is_finite() {
                f64::from(sample)
            } else {
                0.0
            };
        }
        radix2_fft_in_place(&mut re_buf, &mut im_buf);
        for k in 0..half_bins {
            let re = re_buf[k] as f32;
            let im = im_buf[k] as f32;
            bins_l_re.push(if re.is_finite() { re } else { 0.0 });
            bins_l_im.push(if im.is_finite() { im } else { 0.0 });
        }

        re_buf.fill(0.0);
        im_buf.fill(0.0);
        for (i, &sample) in ir.right[start..end].iter().enumerate() {
            re_buf[i] = if sample.is_finite() {
                f64::from(sample)
            } else {
                0.0
            };
        }
        radix2_fft_in_place(&mut re_buf, &mut im_buf);
        for k in 0..half_bins {
            let re = re_buf[k] as f32;
            let im = im_buf[k] as f32;
            bins_r_re.push(if re.is_finite() { re } else { 0.0 });
            bins_r_im.push(if im.is_finite() { im } else { 0.0 });
        }
    }

    Ok(UniformIrPartitionSet {
        sample_rate: ir.sample_rate,
        block_size,
        fft_size,
        partition_count,
        bins_l_re,
        bins_l_im,
        bins_r_re,
        bins_r_im,
    })
}
