use serde::{Deserialize, Serialize};

use super::delay_line_f64::StereoDelayLineF64;
use super::topology::{PdcEdgeId, SolvedPdcPlan};
use super::{PdcGraphError, StereoSlice, StereoSliceMut};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidechainAlignSpec {
    pub main_path_latency_samples: usize,
    pub key_path_latency_samples: usize,
    pub max_delay_samples: usize,
    pub max_block_size: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidechainAlignPlan {
    pub aligned_latency_samples: usize,
    pub main_compensation_samples: usize,
    pub key_compensation_samples: usize,
}

impl SidechainAlignPlan {
    pub fn compute(
        main_path_latency_samples: usize,
        key_path_latency_samples: usize,
        max_delay_samples: usize,
    ) -> Result<Self, PdcGraphError> {
        let aligned_latency_samples = main_path_latency_samples.max(key_path_latency_samples);
        let main_compensation_samples = aligned_latency_samples - main_path_latency_samples;
        let key_compensation_samples = aligned_latency_samples - key_path_latency_samples;
        if main_compensation_samples > max_delay_samples {
            return Err(PdcGraphError::DelayExceedsCapacity {
                requested: main_compensation_samples,
                max_delay_samples,
            });
        }
        if key_compensation_samples > max_delay_samples {
            return Err(PdcGraphError::DelayExceedsCapacity {
                requested: key_compensation_samples,
                max_delay_samples,
            });
        }
        Ok(Self {
            aligned_latency_samples,
            main_compensation_samples,
            key_compensation_samples,
        })
    }
}

#[derive(Debug, Clone)]
pub struct SidechainAlignBridge {
    plan: SidechainAlignPlan,
    main_delay: StereoDelayLineF64,
    key_delay: StereoDelayLineF64,
}

impl SidechainAlignBridge {
    pub fn new(spec: SidechainAlignSpec) -> Result<Self, PdcGraphError> {
        let plan = SidechainAlignPlan::compute(
            spec.main_path_latency_samples,
            spec.key_path_latency_samples,
            spec.max_delay_samples,
        )?;
        let main_delay = StereoDelayLineF64::new(
            spec.max_delay_samples,
            spec.max_block_size,
            plan.main_compensation_samples,
        )?;
        let key_delay = StereoDelayLineF64::new(
            spec.max_delay_samples,
            spec.max_block_size,
            plan.key_compensation_samples,
        )?;
        Ok(Self {
            plan,
            main_delay,
            key_delay,
        })
    }

    pub fn from_solved_plan(
        solved: &SolvedPdcPlan,
        main_edge_id: PdcEdgeId,
        key_edge_id: PdcEdgeId,
        max_delay_samples: usize,
        max_block_size: usize,
    ) -> Result<Self, PdcGraphError> {
        let main_edge =
            solved
                .edge_compensation(main_edge_id)
                .ok_or(PdcGraphError::UnknownEdgeId {
                    edge_id: main_edge_id,
                })?;
        let key_edge =
            solved
                .edge_compensation(key_edge_id)
                .ok_or(PdcGraphError::UnknownEdgeId {
                    edge_id: key_edge_id,
                })?;
        Self::new(SidechainAlignSpec {
            main_path_latency_samples: main_edge.source_latency_samples,
            key_path_latency_samples: key_edge.source_latency_samples,
            max_delay_samples,
            max_block_size,
        })
    }

    pub const fn plan(&self) -> SidechainAlignPlan {
        self.plan
    }

    pub fn update_latencies(
        &mut self,
        main_path_latency_samples: usize,
        key_path_latency_samples: usize,
    ) -> Result<SidechainAlignPlan, PdcGraphError> {
        let plan = SidechainAlignPlan::compute(
            main_path_latency_samples,
            key_path_latency_samples,
            self.main_delay.max_delay_samples(),
        )?;
        self.main_delay
            .set_delay_samples(plan.main_compensation_samples)?;
        self.key_delay
            .set_delay_samples(plan.key_compensation_samples)?;
        self.plan = plan;
        Ok(plan)
    }

    pub fn reset(&mut self) {
        self.main_delay.reset();
        self.key_delay.reset();
    }

    pub fn align_block(
        &mut self,
        main_in: StereoSlice<'_>,
        key_in: StereoSlice<'_>,
        main_out: StereoSliceMut<'_>,
        key_out: StereoSliceMut<'_>,
    ) -> Result<(), PdcGraphError> {
        let frames = main_in.left.len();
        if key_in.left.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: key_in.left.len(),
            });
        }
        self.main_delay.process_block(main_in, main_out)?;
        self.key_delay.process_block(key_in, key_out)?;
        Ok(())
    }

    pub fn align_in_place(
        &mut self,
        main_buf: StereoSliceMut<'_>,
        key_buf: StereoSliceMut<'_>,
    ) -> Result<(), PdcGraphError> {
        let frames = main_buf.left.len();
        if key_buf.left.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: key_buf.left.len(),
            });
        }
        self.main_delay.process_in_place(main_buf)?;
        self.key_delay.process_in_place(key_buf)?;
        Ok(())
    }
}
