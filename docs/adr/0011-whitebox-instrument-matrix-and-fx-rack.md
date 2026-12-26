# 0011：五类白盒音源矩阵、混音 FX 机架、自描述参数元数据与样本级参数平滑

**Status**: accepted

我们决定在 `unbound-daw-dsp` 现有 `CompiledRenderPlan`、`DspNodeRegistry` 与 `BLOCK_FRAMES = 128` 确定性渲染底座（ADR-0003）之上，扩展五类可读可编辑纯 Rust 白盒音源、六类可串联旁路基础混音 FX 机架、单一事实源自描述参数元数据契约，以及样本级参数平滑（de-zippering）机制：

1. **五类可读可编辑白盒音源矩阵（严禁黑盒模型、C++ FFI、VST3 或商业采样库）**：
   - 在完全兼容 Epoch 1 已有节点（`output`、`synth.poly`、`synth.bass`、`drum.kit`）的基础上，补齐 **鼓/打击乐、Bass、Lead、Pad、Pluck** 五大声部：
     - **鼓/打击乐（`drum.kit`，增强）**：在 Kick / Snare / Clap / ClosedHat / OpenHat 基础上补齐 Tom（低/中/高音高包络）与 Rim / Ride 算法合成，所有噪声源由显式 `RenderSeed(u64)` 派生的 `DeterministicRng` 驱动，新增 `kick_pitch_hz`、`snare_decay_ms`、`tom_tune_hz` 参数。
     - **Bass（`synth.bass`，增强）**：延续单音/低音子振荡器叠加、Cytomic TPT SVF 滤波包络与软饱和，补齐 `waveform`（`saw` / `square` / `triangle`）与 `glide_ms`（滑音端口平滑）参数，保持低频相位连续与抗直流漂移。
     - **Lead（`synth.lead`，新增）**：8-voice 确定性抢占主奏合成器（空闲 → 最早 Release → 最老 Trigger），含双失谐振荡器（`waveform`、`osc_mix`、`detune_cents`、`pulse_width`）、滑音 `glide_ms`、颤音 LFO（`vibrato_rate_hz`、`vibrato_depth_cents`）、独立 Cytomic TPT SVF 滤波包络与 `tanh` 过载（`drive`）。
     - **Pad（`synth.pad`，新增）**：16-voice 确定性复音铺底合成器，内置 4 声部立体声合唱展宽（`unison_spread_cents`、`stereo_width`）、长包络（`attack_ms` 上限 `8000.0`、`release_ms` 上限 `12000.0`）与柔和低通调制 LFO（`filter_lfo_rate_hz`、`filter_lfo_depth_hz`）。
     - **Pluck（`synth.pluck`，新增）**：16-voice 扩展 Karplus-Strong 物理建模拨弦引擎；每个 voice 在 `CompiledRenderPlan::compile` 阶段按采样率一次性预分配固定上限延迟线（覆盖最低 MIDI 音高 24，音频热路径零堆分配），由显式 `RenderSeed` 确定性激发脉冲 + 一阶阻尼低通（`damping`、`brightness`、`decay_factor`、`pick_position`）与一阶 Thiran 全通分数延迟插值确保精确音准与自然衰减。
   - 保留 `synth.poly` 原样工作，保障 Schema v1 旧工程无缝向后兼容。

2. **六类可串联/旁路基础混音 FX 机架（全内部 `f64` 精度与零堆分配）**：
   - 全部接入 `NodeProcessor`，支持任意 DAG 顺序串联与节点级 `bypass: bool`（旁路状态切换采用 64 帧线性交叉淡变消除爆音）：
     - **参数 EQ（`fx.parametric_eq`，新增）**：3 段串联（Low Shelf + Mid Peak + High Shelf）直接型 II 转置 `f64` 双二阶滤波器，覆盖 `low_freq_hz`、`low_gain_db`、`mid_freq_hz`、`mid_gain_db`、`mid_q`、`high_freq_hz`、`high_gain_db`、`output_gain_db` 与 `mix`，所有频段增益硬钳制在 `[-18.0, 18.0] dB`、频率钳制在 `[20.0 Hz, 0.45 * sr]`。
     - **多模滤波（`fx.svf_filter`，增强）**：延续 Cytomic TPT SVF 架构并补齐 `notch` 模式（`lowpass` / `highpass` / `bandpass` / `notch`），保持截止频率与 `Q ∈ [0.1, 18.0]` 数值稳定护栏。
     - **压缩器（`fx.compressor`，新增）**：立体声联动（Stereo-Linked Peak/RMS 混合检测）前馈动态压缩器，提供 `threshold_db`（`[-48.0, 0.0]`）、`ratio`（`[1.0, 20.0]`）、`knee_db`（`[0.0, 12.0]` 软拐点）、`attack_ms`（`[0.5, 200.0]`）、`release_ms`（`[10.0, 1000.0]`）、`makeup_gain_db`（`[-12.0, 24.0]`）与平行压缩干湿比 `mix`。
     - **软限幅器（`fx.soft_limiter`，增强）**：延续 `threshold_db`、`drive_db`、`output_gain_db` 软饱和与硬钳制，引入参数平滑消除增益突变阶跃。
     - **立体声延迟（`fx.stereo_delay`，新增）**：双声道循环延迟线在编译期按 `sample_rate` 一次性预分配最大 `2.0 s` 缓冲（热路径零分配），提供 `delay_l_ms`、`delay_r_ms`（`[1.0, 2000.0]`）、`feedback`（硬钳制 `[0.0, 0.92]` 防发散）、`ping_pong`（bool）、`damping_hz`（反馈低通）与 `mix`，延迟时间变化经样本级平滑与线性分数插值处理。
     - **算法混响（`fx.reverb`，新增）**：纯 Rust 立体声改进型 Schroeder/Freeverb 算法混响（每声道 8 路阻尼梳状滤波器 + 4 路全通扩散器，声道间固定素数样本偏移，全部延迟线编译期一次性预分配），提供 `room_size`（`[0.1, 0.98]`）、`damping`（`[0.0, 1.0]`）、`pre_delay_ms`（`[0.0, 120.0]`）、`width`（`[0.0, 1.0]`）与 `mix`；内部采用显式 denormal 冲洗阈值（`|x| < 1e-18 => 0.0`）消除跨平台次正规数抖动。

3. **自描述参数元数据契约（单一事实源）**：
   - 在 `DspNodeRegistry` 中新增可序列化（`Serialize` / `Deserialize`）的 `DspNodeDescriptor` 与 `DspParamMeta`（`key`、`display_name`、`category: NodeCategory::{Instrument, Fx, Utility}`、`value_spec: ParamSpec`、`default_value: ParamValue`、`step: Option<f64>`、`unit: ParamUnit`、`curve: ParamCurve::{Linear, Logarithmic}`），同时自动派生对应的 `unbound_daw_core::patch::NodeSpec`。
   - `display_name` 严格遵循 `.pengj-templates/gate.toml [ui_copy]` 面向用户自然中文文案规范（零内部开发术语泄露）。
   - 主线 1（`E2-timeline-pianoroll-ui` 白盒参数抽屉与旋钮双击复位/微调）与主线 2（`E2-agent-mcp-telemetry` MCP 工具 Schema 生成）均只读查询 `DspNodeRegistry`，严禁在 UI 或 MCP 中硬编码 DSP 参数范围、默认值或单位。

4. **样本级参数平滑（De-zippering）与双路径一致性**：
   - 新增纯 `f64` 一阶指数平滑器 `ParamSmoother`（按参数特性配置 `5 ms`–`15 ms` 时间常数），覆盖增益、声像、滤波截止/Q、EQ 频段、压缩阈值/补偿增益、延迟时间/反馈与混响干湿比等连续参数，彻底消除实时调参拉链噪声。
   - 所有节点初始化时调用 `ParamSmoother::reset(initial_target)` 立即锁定初值，确保离线渲染与实时播放首块零爬坡偏差，继续维持同目标同档位 `max_abs_diff == 0.0`、跨平台禁 `fast-math` 下 `max_abs_diff <= 1e-6` 且 `rms_diff <= 1e-7` 的确定性红线。

## Considered Options

- **修改 `unbound-daw-core::patch::ParamSpec` 枚举强塞 UI 展示字段**：会破坏既有核心 Schema 序列化紧凑性并让核心层耦合展示单位/中文标签；将完整 `DspNodeDescriptor` / `DspParamMeta` 收敛在 `DspNodeRegistry`（核心层仅保留强类型校验所需的 `ParamSpec`）既保持零破坏兼容，又满足 UI 与 MCP 统一消费需求。
- **使用卷积混响（IR）或外部 WAV 采样包实现鼓/拨弦/混响**：违背纯 Rust 白盒与严禁商业采样库红线，且大幅膨胀仓库体积；纯算法 Karplus-Strong 物理建模与改进型 FDN/Freeverb 混响具备全白盒可读参数、确定性渲染与毫秒级编译优势。
- **延迟线与拨弦缓冲按音符触发动态 `Vec::resize`**：会直接在实时回调线程引入堆分配，违反 `assert_no_alloc` 实时安全红线；在 `CompiledRenderPlan::compile` 阶段按采样率一次性定长预分配彻底消灭热路径分配。
- **按块级（128 帧）跳变更新连续参数**：虽实现简单，但快速拖动滤波截止频率或增益推子时会出现明显 375 Hz（48 kHz / 128）阶梯拉链噪声；样本级 `ParamSmoother` 仅增加极低 `f64` 乘加开销即可彻底根治。

## Consequences

- `unbound-daw-dsp` 维持绝对零 UI / GPU / WebView / 音频硬件驱动依赖（仅依赖 `unbound-daw-core`、`thiserror`、`hound` 及 `serde` 用于元数据与声学报告序列化）。
- `CompiledRenderPlan` 单个编译实例内存占用因预分配延迟线与混响缓冲略有增加（每路延迟/混响约 1–3 MB），由于计划复用双向 `rtrb` 在非实时线程回收，对实时音频线程仍保持严格零分配与零 `Drop`。
- 主线 1 与主线 2 可在 Wave 1 并行消费冻结的 `DspNodeRegistry` 元数据契约，无需等待全部 DSP 算法调优完成即可构建参数抽屉与 MCP Schema 校验。
