# 0003：确定性扁平 DSP 渲染计划、白盒音源矩阵与双路径浮点容差口径

**Status**: accepted

我们决定在 `unbound-daw-dsp` 中将实时播放与无头离线 WAV 导出收敛到同一确定性渲染入口 `process_block`，并确立五项不可变契约：
1. **非实时预编译扁平计划（`CompiledRenderPlan`）**：在非实时线程将不可变 `Arc<Project>` 编译为拓扑排序的连续节点执行表、预排序的采样精确 MIDI 事件数组、每轨 `audible` 预计算位与预分配 scratch 缓冲布局；音频线程严禁遍历 `BTreeMap`、做字符串/哈希查找或执行任何堆分配。
2. **固定内部块量子与精度分层**：内部渲染内核锁定固定块量子 `BLOCK_FRAMES = 128`（OS 变长回调由音频层零分配环形缓冲切块适配）；所有振荡器相位累加器、滤波器状态与混音总线累加统一使用 `f64`，仅在块输出与 WAV/声卡边界量化为 `f32`；所有随机源必须显式传入 `RenderSeed(u64)`，拒绝隐式默认种子。
3. **双路径浮点确定性容差口径**：同目标平台与同优化档位下，`NullClockBackend` 实时收集与 `OfflineRenderer` 离线渲染必须满足**逐比特一致（`max_abs_diff == 0.0`）**；跨平台或 `debug` vs `release` 档位下禁用 `fast-math`，强制满足 `max_abs_diff <= 1e-6` 且 `rms_diff <= 1e-7`。
4. **块内 Loop 回绕与 Seek 子段切分**：单 128 帧块内遇到 `SeekFrame` 时，在块首对发声中 voice 施加 64 帧 `HardFade` 并以最后一条 Seek 生效；遇到 Loop 回绕（拒绝 `loop_end <= loop_start`）时，严格按 `[start, end)` 半开区间将当前块拆分为子段并仅释放序列音符（不打断实时试奏 `LiveNoteOn`），彻底杜绝挂音与边界 1-sample 错位。
5. **最小白盒节点矩阵与轨混音语义**：Epoch 1 冻结 6 个由 `DspNodeRegistry` 声明强参数边界的白盒节点（`output`、`synth.poly` 16-voice 确定性抢占、`synth.bass`、`drum.kit` 纯算法打击乐、`fx.svf_filter` Cytomic TPT 状态变量滤波、`fx.soft_limiter` 软饱和与硬钳制）；轨道混音采用“存在任一 `solo` 时仅播 `solo && !mute`，否则播 `!mute`”、`gain_db <= -96.0` 显式归零、`-3 dB` 等功率声像律，主总线末端强制挂载 ~10 Hz DC Blocker 与安全软限幅。

## Considered Options

- **音频线程直接遍历 `core::Project` 与 `PatchGraph`**：省去编译步骤，但会在音频回调中引入 `BTreeMap` 指针跳转与字符串参数查找，且难以做确定性预分配 scratch 缓冲。
- **使用直型 RBJ Biquad 替代 Cytomic TPT SVF**：实现略短，但在截止频率调制或快速扫频时容易出现数值发散甚至产生 `NaN`。
- **引入 `rustfft` 计算频带能量遥测**：频谱分辨率更高，但引入 `rustc >= 1.88` 工具链硬约束与额外依赖；手写 3-band 分频器（`< 200 Hz` / `200 Hz..4 kHz` / `> 4 kHz`）与 ITU-R BS.1770 K-weighting 双二阶系数即可零依赖覆盖 Epoch 1 无头声学门禁。
- **实时与离线各自维护独立渲染循环**：短期易写，但必然导致实时听感与导出成品分叉，违背双路径一致性红线。

## Consequences

- `unbound-daw-dsp` 仅单向只读依赖 `unbound-daw-core::{timebase, model, patch}` 与纯 Rust WAV 库 `hound`，不依赖 `bus`、`persistence` 或任何 GUI/音频驱动库，可独立极速编译并支撑后续 Audio-to-Patch 高速离线迭代。
- 离线 WAV 导出强制显式传入 `WavFormat::{Float32, Pcm24, Pcm16}`（禁止隐式默认），并采用同目录临时文件 + `finalize` + `sync_all` + 原子 `rename` 防半写损坏。
- 高级物理建模乐器、完整混音 FX 机架（EQ/压缩/延迟/混响）、参数自动化曲线与 SIMD 优化留待后续 Epoch 在同一 `NodeRegistry` 与 `CompiledRenderPlan` 架构上平滑扩展。
