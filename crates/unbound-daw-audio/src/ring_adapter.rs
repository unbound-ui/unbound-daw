use unbound_daw_dsp::{BLOCK_FRAMES, BlockOutput};

use crate::bridge::AudioRenderProcessor;

#[derive(Debug, Clone)]
pub struct VariableBlockAdapter {
    block: BlockOutput,
    cursor: usize,
}

impl VariableBlockAdapter {
    pub const fn new() -> Self {
        Self {
            block: BlockOutput::zeroed(),
            cursor: BLOCK_FRAMES,
        }
    }

    pub fn fill_interleaved(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [f32],
        channels: usize,
    ) {
        if channels == 0 {
            return;
        }
        let frames = output.len() / channels;
        for frame_idx in 0..frames {
            if self.cursor >= BLOCK_FRAMES {
                processor.process_block(&mut self.block);
                self.cursor = 0;
            }
            let l = self.block.left[self.cursor];
            let r = self.block.right[self.cursor];
            self.cursor += 1;

            let base = frame_idx * channels;
            if channels == 1 {
                output[base] = 0.5 * (l + r);
            } else {
                output[base] = l;
                output[base + 1] = r;
                for extra in 2..channels {
                    output[base + extra] = 0.0;
                }
            }
        }
    }

    pub fn fill_interleaved_stereo(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [f32],
    ) {
        self.fill_interleaved(processor, output, 2);
    }
}

impl Default for VariableBlockAdapter {
    fn default() -> Self {
        Self::new()
    }
}
