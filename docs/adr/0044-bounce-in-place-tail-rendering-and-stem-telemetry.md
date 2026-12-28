# 0044：原地并轨尾音确定性渲染、无锁冻结缓冲切换、分轨声学遥测与 Core 测试治理

**Status**: accepted

我们决定在 Epoch 8 Track A（Milestone `#22` `E8-track-a-freeze-bounce-core`，Spec Issue `#158`，基线 `main` @ `d57fdd8c06eb64400a5ae4fe97dfb62a04d107a0`）中，冻结原地并轨（Bounce-in-Place）尾音截断确定性渲染算法、实时无锁冻结缓冲区预加载与切换机制、单轨分轨声学与 CPU 负载遥测（`StemTelemetryReport`），以及 `crates/unbound-daw-core/tests/integration/e7_wave0_contracts.rs`（592 LOC）按域拆分治理方案。本文档与 `ADR-0043` 共同构成 Wave 0 共享契约冻结基线。

## 1. 原地并轨（Bounce-in-Place）契约与 `Eq` 兼容性

### 1.1 Wave 0 冻结契约（`crates/unbound-daw-core/src/freeze.rs`）

```rust
use serde::{Deserialize, Serialize};

use crate::id::TrackId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BounceTargetMode {
    ReplaceClipsInPlace,
    NewAudioTrackMuteSource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BounceInPlaceOptions {
    pub track_id: TrackId,
    pub range_ticks: Option<(u64, u64)>,
    pub tail_seconds: f32,
    pub target_mode: BounceTargetMode,
    pub normalize_peak_dbfs: Option<f32>,
}
```

### 1.2 `Command: Eq` 兼容性与参数合法性校验

`crates/unbound-daw-core/src/bus/command.rs` 中的 `Command` 派生了 `PartialEq, Eq`，而 `BounceInPlaceOptions` 含有浮点字段 `tail_seconds: f32` 与 `normalize_peak_dbfs: Option<f32>`。为保持现有 `Command` 派生 100% 兼容且避免 `-0.0` 比较歧义：

- Wave 0 为 `BounceInPlaceOptions` 手动实现 `PartialEq` 与 `Eq`：通过辅助函数 `canonical_f32_bits(v: f32) -> u32` 将 `-0.0_f32` 归一化为 `0.0_f32` 后按 `f32::to_bits()` 比较。
- Wave 1A（`core/src/freeze_ops.rs`）强制校验：`tail_seconds` 必须有限且位于 `0.0..=30.0`；若指定 `range_ticks = Some((start, end))` 则必须满足 `start < end`；若指定 `normalize_peak_dbfs = Some(db)` 则必须有限且位于 `-60.0..=0.0`。

### 1.3 两种并轨目标模式语义

- **`ReplaceClipsInPlace`**：在同一轨道上用新渲染的 `rendered_clip` 替换所选区间（或全轨）原有 MIDI/音频片段，并按需要旁路/清空已烘焙的推子前合成器与 Insert FX 节点（由单事务原子完成，支持一键 `Undo` 完整恢复原片段与 Patch）。若源轨道已冻结，触发 `CoreError::TrackFrozenWriteProtected`。
- **`NewAudioTrackMuteSource`**：保留源轨道的原始 MIDI/Patch/音频片段并将其置为 `mute = true`，新建 `created_track`（仅承载 `rendered_clip` 与干净直通 Patch）置于工程中，返回 `BusEvent::TrackBouncedInPlace { source_track_id, target_track_id, clip_id, sha256_hex }`。

## 2. 尾音截断确定性渲染管线（`crates/unbound-daw-dsp/src/freeze.rs`）

### 2.1 Pre-Fader 单轨隔离渲染与误差预算

1. **渲染截点**：轨道冻结与原地并轨均在**推子前（Pre-Fader）**截取——包含该轨道的 MIDI 合成器、音轨音频片段（含时间伸缩与淡入淡出）以及轨道级 Insert FX 链，**不包含**推子后 `gain_db`、`pan`、`mute`、`solo`、`sends` 及下游 Bus/Master FX。
2. **误差预算**：离线冻结缓冲直通输出与未冻结轨道实时/离线回调输出逐帧对比，满足 `max_abs_diff <= 1e-6`。
3. **字节级确定性**：
   - 使用固定处理块大小（`FREEZE_RENDER_BLOCK_FRAMES = 256`）按时间轴单调推进。
   - 确定性合成器/效果器内部任何伪随机状态仅依赖固定确定性种子，不读取系统时钟或线程 ID。
   - 输出标准 32-bit IEEE 754 浮点立体声 WAV（零可变时间戳或元数据 chunk），确保同项目同参数重复冻结或并轨生成的 WAV 字节流 SHA-256 100% 相同。

### 2.2 尾音探测与静音截断策略

在有效内容结束帧 `content_end_frame`（由 `range_ticks` 结束位置或轨道最晚 MIDI/AudioClip 结束位置经 `TempoMap` 换算得出）之后：

1. 计算最大尾音上限 `max_tail_frames = (tail_seconds as f64 * sample_rate as f64).ceil() as u64`。
2. 持续渲染零输入（无新 MIDI Note-On）激励下的效果器残响（Reverb / Delay / Release 包络），以连续静音检测窗口 `SILENCE_WINDOW_FRAMES = 2048` 滑动检测左右声道峰值是否持续 `<= 1e-5`（约 `-100 dBFS`）。
3. 若在 `max_tail_frames` 内触发连续静音，则在静音窗口起点截断并施加 `64` 帧线性淡出；若达到 `max_tail_frames` 仍未衰减至阈值，则在 `max_tail_frames` 处施加 `64` 帧线性淡出硬截断，确保不会出现无限长尾音或爆音。
4. 将最终实际保留的尾音长度写入 `FreezeAssetMeta.tail_frames`（满足 `frame_count = content_frames + tail_frames`）。
5. **可选峰值归一化**：仅 `BounceInPlaceOptions.normalize_peak_dbfs = Some(target_db)` 生效（冻结路径禁止归一化以保证 `<= 1e-6` 等价性）。当全局峰值 `peak_abs > 1e-9` 时，统一乘以线性增益 `10_f64.powf((target_db as f64 - linear_to_dbfs(peak_abs)) / 20.0)`。

## 3. 实时无锁冻结缓冲区预加载与切换

### 3.1 DSP 编译计划直通路径（`crates/unbound-daw-dsp/src/plan/`）

结合现有 `CompiledTrack`（`crates/unbound-daw-dsp/src/plan/runtime.rs`）与 `compile_track`（`crates/unbound-daw-dsp/src/plan/compiler.rs`）：

- 新增 `CompiledFrozenBuffer { asset_id: AudioAssetId, sha256_hex: String, left: Arc<[f32]>, right: Arc<[f32]>, frame_count: u64 }`。
- 当 `track.freeze_state` 为 `TrackFreezeState::Frozen(meta)` 时：
  - `compile_track` 从预加载资产映射绑定 `frozen_buffer: Some(CompiledFrozenBuffer)`，不实例化任何 MIDI 合成器与 Insert FX 节点（`nodes` 为空），也不调度轨道原始 `clips` / `audio_clips`。
  - `CompiledTrack::render_segment` 检测到 `frozen_buffer` 后，直接按绝对播放帧位置 `frame_pos` 切片拷贝左右声道到 `scratch_l/r[output_buffer_idx]`（超出 `frame_count` 部分填零），时间复杂度 $O(\text{frames})$，零分支预测抖动。
  - `RenderKernel` 照常执行该轨道的推子后 `gain_smoother`、`pan_l/r_smoother`、`audible`、`output_target`、`sends` 与电平表更新。

### 3.2 实时音频线程零锁/零分配缓存（`crates/unbound-daw-audio/src/freeze_cache.rs`）

复用 `AudioRenderProcessor`（`crates/unbound-daw-audio/src/bridge/processor.rs`）现有的 `rtrb` SPSC 通道（`plan_rx` / `retired_tx`）与 `PLAN_CROSSFADE_FRAMES = 64` 交叉淡化管线：

1. **控制线程预加载**：`FreezeBufferCache` 运行在非实时控制线程，按 `(AudioAssetId, sha256_hex)` 缓存已解码并完成 SHA-256 校验的 `PreloadedFreezeBuffer`（内部持有不可变 `Arc<[f32]>` 左右平面缓冲）。
2. **原子计划切换**：冻结或解冻事务提交后，控制线程利用 `FreezeBufferCache` 命中（零重复解码）构建新 `CompiledRenderPlan` 并通过无锁 `rtrb::Producer` 推送至音频线程。
3. **零分配与零音频线程 Drop**：音频回调线程仅通过 `plan_rx.pop()` 接管新计划并在 `64` 帧内线性交叉淡化，旧计划及其持有的 `Arc<[f32]>` 通过 `retired_tx.push()` 退回控制线程释放。全过程在音频线程上满足 `assert_no_alloc`（零锁、零堆分配、零文件 I/O、零 `Drop`）。

## 4. 单轨分轨声学与 CPU 负载遥测（`StemTelemetryReport`）

### 4.1 Wave 0 冻结契约（`crates/unbound-daw-core/src/freeze.rs`）

```rust
use serde::{Deserialize, Serialize};

use crate::id::TrackId;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StemTelemetryReport {
    pub track_id: TrackId,
    pub rms_dbfs: f32,
    pub lufs_integrated: f32,
    pub true_peak_dbtp: f32,
    pub active_dsp_nodes: u32,
    pub estimated_cpu_saving_ratio: f32,
    pub freeze_recommended: bool,
}
```

### 4.2 声学与负载计算规则（`crates/unbound-daw-dsp/src/telemetry/stem.rs`）

1. **声学指标复用**：直接复用 `crates/unbound-daw-dsp/src/telemetry/mod.rs` 中的 `analyze_stereo_slices_detailed`，将 `core.rms_dbfs`、`integrated_lufs`（ITU-R BS.1770-4）与 `true_peak_dbtp`（4× 过采样真峰值）转换为 `f32` 填入 `StemTelemetryReport`。
2. **`active_dsp_nodes`**：若轨道已冻结则为 `0`；未冻结时统计 `track.patch.nodes` 中未旁路（`!node.bypass`）的有效 DSP 节点数。
3. **`estimated_cpu_saving_ratio`**：
   - 为每类内置 DSP 节点分配确定性静态算力权重（例如多复音合成器/混响权重较高，简单增益/声像/单极滤波权重较低），记轨道活跃节点总权重为 $W_{\text{track}}$，固定单轨直通基准开销为 $W_{\text{base}} = 1.0$。
   - 已冻结轨道为 `0.0`；未冻结轨道按 $\text{clamp}\left(\frac{W_{\text{track}}}{W_{\text{track}} + W_{\text{base}}}, 0.0, 0.95\right)$ 计算，单调反映节点复杂度增加带来的冻结收益。
4. **`freeze_recommended`**：未冻结轨道满足 `active_dsp_nodes >= 3` 或 `estimated_cpu_saving_ratio >= 0.35` 时置 `true`，否则为 `false`（已冻结或空轨恒为 `false`）。

## 5. Core 测试高水位治理：`e7_wave0_contracts.rs` 按域拆分方案

### 5.1 现状诊断

`crates/unbound-daw-core/tests/integration/e7_wave0_contracts.rs` 当前为 `592` LOC，逼近全仓非 UI 文件 `600` LOC 高水位红线，且混杂了时间伸缩/速度/拍号、总线事务 Undo/Redo、编曲与母带提案三大测试域。

### 5.2 目录模块拆分设计（单文件 `< 450` LOC，零改动 `tests/integration/main.rs`）

将单文件转换为同名 Rust 目录模块 `crates/unbound-daw-core/tests/integration/e7_wave0_contracts/`（`tests/integration/main.rs` 中既有的 `mod e7_wave0_contracts;` 自动解析，严格遵守 Wave 1A 不修改 `tests/integration/main.rs` 的文件围栏）：

| 目标文件路径 | 预估行数 | 承载内容 |
| --- | --- | --- |
| `e7_wave0_contracts/mod.rs` | ~90 LOC | 声明 3 个子模块；沉淀共享夹具 `bpm`、`ts`、`ne`、`base_project`、`build_registry_and_patch`、`roundtrip`、`sample_audio_clip` |
| `e7_wave0_contracts/tempo_and_stretch.rs` | ~230 LOC | `stretch_mode_constants_and_beat_unit_denominators`、`tempo_write_ops_validation_diff_and_atomic_batch`、`time_signature_write_ops_bar_alignment_and_summary` |
| `e7_wave0_contracts/bus_transactions.rs` | ~160 LOC | `bus_single_transaction_undo_redo_for_tempo_ts_and_stretch_mode` |
| `e7_wave0_contracts/arrangement_mastering.rs` | ~170 LOC | `arrangement_and_mastering_proposal_contracts_and_ceiling_invariant` |

拆分约束：所有子文件严格 `< 450` LOC；既有测试函数名与断言语义 100% 保持；全仓零 `unsafe`、零 `extern`、零解释性注释；单一 `tests/integration/main.rs` 集成测试入口保持不变。

## 6. 验证矩阵与文件围栏

- **Wave 1A 独占文件**：`dsp/src/freeze.rs`、`dsp/src/plan/`、`dsp/src/telemetry/stem.rs`、`audio/src/freeze_cache.rs`、`core/tests/integration/e7_wave0_contracts/`、`dsp/tests/integration/e8_freeze_bounce.rs`、`audio/tests/integration/e8_freeze_realtime.rs`。
- **Wave 2 总装文件（Wave 1A 禁改）**：`core/src/lib.rs`、`core/src/bus/mod.rs`、`dsp/src/lib.rs`、`dsp/src/offline.rs`、`audio/src/lib.rs`、各 crate `tests/integration/main.rs`。
- **核心验收**：
  1. 冻结直通 vs 未冻结离线/实时输出 `max_abs_diff <= 1e-6`，重复冻结/并轨 WAV 字节级 SHA-256 一致。
  2. 实时音频回调切换冻结/解冻通过 `assert_no_alloc` 校验，零爆音、零互斥锁。
  3. `StemTelemetryReport` 准确报告 RMS/LUFS/TruePeak、活跃节点数与 CPU 节余估算，冻结后 `active_dsp_nodes == 0` 且 `freeze_recommended == false`。
  4. `e7_wave0_contracts/` 全部子文件 `< 450` LOC，所有非 UI `.rs` 文件 `< 600` LOC。

## Considered Options

1. **方案 A（采纳）：Pre-Fader 确定性离线渲染 + 既有 `rtrb` 64 帧交叉淡化计划切换 + 复用 `telemetry::analyze_stereo_slices_detailed` + 目录模块拆分**
   - 复用既有无锁音频桥接与 BS.1770-4 声学分析器，实现最小化且零实时分配风险，目录模块拆分零触碰 Wave 2 共享入口。
2. **方案 B（否决）：在实时音频线程引入 `RwLock<HashMap<TrackId, Vec<f32>>>` 动态按需加载冻结缓冲**
   - 违反实时音频线程无锁与零分配红线，存在优先级反转与音频卡顿风险。
3. **方案 C（否决）：Post-Fader 冻结并合并 Bus/Master 效果**
   - 冻结后无法调整推子/声像/发送电平，违背专业 DAW 无损轨道冻结的工作流预期。

## Consequences

- **正向收益**：原地并轨、尾音截断、无锁冻结切换与分轨遥测统一建立在确定性 DSP 与 `rtrb` 无锁基础设施上；`e7_wave0_contracts.rs` 高水位隐患彻底消除，为 Epoch 8 后续测试扩展留足安全裕度。
- **约束与成本**：控制线程需在冻结/解冻前保证 `FreezeBufferCache` 完成预加载与 SHA-256 校验；新增重型 DSP 节点类型时需在 `telemetry/stem.rs` 权重表中同步登记其算力权重。
