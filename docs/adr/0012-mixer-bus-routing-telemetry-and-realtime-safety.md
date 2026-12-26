# 0012：多轨混音台与总线无环路由、扩展声学/引擎遥测契约及实时安全校准

**Status**: accepted

我们决定在 `unbound-daw-dsp` 与 `unbound-daw-audio` 中扩展多轨混音台与无环总线拓扑编译引擎，冻结面向 `E2-agent-mcp-telemetry` 的扩展 `AcousticReport` 与面向 `E2-timeline-pianoroll-ui` 的只读 `AudioEngineSnapshot` 契约，并建立全矩阵 `assert_no_alloc` 与 `cpal 0.18` 变长回调/XRun 校准方案：

1. **多轨混音台与 Send/Return、Group Bus → Master Bus 无环拓扑编译**：
   - **路由层级与核心增量契约（兼容 Schema v1）**：
     - 由 Wave 0 前置契约在 `unbound-daw-core` 中增量引入 `BusId`、`SendId`、`BusKind::{Group, Return}`、`BusTarget::{Master, Bus(BusId)}`、`SendTap::{PreFader, PostFader}`、`BusSend` 与 `MixerBus`（含总线级 `mute` / `solo` / `gain_db` / `pan` / `output_target` / `fx_chain: PatchGraph`），并在 `Track` 上新增 `#[serde(default)]` 的 `output_target`（默认 `Master`）与 `sends`（默认空），在 `Project` 上新增 `#[serde(default)]` 的 `buses`（默认空）与 `master_fx: Option<PatchGraph>`（默认 `None`），确保 Schema v1 旧工程零迁移无损加载。
   - **编译期 DAG 校验与扁平顺序求值**：
     - `CompiledRenderPlan::compile` 在非实时线程对 `GroupBus` 与 `ReturnBus` 的 `output_target` 及 `sends` 路由执行 Kahn 拓扑排序与环检测（成环或悬空目标显式返回错误），将混音台编译为连续扁平数组：`tracks: Vec<CompiledTrack>`、`buses: Vec<CompiledBus>`（严格按上游→下游拓扑序排列，目标仅存 `Option<usize>` 扁平下标）与主总线节点链 `master_nodes: Vec<CompiledNode>`。
     - 每个 `CompiledTrack` 与 `CompiledBus` 在编译期一次性预分配固定 `[f64; BLOCK_FRAMES]` 立体声输入/输出与发送缓冲；音频热路径严格按 `Track 渲染 → PreFader Send 累加 → Track Fader/Pan 施加 → PostFader Send 与目标 Bus/Master 累加 → 拓扑序 Bus FX/Fader/Pan 逐级汇聚 → Master FX 链 → 不可绕过 ~10 Hz MasterDcBlocker → 安全 SoftLimiter` 顺序求值，**零哈希查找、零堆分配**。
   - **Solo/Mute 穿透与等功率声像**：
     - 所有 Track / GroupBus / ReturnBus 统一沿用 `-3 dB` 等功率声像 `equal_power_pan_gains(pan)` 与 `gain_db <= -96.0 => 0.0` 归零契约。
     - 当存在任一轨道或总线启用 `solo` 时，采用“Solo-in-Place + 自动穿透下游总线”规则：若源轨/源总线满足 `solo && !mute`，则其直连上游链路的下游目标 `GroupBus` 与其 `PostFader` 发送指向的 `ReturnBus` 自动保持可听（除非该总线自身显式 `mute == true`），避免独奏单轨时因编组或效果返回未点亮 Solo 而意外静音。

2. **扩展 `AcousticReport` 声学遥测契约（面向 `E2-agent-mcp-telemetry` 与无头门禁）**：
   - 在保留 Epoch 1 全部字段向后兼容的基础上，为 `AcousticReport` 及其子结构派生 `serde::{Serialize, Deserialize}`，新增结构化声学指标：
     - **ITU-R BS.1770-4 门控集成响度（`integrated_lufs: f64` 与 `lufs_gated: bool`）**：在 K-weighting 基础上实现 400 ms 窗口、100 ms 步进（75% 重叠）的双级门控（`-70.0 LUFS` 绝对门限 + `-10.0 LU` 相对门限）；当素材短于 400 ms 时显式置 `lufs_gated = false` 并退化为无门控 K-weighted 响度；原有 `approx_lufs` 保持同步以兼容旧调用方。
     - **4× 过采样真峰值（`true_peak_abs: f64`、`true_peak_dbtp: f64`）**：基于 ITU-R BS.1770-4 4× 多相 FIR 插值（48-tap 原型、12-tap/phase 加窗 sinc）逐样本计算左右声道样本间真峰值，精准捕获潜在 DAC 重建削波。
     - **6 频段频谱能量分布（`spectral_bands: SpectralBandProfile`）**：采用纯手写 `f64` 级联 Butterworth 分频器输出 `sub_bass_dbfs`（`< 60 Hz`）、`bass_dbfs`（`60–250 Hz`）、`low_mid_dbfs`（`250–1000 Hz`）、`high_mid_dbfs`（`1000–4000 Hz`）、`presence_dbfs`（`4000–8000 Hz`）与 `brilliance_dbfs`（`> 8000 Hz`），保持零 `rustfft` 依赖，并保留旧 3-band `band_energies`。
     - **可配置声学门禁策略（`AcousticGatePolicy` / `AcousticGateResult`）**：区分 `CleanMix`（严格零削波）与 `SaturatedCreative`（允许受控软饱和但仍严拦截静音、`nan_inf_count > 0`、异常 DC 偏移与超阈真峰值），供 `unbound-daw-mcp` 与自动化测试统一调用。

3. **只读 `AudioEngineSnapshot` 契约（面向 `E2-timeline-pianoroll-ui` 与 60fps 电平表）**：
   - 保持 `triple_buffer` wait-free SPSC 与纯 `Copy` POD 零堆分配原则，导出 `pub type AudioEngineSnapshot = EngineSnapshot;` 统一跨主线命名；在保留 Epoch 1 全部字段的同时扩展：
     - **固定容量轨/总线电平数组（零 `Vec` 分配）**：定义 `MAX_METER_TRACKS = 32`、`MAX_METER_BUSES = 16` 与纯 `Copy` 结构体 `ChannelMeterSnapshot { id: u64, peak_l: f32, peak_r: f32, rms_l: f32, rms_r: f32, peak_dbfs_l: f32, peak_dbfs_r: f32, rms_dbfs_l: f32, rms_dbfs_r: f32, clipped: bool }`，在快照中内联 `track_meter_count: u8`、`track_meters: [ChannelMeterSnapshot; 32]`、`bus_meter_count: u8`、`bus_meters: [ChannelMeterSnapshot; 16]`，并新增主总线对数读数 `master_peak_dbfs_l/r` 与 `master_rms_dbfs_l/r`，直接驱动主线 1 对数 dBFS（`-60 / -24 / -12 / -6 / 0 dBFS`）三色电平表。
     - **CPU 与回调遥测**：新增 `cpu_load_ratio: f32`（平滑后的块耗时与周期预算比值）、`cpu_load_peak_ratio: f32`、`last_callback_frames: u32`、`callback_frame_min: u32`、`callback_frame_max: u32`；在确定性 `NullClockBackend(ManualStep)` 模式下固定将计时遥测置 `0.0`，确保不影响双路径确定性校验。
   - **实时无重编译参数微调通道**：在 `EngineCommand` 新增 `Copy` 变体 `SetTrackGainPan`、`SetBusGainPan` 与 `SetNodeFloatParam`，对连续调参走节点内部 `ParamSmoother` 实现零延迟、零计划重编译的丝滑调音；拓扑变更与离散属性修改继续沿用双向 `rtrb` 计划热切换 + 64 帧交叉淡出。

4. **实时安全硬门禁与 `cpal 0.18` 变长回调/XRun 校准**：
   - **全路径 `assert_no_alloc` 硬门禁**：在 `unbound-daw-audio` 集成测试中覆盖“五类乐器同时发声 + 六类 FX 串联开启 + 多轨 Send/Return + Group Bus → Master Bus + 计划热切换 + 实时平滑调参 + 快照发布”连续 1000+ 块，强校验 **0 堆分配 / 0 堆释放**；同时提供可独立在 `--release` 下运行的校验入口，堵住 `debug_assertions` 差异盲区。
   - **`cpal 0.18` 变长回调与软/硬 XRun 联合校准**：
     - 补充非 128 整数倍混杂帧长（如 `64 / 192 / 256 / 441 / 480 / 512 / 1024` 抖动序列）的 `VariableBlockAdapter` 逐样本连续性与零分配测试；
     - 在 `CpalBackend` 回调中同时统计硬件错误回调上报的 XRun 与单次回调执行耗时超过缓冲周期预算（`callback_frames / sample_rate`）触发的软超时 XRun，统一汇聚到 `xrun_count` 与 `cpu_load_ratio`，解决部分 OS 音频驱动静默丢帧却不触发 error callback 的盲区。
   - **Windows 原子落盘规范延续**：所有 WAV 导出路径延续 `crates/unbound-daw-dsp/src/offline.rs` 的 `OpenOptions::new().write(true).open(path)` 后 `sync_all()` 规范，严禁回退只读打开触发 Windows `os error 5`。

## Considered Options

- **在 `AudioEngineSnapshot` 中使用 `Vec<ChannelMeterSnapshot>` 或 `Arc<Vec<...>>`**：引入动态长度灵活性，但会在音频线程更新快照时触发堆分配或释放，直接违反 `assert_no_alloc` 零分配零析构红线；固定容量 `[ChannelMeterSnapshot; 32 / 16]`（单份快照约 2.3 KB）完全满足现代桌面混音台需求且 100% wait-free `Copy`。
- **允许总线之间任意闭环反馈（如 Return A 发送到 Return B 再回送到 Return A）**：引入 1-block 延迟反馈复杂度且极易导致用户/Agent 误配自激爆音；强制编译期 DAG 无环校验更符合 Pit of Success 原则（反馈延迟由 `fx.stereo_delay` 节点内受控 `feedback <= 0.92` 安全表达）。
- **引入 `ebur128` / `rustfft` 等外部 C/Rust 重依赖计算 LUFS 与频谱**：增加传递依赖、工具链版本约束或潜在 `unsafe` 面；纯 Rust 手写 BS.1770-4 门控 LUFS、48-tap 4× 多相真峰值 FIR 与 6-band 分频器仅需百余行确定性 `f64` 代码，零新增外部依赖且跨平台数值完全可控。
- **所有推子/旋钮拖动都重建整个 `CompiledRenderPlan`**：高频拖动会导致计划重编译与 64 帧淡出队列积压（推高 `swap_deferred_count`）；保留拓扑变更走计划热切换、连续数值微调走 `EngineCommand` + `ParamSmoother` 双轨分工，兼顾事务一致性与 60fps 丝滑手感。

## Consequences

- `unbound-daw-dsp` 与 `unbound-daw-audio` 继续保持绝对零 GUI / GPU / WebView 依赖，且 `Cargo.toml` 除 `unbound-daw-dsp` 可选新增轻量 `serde`（已在工作区存在）外无新增重型第三方依赖。
- Wave 0 前置 PR 落盘 `unbound-daw-core` 的增量总线/Send/Master FX 模型与事务命令后，主线 1（混音台/电平表 UI）、主线 2（MCP 声学自验证与调参工具）与主线 3（DSP/Audio 内核）可在 Wave 1 严格按目录围栏零冲突并行施工。
- 双路径一致性容差（同目标同档位 `max_abs_diff == 0.0`；跨平台/档位禁 `fast-math` 下 `max_abs_diff <= 1e-6`、`rms_diff <= 1e-7`）与全仓零解释性源码注释底线保持不变。
