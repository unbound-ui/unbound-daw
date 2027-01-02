use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArenaSpecError {
    InvalidLayout {
        reason: String,
    },
    AlignmentNotPowerOfTwo {
        alignment_bytes: usize,
    },
    ArithmeticOverflow {
        context: String,
    },
    ArenaExhausted {
        capacity: usize,
    },
    InvalidSlotIndex {
        slot_index: usize,
        capacity: usize,
    },
    LayoutFingerprintMismatch {
        expected: u64,
        actual: u64,
    },
    StaleGenerationHandle {
        slot_index: usize,
        expected_generation: u64,
        actual_generation: u64,
    },
    SlotNotBorrowed {
        slot_index: usize,
    },
    SlotAccessConflict {
        slot_index: usize,
        reason: String,
    },
    GenerationOverflow {
        slot_index: usize,
    },
    SliceRangeOutOfBounds {
        channel_index: usize,
        start_frame: usize,
        frame_count: usize,
        frames_per_block: usize,
        channels_per_block: usize,
    },
    DuplicateBusRoute {
        route_id: String,
    },
    RouteValidationFailed {
        route_id: String,
        reason: String,
    },
    AliasingWriteHazard {
        slot_index: usize,
        channel_index: usize,
        route_a: String,
        route_b: String,
    },
}

impl fmt::Display for ArenaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLayout { reason } => write!(f, "音频缓冲池布局参数非法：{reason}"),
            Self::AlignmentNotPowerOfTwo { alignment_bytes } => {
                write!(
                    f,
                    "缓存行对齐字节数必须为 2 的幂且不少于 16，当前值：{alignment_bytes}"
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "音频缓冲池字节偏移计算溢出：{context}")
            }
            Self::ArenaExhausted { capacity } => {
                write!(f, "音频缓冲池空闲块已耗尽，总容量：{capacity}")
            }
            Self::InvalidSlotIndex {
                slot_index,
                capacity,
            } => {
                write!(f, "槽位索引越界：请求索引 {slot_index}，总容量 {capacity}")
            }
            Self::LayoutFingerprintMismatch { expected, actual } => {
                write!(
                    f,
                    "句柄与当前音频缓冲池布局指纹不匹配：预期 {expected}，实际 {actual}"
                )
            }
            Self::StaleGenerationHandle {
                slot_index,
                expected_generation,
                actual_generation,
            } => {
                write!(
                    f,
                    "检测到 ABA 悬挂句柄：槽位 {slot_index} 当前世代为 {actual_generation}，传入世代为 {expected_generation}"
                )
            }
            Self::SlotNotBorrowed { slot_index } => {
                write!(f, "槽位 {slot_index} 当前未处于借用状态，无法执行该操作")
            }
            Self::SlotAccessConflict { slot_index, reason } => {
                write!(f, "槽位 {slot_index} 访问权限冲突：{reason}")
            }
            Self::GenerationOverflow { slot_index } => {
                write!(f, "槽位 {slot_index} 世代号达到上限，禁止继续回绕复用")
            }
            Self::SliceRangeOutOfBounds {
                channel_index,
                start_frame,
                frame_count,
                frames_per_block,
                channels_per_block,
            } => {
                write!(
                    f,
                    "零拷贝切片范围越界：通道 {channel_index}/{channels_per_block}，帧区间 [{start_frame}, + {frame_count}) 超出块帧长 {frames_per_block}"
                )
            }
            Self::DuplicateBusRoute { route_id } => {
                write!(f, "混音总线零拷贝路由标识重复：{route_id}")
            }
            Self::RouteValidationFailed { route_id, reason } => {
                write!(f, "混音总线路由 {route_id} 校验失败：{reason}")
            }
            Self::AliasingWriteHazard {
                slot_index,
                channel_index,
                route_a,
                route_b,
            } => {
                write!(
                    f,
                    "检测到零拷贝写入别名冲突：槽位 {slot_index} 通道 {channel_index} 在路由 {route_a} 与 {route_b} 存在重叠可写区间"
                )
            }
        }
    }
}

impl std::error::Error for ArenaSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleFormat {
    F32,
    F64,
    I24Packed,
    I32,
}

impl SampleFormat {
    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::F32 => 4,
            Self::F64 => 8,
            Self::I24Packed => 3,
            Self::I32 => 4,
        }
    }

    fn discriminant_code(self) -> u64 {
        match self {
            Self::F32 => 1,
            Self::F64 => 2,
            Self::I24Packed => 3,
            Self::I32 => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioArenaLayout {
    pub block_count: usize,
    pub frames_per_block: usize,
    pub channels_per_block: usize,
    pub sample_format: SampleFormat,
    pub cache_line_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStridePlan {
    pub raw_channel_bytes: usize,
    pub aligned_channel_stride_bytes: usize,
    pub padding_bytes_per_channel: usize,
    pub padding_ratio_bps: u32,
    pub channel_offsets: Vec<usize>,
    pub aligned_block_bytes: usize,
    pub total_arena_bytes: usize,
}

fn align_up(value: usize, alignment: usize) -> Result<usize, ArenaSpecError> {
    if alignment < 16 || !alignment.is_power_of_two() {
        return Err(ArenaSpecError::AlignmentNotPowerOfTwo {
            alignment_bytes: alignment,
        });
    }
    let mask = alignment - 1;
    value
        .checked_add(mask)
        .map(|sum| sum & !mask)
        .ok_or_else(|| ArenaSpecError::ArithmeticOverflow {
            context: String::from("缓存行向上对齐计算"),
        })
}

fn fnv1a_step(hash: u64, value: u64) -> u64 {
    let mut state = hash;
    for byte in value.to_le_bytes() {
        state ^= u64::from(byte);
        state = state.wrapping_mul(0x0000_0100_0000_01B3);
    }
    state
}

impl AudioArenaLayout {
    pub fn validate(&self) -> Result<(), ArenaSpecError> {
        if self.block_count == 0 {
            return Err(ArenaSpecError::InvalidLayout {
                reason: String::from("预分配块数量必须大于 0"),
            });
        }
        if self.frames_per_block == 0 {
            return Err(ArenaSpecError::InvalidLayout {
                reason: String::from("单块帧数必须大于 0"),
            });
        }
        if self.channels_per_block == 0 {
            return Err(ArenaSpecError::InvalidLayout {
                reason: String::from("单块通道数必须大于 0"),
            });
        }
        if self.cache_line_bytes < 16 || !self.cache_line_bytes.is_power_of_two() {
            return Err(ArenaSpecError::AlignmentNotPowerOfTwo {
                alignment_bytes: self.cache_line_bytes,
            });
        }
        let _ = self.total_arena_bytes()?;
        Ok(())
    }

    pub fn raw_channel_bytes(&self) -> Result<usize, ArenaSpecError> {
        self.frames_per_block
            .checked_mul(self.sample_format.bytes_per_sample())
            .ok_or_else(|| ArenaSpecError::ArithmeticOverflow {
                context: String::from("单通道原始字节数计算"),
            })
    }

    pub fn aligned_channel_stride_bytes(&self) -> Result<usize, ArenaSpecError> {
        let raw = self.raw_channel_bytes()?;
        align_up(raw, self.cache_line_bytes)
    }

    pub fn aligned_block_bytes(&self) -> Result<usize, ArenaSpecError> {
        let stride = self.aligned_channel_stride_bytes()?;
        let unaligned_block = stride.checked_mul(self.channels_per_block).ok_or_else(|| {
            ArenaSpecError::ArithmeticOverflow {
                context: String::from("单块通道总字节数计算"),
            }
        })?;
        align_up(unaligned_block, self.cache_line_bytes)
    }

    pub fn total_arena_bytes(&self) -> Result<usize, ArenaSpecError> {
        let block_bytes = self.aligned_block_bytes()?;
        block_bytes.checked_mul(self.block_count).ok_or_else(|| {
            ArenaSpecError::ArithmeticOverflow {
                context: String::from("音频缓冲池总字节数计算"),
            }
        })
    }

    pub fn channel_stride_plan(&self) -> Result<ChannelStridePlan, ArenaSpecError> {
        self.validate()?;
        let raw_channel_bytes = self.raw_channel_bytes()?;
        let aligned_channel_stride_bytes = self.aligned_channel_stride_bytes()?;
        let padding_bytes_per_channel = aligned_channel_stride_bytes - raw_channel_bytes;
        let padding_ratio_bps = if aligned_channel_stride_bytes == 0 {
            0
        } else {
            let scaled = (padding_bytes_per_channel as u128) * 10_000;
            (scaled / (aligned_channel_stride_bytes as u128)) as u32
        };
        let mut channel_offsets = Vec::with_capacity(self.channels_per_block);
        for channel in 0..self.channels_per_block {
            let offset = channel
                .checked_mul(aligned_channel_stride_bytes)
                .ok_or_else(|| ArenaSpecError::ArithmeticOverflow {
                    context: String::from("通道步长偏移表生成"),
                })?;
            channel_offsets.push(offset);
        }
        let aligned_block_bytes = self.aligned_block_bytes()?;
        let total_arena_bytes = self.total_arena_bytes()?;
        Ok(ChannelStridePlan {
            raw_channel_bytes,
            aligned_channel_stride_bytes,
            padding_bytes_per_channel,
            padding_ratio_bps,
            channel_offsets,
            aligned_block_bytes,
            total_arena_bytes,
        })
    }

    pub fn slot_byte_offset(&self, slot_index: usize) -> Result<usize, ArenaSpecError> {
        if slot_index >= self.block_count {
            return Err(ArenaSpecError::InvalidSlotIndex {
                slot_index,
                capacity: self.block_count,
            });
        }
        let block_bytes = self.aligned_block_bytes()?;
        slot_index
            .checked_mul(block_bytes)
            .ok_or_else(|| ArenaSpecError::ArithmeticOverflow {
                context: String::from("槽位起始字节偏移计算"),
            })
    }

    pub fn channel_byte_offset(
        &self,
        slot_index: usize,
        channel_index: usize,
    ) -> Result<usize, ArenaSpecError> {
        if channel_index >= self.channels_per_block {
            return Err(ArenaSpecError::SliceRangeOutOfBounds {
                channel_index,
                start_frame: 0,
                frame_count: 0,
                frames_per_block: self.frames_per_block,
                channels_per_block: self.channels_per_block,
            });
        }
        let slot_offset = self.slot_byte_offset(slot_index)?;
        let stride = self.aligned_channel_stride_bytes()?;
        let channel_delta = channel_index.checked_mul(stride).ok_or_else(|| {
            ArenaSpecError::ArithmeticOverflow {
                context: String::from("通道相对偏移计算"),
            }
        })?;
        slot_offset
            .checked_add(channel_delta)
            .ok_or_else(|| ArenaSpecError::ArithmeticOverflow {
                context: String::from("槽位通道绝对偏移计算"),
            })
    }

    pub fn is_cache_line_aligned(&self, offset_bytes: usize) -> bool {
        self.cache_line_bytes >= 16
            && self.cache_line_bytes.is_power_of_two()
            && offset_bytes.is_multiple_of(self.cache_line_bytes)
    }

    pub fn layout_fingerprint(&self) -> u64 {
        let mut hash = 0xCBF2_9CE4_8422_2325_u64;
        hash = fnv1a_step(hash, self.block_count as u64);
        hash = fnv1a_step(hash, self.frames_per_block as u64);
        hash = fnv1a_step(hash, self.channels_per_block as u64);
        hash = fnv1a_step(hash, self.sample_format.discriminant_code());
        fnv1a_step(hash, self.cache_line_bytes as u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GenerationalHandle {
    pub slot_index: u32,
    pub generation: u64,
    pub layout_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotLifecycleState {
    Free,
    BorrowedExclusive {
        owner_tag: String,
        acquired_tick: u64,
    },
    BorrowedShared {
        reader_count: u32,
        readers: BTreeMap<String, u32>,
        acquired_tick: u64,
    },
    Quarantined {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotRecord {
    pub slot_index: usize,
    pub generation: u64,
    pub state: SlotLifecycleState,
    pub borrow_count: u64,
    pub stale_hit_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArenaMetrics {
    pub total_slots: usize,
    pub borrowed_slots: usize,
    pub free_slots: usize,
    pub quarantined_slots: usize,
    pub high_water_mark: usize,
    pub high_water_ratio_bps: u32,
    pub external_fragmentation_bps: u32,
    pub internal_padding_waste_bps: u32,
    pub largest_contiguous_free_run: usize,
    pub free_run_count: usize,
    pub total_borrows: u64,
    pub total_returns: u64,
    pub aba_detections: u64,
    pub rt_heap_allocations: u64,
}

#[derive(Debug, Clone)]
pub struct AudioArenaPool {
    layout: AudioArenaLayout,
    layout_fingerprint: u64,
    internal_padding_waste_bps: u32,
    slots: Vec<SlotRecord>,
    free_slots: BTreeSet<usize>,
    active_borrowed_count: usize,
    quarantined_count: usize,
    high_water_mark: usize,
    total_borrows: u64,
    total_returns: u64,
    aba_detections: u64,
    current_tick: u64,
    rt_heap_allocations: u64,
}

impl AudioArenaPool {
    pub fn new(layout: AudioArenaLayout) -> Result<Self, ArenaSpecError> {
        let plan = layout.channel_stride_plan()?;
        if layout.block_count > u32::MAX as usize {
            return Err(ArenaSpecError::InvalidLayout {
                reason: String::from("预分配块数量超出 32 位句柄索引范围"),
            });
        }
        let layout_fingerprint = layout.layout_fingerprint();
        let mut slots = Vec::with_capacity(layout.block_count);
        let mut free_slots = BTreeSet::new();
        for slot_index in 0..layout.block_count {
            slots.push(SlotRecord {
                slot_index,
                generation: 1,
                state: SlotLifecycleState::Free,
                borrow_count: 0,
                stale_hit_count: 0,
            });
            free_slots.insert(slot_index);
        }
        Ok(Self {
            layout,
            layout_fingerprint,
            internal_padding_waste_bps: plan.padding_ratio_bps,
            slots,
            free_slots,
            active_borrowed_count: 0,
            quarantined_count: 0,
            high_water_mark: 0,
            total_borrows: 0,
            total_returns: 0,
            aba_detections: 0,
            current_tick: 0,
            rt_heap_allocations: 0,
        })
    }

    pub fn layout(&self) -> &AudioArenaLayout {
        &self.layout
    }

    pub fn layout_fingerprint(&self) -> u64 {
        self.layout_fingerprint
    }

    pub fn rt_heap_allocations(&self) -> u64 {
        self.rt_heap_allocations
    }

    pub fn slot_record(&self, slot_index: usize) -> Result<&SlotRecord, ArenaSpecError> {
        self.slots
            .get(slot_index)
            .ok_or(ArenaSpecError::InvalidSlotIndex {
                slot_index,
                capacity: self.slots.len(),
            })
    }

    pub fn borrow_exclusive(
        &mut self,
        owner_tag: &str,
    ) -> Result<GenerationalHandle, ArenaSpecError> {
        if owner_tag.trim().is_empty() {
            return Err(ArenaSpecError::SlotAccessConflict {
                slot_index: 0,
                reason: String::from("独占借用所有者标识不能为空"),
            });
        }
        let capacity = self.slots.len();
        let slot_index = self
            .free_slots
            .pop_first()
            .ok_or(ArenaSpecError::ArenaExhausted { capacity })?;
        self.current_tick = self.current_tick.saturating_add(1);
        let tick = self.current_tick;
        let record = self
            .slots
            .get_mut(slot_index)
            .ok_or(ArenaSpecError::InvalidSlotIndex {
                slot_index,
                capacity,
            })?;
        record.state = SlotLifecycleState::BorrowedExclusive {
            owner_tag: owner_tag.to_string(),
            acquired_tick: tick,
        };
        record.borrow_count = record.borrow_count.saturating_add(1);
        let generation = record.generation;
        self.active_borrowed_count += 1;
        if self.active_borrowed_count > self.high_water_mark {
            self.high_water_mark = self.active_borrowed_count;
        }
        self.total_borrows = self.total_borrows.saturating_add(1);
        Ok(GenerationalHandle {
            slot_index: slot_index as u32,
            generation,
            layout_fingerprint: self.layout_fingerprint,
        })
    }

    pub fn borrow_shared(
        &mut self,
        reader_tag: &str,
    ) -> Result<GenerationalHandle, ArenaSpecError> {
        if reader_tag.trim().is_empty() {
            return Err(ArenaSpecError::SlotAccessConflict {
                slot_index: 0,
                reason: String::from("共享只读借用者标识不能为空"),
            });
        }
        let capacity = self.slots.len();
        let slot_index = self
            .free_slots
            .pop_first()
            .ok_or(ArenaSpecError::ArenaExhausted { capacity })?;
        self.current_tick = self.current_tick.saturating_add(1);
        let tick = self.current_tick;
        let mut readers = BTreeMap::new();
        readers.insert(reader_tag.to_string(), 1);
        let record = self
            .slots
            .get_mut(slot_index)
            .ok_or(ArenaSpecError::InvalidSlotIndex {
                slot_index,
                capacity,
            })?;
        record.state = SlotLifecycleState::BorrowedShared {
            reader_count: 1,
            readers,
            acquired_tick: tick,
        };
        record.borrow_count = record.borrow_count.saturating_add(1);
        let generation = record.generation;
        self.active_borrowed_count += 1;
        if self.active_borrowed_count > self.high_water_mark {
            self.high_water_mark = self.active_borrowed_count;
        }
        self.total_borrows = self.total_borrows.saturating_add(1);
        Ok(GenerationalHandle {
            slot_index: slot_index as u32,
            generation,
            layout_fingerprint: self.layout_fingerprint,
        })
    }

    pub fn add_shared_reader(
        &mut self,
        handle: GenerationalHandle,
        reader_tag: &str,
    ) -> Result<(), ArenaSpecError> {
        if reader_tag.trim().is_empty() {
            return Err(ArenaSpecError::SlotAccessConflict {
                slot_index: handle.slot_index as usize,
                reason: String::from("新增共享读取者标识不能为空"),
            });
        }
        let slot_index = self.verify_active_handle_index(handle)?;
        let capacity = self.slots.len();
        let record = self
            .slots
            .get_mut(slot_index)
            .ok_or(ArenaSpecError::InvalidSlotIndex {
                slot_index,
                capacity,
            })?;
        match &mut record.state {
            SlotLifecycleState::BorrowedShared {
                reader_count,
                readers,
                ..
            } => {
                *reader_count =
                    reader_count
                        .checked_add(1)
                        .ok_or(ArenaSpecError::SlotAccessConflict {
                            slot_index,
                            reason: String::from("共享读取引用计数溢出"),
                        })?;
                let entry = readers.entry(reader_tag.to_string()).or_insert(0);
                *entry = entry.saturating_add(1);
                Ok(())
            }
            SlotLifecycleState::BorrowedExclusive { .. } => {
                Err(ArenaSpecError::SlotAccessConflict {
                    slot_index,
                    reason: String::from("独占写入槽位禁止追加共享读取者"),
                })
            }
            SlotLifecycleState::Free | SlotLifecycleState::Quarantined { .. } => {
                Err(ArenaSpecError::SlotNotBorrowed { slot_index })
            }
        }
    }

    pub fn validate_handle(
        &mut self,
        handle: GenerationalHandle,
    ) -> Result<&SlotRecord, ArenaSpecError> {
        let slot_index = self.verify_active_handle_index(handle)?;
        self.slot_record(slot_index)
    }

    pub fn return_exclusive(&mut self, handle: GenerationalHandle) -> Result<(), ArenaSpecError> {
        let slot_index = self.verify_active_handle_index(handle)?;
        let capacity = self.slots.len();
        let record = self
            .slots
            .get_mut(slot_index)
            .ok_or(ArenaSpecError::InvalidSlotIndex {
                slot_index,
                capacity,
            })?;
        match &record.state {
            SlotLifecycleState::BorrowedExclusive { .. } => {
                let next_generation = record
                    .generation
                    .checked_add(1)
                    .ok_or(ArenaSpecError::GenerationOverflow { slot_index })?;
                record.generation = next_generation;
                record.state = SlotLifecycleState::Free;
                self.active_borrowed_count = self.active_borrowed_count.saturating_sub(1);
                self.total_returns = self.total_returns.saturating_add(1);
                self.free_slots.insert(slot_index);
                Ok(())
            }
            SlotLifecycleState::BorrowedShared { .. } => Err(ArenaSpecError::SlotAccessConflict {
                slot_index,
                reason: String::from("共享只读槽位不能通过独占归还接口释放"),
            }),
            SlotLifecycleState::Free | SlotLifecycleState::Quarantined { .. } => {
                Err(ArenaSpecError::SlotNotBorrowed { slot_index })
            }
        }
    }

    pub fn return_shared(
        &mut self,
        handle: GenerationalHandle,
        reader_tag: &str,
    ) -> Result<bool, ArenaSpecError> {
        let slot_index = self.verify_active_handle_index(handle)?;
        let capacity = self.slots.len();
        let record = self
            .slots
            .get_mut(slot_index)
            .ok_or(ArenaSpecError::InvalidSlotIndex {
                slot_index,
                capacity,
            })?;
        match &mut record.state {
            SlotLifecycleState::BorrowedShared {
                reader_count,
                readers,
                ..
            } => {
                let count = readers.get_mut(reader_tag).ok_or_else(|| {
                    ArenaSpecError::SlotAccessConflict {
                        slot_index,
                        reason: format!("共享读取者 {reader_tag} 未持有该槽位借用"),
                    }
                })?;
                if *count <= 1 {
                    readers.remove(reader_tag);
                } else {
                    *count -= 1;
                }
                *reader_count = reader_count.saturating_sub(1);
                if *reader_count == 0 {
                    let next_generation = record
                        .generation
                        .checked_add(1)
                        .ok_or(ArenaSpecError::GenerationOverflow { slot_index })?;
                    record.generation = next_generation;
                    record.state = SlotLifecycleState::Free;
                    self.active_borrowed_count = self.active_borrowed_count.saturating_sub(1);
                    self.total_returns = self.total_returns.saturating_add(1);
                    self.free_slots.insert(slot_index);
                    Ok(true)
                } else {
                    Ok(false)
                }
            }
            SlotLifecycleState::BorrowedExclusive { .. } => {
                Err(ArenaSpecError::SlotAccessConflict {
                    slot_index,
                    reason: String::from("独占写入槽位不能通过共享归还接口释放"),
                })
            }
            SlotLifecycleState::Free | SlotLifecycleState::Quarantined { .. } => {
                Err(ArenaSpecError::SlotNotBorrowed { slot_index })
            }
        }
    }

    pub fn quarantine_slot(
        &mut self,
        handle: GenerationalHandle,
        reason: &str,
    ) -> Result<(), ArenaSpecError> {
        if reason.trim().is_empty() {
            return Err(ArenaSpecError::SlotAccessConflict {
                slot_index: handle.slot_index as usize,
                reason: String::from("槽位隔离原因不能为空"),
            });
        }
        let slot_index = self.verify_active_handle_index(handle)?;
        let capacity = self.slots.len();
        let record = self
            .slots
            .get_mut(slot_index)
            .ok_or(ArenaSpecError::InvalidSlotIndex {
                slot_index,
                capacity,
            })?;
        let next_generation = record
            .generation
            .checked_add(1)
            .ok_or(ArenaSpecError::GenerationOverflow { slot_index })?;
        record.generation = next_generation;
        record.state = SlotLifecycleState::Quarantined {
            reason: reason.to_string(),
        };
        self.active_borrowed_count = self.active_borrowed_count.saturating_sub(1);
        self.quarantined_count += 1;
        Ok(())
    }

    pub fn reclaim_quarantined(&mut self, slot_index: usize) -> Result<u64, ArenaSpecError> {
        let capacity = self.slots.len();
        let record = self
            .slots
            .get_mut(slot_index)
            .ok_or(ArenaSpecError::InvalidSlotIndex {
                slot_index,
                capacity,
            })?;
        match &record.state {
            SlotLifecycleState::Quarantined { .. } => {
                let next_generation = record
                    .generation
                    .checked_add(1)
                    .ok_or(ArenaSpecError::GenerationOverflow { slot_index })?;
                record.generation = next_generation;
                record.state = SlotLifecycleState::Free;
                self.quarantined_count = self.quarantined_count.saturating_sub(1);
                self.free_slots.insert(slot_index);
                Ok(next_generation)
            }
            _ => Err(ArenaSpecError::SlotAccessConflict {
                slot_index,
                reason: String::from("仅已隔离槽位允许执行回收"),
            }),
        }
    }

    pub fn metrics(&self) -> ArenaMetrics {
        let total_slots = self.slots.len();
        let free_slots = self.free_slots.len();
        let (free_run_count, largest_contiguous_free_run) = self.compute_free_runs();
        let high_water_ratio_bps = if total_slots == 0 {
            0
        } else {
            ((self.high_water_mark as u128 * 10_000) / (total_slots as u128)) as u32
        };
        let external_fragmentation_bps = if free_slots == 0 {
            0
        } else {
            let contiguous_bps =
                ((largest_contiguous_free_run as u128 * 10_000) / (free_slots as u128)) as u32;
            10_000_u32.saturating_sub(contiguous_bps)
        };
        ArenaMetrics {
            total_slots,
            borrowed_slots: self.active_borrowed_count,
            free_slots,
            quarantined_slots: self.quarantined_count,
            high_water_mark: self.high_water_mark,
            high_water_ratio_bps,
            external_fragmentation_bps,
            internal_padding_waste_bps: self.internal_padding_waste_bps,
            largest_contiguous_free_run,
            free_run_count,
            total_borrows: self.total_borrows,
            total_returns: self.total_returns,
            aba_detections: self.aba_detections,
            rt_heap_allocations: self.rt_heap_allocations,
        }
    }

    fn compute_free_runs(&self) -> (usize, usize) {
        let mut run_count = 0_usize;
        let mut largest_run = 0_usize;
        let mut current_run = 0_usize;
        let mut previous_index: Option<usize> = None;
        for &slot_index in &self.free_slots {
            match previous_index {
                Some(prev) if prev + 1 == slot_index => {
                    current_run += 1;
                }
                _ => {
                    run_count += 1;
                    current_run = 1;
                }
            }
            if current_run > largest_run {
                largest_run = current_run;
            }
            previous_index = Some(slot_index);
        }
        (run_count, largest_run)
    }

    fn verify_active_handle_index(
        &mut self,
        handle: GenerationalHandle,
    ) -> Result<usize, ArenaSpecError> {
        if handle.layout_fingerprint != self.layout_fingerprint {
            return Err(ArenaSpecError::LayoutFingerprintMismatch {
                expected: self.layout_fingerprint,
                actual: handle.layout_fingerprint,
            });
        }
        let slot_index = handle.slot_index as usize;
        let capacity = self.slots.len();
        let record = self
            .slots
            .get_mut(slot_index)
            .ok_or(ArenaSpecError::InvalidSlotIndex {
                slot_index,
                capacity,
            })?;
        if record.generation != handle.generation {
            record.stale_hit_count = record.stale_hit_count.saturating_add(1);
            self.aba_detections = self.aba_detections.saturating_add(1);
            return Err(ArenaSpecError::StaleGenerationHandle {
                slot_index,
                expected_generation: handle.generation,
                actual_generation: record.generation,
            });
        }
        match record.state {
            SlotLifecycleState::BorrowedExclusive { .. }
            | SlotLifecycleState::BorrowedShared { .. } => Ok(slot_index),
            SlotLifecycleState::Free | SlotLifecycleState::Quarantined { .. } => {
                Err(ArenaSpecError::SlotNotBorrowed { slot_index })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZeroCopySliceView {
    pub handle: GenerationalHandle,
    pub channel_index: usize,
    pub start_frame: usize,
    pub frame_count: usize,
    pub byte_offset: usize,
    pub byte_len: usize,
    pub cache_line_aligned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixBusAccessMode {
    ReadOnly,
    InPlaceAccumulate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixBusRoute {
    pub route_id: String,
    pub source_track_id: String,
    pub target_bus_id: String,
    pub slice: ZeroCopySliceView,
    pub access_mode: MixBusAccessMode,
    pub gain_db_milli: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteAuditReport {
    pub verified_route_count: usize,
    pub zero_copy_bytes_routed: usize,
    pub bus_fan_in_counts: BTreeMap<String, usize>,
    pub slot_read_sharing_counts: BTreeMap<usize, usize>,
    pub all_slices_cache_aligned: bool,
    pub distinct_slot_count: usize,
}

pub struct MixBusRoutingValidator;

impl MixBusRoutingValidator {
    pub fn create_slice_view(
        pool: &mut AudioArenaPool,
        handle: GenerationalHandle,
        channel_index: usize,
        start_frame: usize,
        frame_count: usize,
    ) -> Result<ZeroCopySliceView, ArenaSpecError> {
        let _ = pool.validate_handle(handle)?;
        let layout = pool.layout();
        let end_frame = start_frame.checked_add(frame_count).ok_or_else(|| {
            ArenaSpecError::ArithmeticOverflow {
                context: String::from("零拷贝切片结束帧计算"),
            }
        })?;
        if channel_index >= layout.channels_per_block
            || frame_count == 0
            || end_frame > layout.frames_per_block
        {
            return Err(ArenaSpecError::SliceRangeOutOfBounds {
                channel_index,
                start_frame,
                frame_count,
                frames_per_block: layout.frames_per_block,
                channels_per_block: layout.channels_per_block,
            });
        }
        let channel_base = layout.channel_byte_offset(handle.slot_index as usize, channel_index)?;
        let bytes_per_sample = layout.sample_format.bytes_per_sample();
        let frame_byte_delta = start_frame.checked_mul(bytes_per_sample).ok_or_else(|| {
            ArenaSpecError::ArithmeticOverflow {
                context: String::from("切片起始帧字节偏移计算"),
            }
        })?;
        let byte_offset = channel_base.checked_add(frame_byte_delta).ok_or_else(|| {
            ArenaSpecError::ArithmeticOverflow {
                context: String::from("切片绝对字节偏移计算"),
            }
        })?;
        let byte_len = frame_count.checked_mul(bytes_per_sample).ok_or_else(|| {
            ArenaSpecError::ArithmeticOverflow {
                context: String::from("切片字节长度计算"),
            }
        })?;
        let cache_line_aligned = layout.is_cache_line_aligned(byte_offset);
        Ok(ZeroCopySliceView {
            handle,
            channel_index,
            start_frame,
            frame_count,
            byte_offset,
            byte_len,
            cache_line_aligned,
        })
    }

    pub fn validate_routing_table(
        pool: &mut AudioArenaPool,
        routes: &[MixBusRoute],
    ) -> Result<RouteAuditReport, ArenaSpecError> {
        let mut seen_route_ids = BTreeSet::new();
        let mut bus_fan_in_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut slot_read_sharing_counts: BTreeMap<usize, usize> = BTreeMap::new();
        let mut distinct_slots = BTreeSet::new();
        let mut active_ranges: BTreeMap<
            (usize, usize),
            Vec<(usize, usize, MixBusAccessMode, String)>,
        > = BTreeMap::new();
        let mut zero_copy_bytes_routed = 0_usize;
        let mut all_slices_cache_aligned = true;

        for route in routes {
            if route.route_id.trim().is_empty() {
                return Err(ArenaSpecError::RouteValidationFailed {
                    route_id: String::from("<空路由标识>"),
                    reason: String::from("路由标识不能为空"),
                });
            }
            if !seen_route_ids.insert(route.route_id.clone()) {
                return Err(ArenaSpecError::DuplicateBusRoute {
                    route_id: route.route_id.clone(),
                });
            }
            if route.source_track_id.trim().is_empty() || route.target_bus_id.trim().is_empty() {
                return Err(ArenaSpecError::RouteValidationFailed {
                    route_id: route.route_id.clone(),
                    reason: String::from("源音轨标识与目标混音总线标识均不能为空"),
                });
            }

            let expected_view = Self::create_slice_view(
                pool,
                route.slice.handle,
                route.slice.channel_index,
                route.slice.start_frame,
                route.slice.frame_count,
            )?;
            if expected_view != route.slice {
                return Err(ArenaSpecError::RouteValidationFailed {
                    route_id: route.route_id.clone(),
                    reason: String::from("切片字节偏移、长度或对齐属性与缓冲池布局不一致"),
                });
            }

            let slot_index = route.slice.handle.slot_index as usize;
            let record = pool.slot_record(slot_index)?;
            match (&record.state, route.access_mode) {
                (
                    SlotLifecycleState::BorrowedShared { .. },
                    MixBusAccessMode::InPlaceAccumulate,
                ) => {
                    return Err(ArenaSpecError::SlotAccessConflict {
                        slot_index,
                        reason: format!(
                            "路由 {} 请求原地累加写入，但槽位当前为共享只读状态",
                            route.route_id
                        ),
                    });
                }
                (SlotLifecycleState::BorrowedExclusive { .. }, _)
                | (SlotLifecycleState::BorrowedShared { .. }, MixBusAccessMode::ReadOnly) => {}
                (SlotLifecycleState::Free | SlotLifecycleState::Quarantined { .. }, _) => {
                    return Err(ArenaSpecError::SlotNotBorrowed { slot_index });
                }
            }

            let start = route.slice.start_frame;
            let end = start + route.slice.frame_count;
            let key = (slot_index, route.slice.channel_index);
            let existing = active_ranges.entry(key).or_default();
            for (other_start, other_end, other_mode, other_route_id) in existing.iter() {
                let overlaps = start < *other_end && *other_start < end;
                let has_writer = matches!(route.access_mode, MixBusAccessMode::InPlaceAccumulate)
                    || matches!(other_mode, MixBusAccessMode::InPlaceAccumulate);
                if overlaps && has_writer {
                    return Err(ArenaSpecError::AliasingWriteHazard {
                        slot_index,
                        channel_index: route.slice.channel_index,
                        route_a: other_route_id.clone(),
                        route_b: route.route_id.clone(),
                    });
                }
            }
            existing.push((start, end, route.access_mode, route.route_id.clone()));

            *bus_fan_in_counts
                .entry(route.target_bus_id.clone())
                .or_insert(0) += 1;
            if matches!(route.access_mode, MixBusAccessMode::ReadOnly) {
                *slot_read_sharing_counts.entry(slot_index).or_insert(0) += 1;
            }
            distinct_slots.insert(slot_index);
            zero_copy_bytes_routed = zero_copy_bytes_routed
                .checked_add(route.slice.byte_len)
                .ok_or_else(|| ArenaSpecError::ArithmeticOverflow {
                    context: String::from("零拷贝路由总字节数统计"),
                })?;
            if !route.slice.cache_line_aligned {
                all_slices_cache_aligned = false;
            }
        }

        Ok(RouteAuditReport {
            verified_route_count: routes.len(),
            zero_copy_bytes_routed,
            bus_fan_in_counts,
            slot_read_sharing_counts,
            all_slices_cache_aligned,
            distinct_slot_count: distinct_slots.len(),
        })
    }
}
