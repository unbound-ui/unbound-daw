# 0038：纯 Rust 确定性瞬态保护相位声码器与多拍号/变速写模型契约

**Status**: accepted

我们决定在 Epoch 7 Track A（Milestone `#19`，Spec Issue `#146`，对应 `A7-3` Core/DSP 部分与 `A6-5 Phase 2`，基线 `main` @ `16a52ba91aea19db2551137639524f91d5ebcaa2`）中，在 Epoch 6 `ADR-0034`（可变速度轨只读模型与 WSOLA Phase 1）的基础上，补齐 `unbound-daw-core` 的变速/多拍号事务写模型与撤销差异快照，并在 `unbound-daw-dsp` 实现纯 Rust、零 `unsafe`、零外部 C++ FFI 的**瞬态保护相位声码器（Transient-Preserving Phase Vocoder）**时间拉伸模式（`AudioStretchMode::TransientPhaseVocoder`）。具体确立五项架构决策：

1. **Wave 0 冻结的共享契约类型（`unbound-daw-core` 与 `unbound-daw-dsp` 导出边界）**：
   - **`crates/unbound-daw-core/src/tempo_map.rs` 扩展（100% 向后兼容 Schema v1）**：
     - 扩展 `AudioStretchMode` 枚举，新增 `TransientPhaseVocoder` 变体（序列化为 `"transient_phase_vocoder"`，既有 `"off"` / `"wsola"` 零破坏）：
       ```rust
       #[derive(
           Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
       )]
       #[serde(rename_all = "snake_case")]
       pub enum AudioStretchMode {
           #[default]
           Off,
           Wsola,
           TransientPhaseVocoder,
       }
       ```
     - 定义变速写模型合法 BPM 边界常量（严格执行 Spec `#146` `20.0..=300.0` BPM 写门禁，同时保持 `timebase::MAX_BPM_MILLI = 400_000` 以兼容历史 SMF 导入测试）：
       ```rust
       pub const TEMPO_WRITE_MIN_BPM_MILLI: u32 = 20_000;
       pub const TEMPO_WRITE_MAX_BPM_MILLI: u32 = 300_000;
       ```
     - 冻结 `TempoWriteOp`、`TimeSignatureWriteOp`、`TempoMapWriteDiff` 与 `TempoWriteError` 公共写契约类型（由 `tempo_map.rs` 定义并由 `crates/unbound-daw-core/src/lib.rs` 重导出，供 Wave 1A `tempo_ops.rs`、Wave 1B MCP 写入工具与 Wave 1C/Wave 2 桌面速度轨 UI 三方只读消费）：
       ```rust
       #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
       #[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
       pub enum TempoWriteOp {
           UpsertPoint {
               tick: Tick,
               bpm_milli: BpmMilli,
               #[serde(default)]
               curve: TempoCurve,
           },
           RemovePoint {
               tick: Tick,
           },
           SetCurve {
               tick: Tick,
               curve: TempoCurve,
           },
           SmoothRange {
               start_tick: Tick,
               end_tick: Tick,
               start_bpm_milli: BpmMilli,
               end_bpm_milli: BpmMilli,
           },
           ReplaceAll {
               points: Vec<TempoPoint>,
           },
       }

       #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
       #[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
       pub enum TimeSignatureWriteOp {
           UpsertPoint {
               tick: Tick,
               time_signature: TimeSignature,
           },
           UpsertAtBar {
               bar: u64,
               time_signature: TimeSignature,
           },
           RemovePoint {
               tick: Tick,
           },
           ReplaceAll {
               points: Vec<TimeSignaturePoint>,
           },
       }

       #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
       pub struct TempoMapWriteDiff {
           pub before: TempoMap,
           pub after: TempoMap,
           pub tempo_points_added: Vec<TempoPoint>,
           pub tempo_points_removed: Vec<TempoPoint>,
           pub tempo_points_modified: Vec<(TempoPoint, TempoPoint)>,
           pub time_signatures_added: Vec<TimeSignaturePoint>,
           pub time_signatures_removed: Vec<TimeSignaturePoint>,
           pub time_signatures_modified: Vec<(TimeSignaturePoint, TimeSignaturePoint)>,
       }

       #[derive(Debug, Clone, PartialEq, Eq, Error)]
       pub enum TempoWriteError {
           #[error("tempo write bpm_milli {bpm_milli} is out of allowed range {min_bpm_milli}..={max_bpm_milli}")]
           BpmOutOfRange {
               bpm_milli: u32,
               min_bpm_milli: u32,
               max_bpm_milli: u32,
           },
           #[error("cannot remove initial anchor point at tick 0")]
           CannotRemoveInitialPoint,
           #[error("tempo or time signature point not found at tick {}", .0.get())]
           PointNotFound(Tick),
           #[error("invalid tick range: start {} must be strictly less than end {}", start.get(), end.get())]
           InvalidTickRange { start: Tick, end: Tick },
           #[error("invalid bar number {0}; bar numbers start at 1")]
           InvalidBarNumber(u64),
           #[error("time signature change at tick {} is not aligned to bar length {expected_bar_ticks}", tick.get())]
           UnalignedBarBoundary { tick: Tick, expected_bar_ticks: u64 },
           #[error("time signature edit causes downstream bar boundary misalignment at tick {}", conflict_tick.get())]
           DownstreamBarAlignmentConflict { conflict_tick: Tick },
           #[error(transparent)]
           TempoMap(#[from] TempoMapError),
       }
       ```
   - **`crates/unbound-daw-core/src/lib.rs` 与 `crates/unbound-daw-core/src/bus/command.rs` 冻结导出**：
     - `crates/unbound-daw-core/src/lib.rs` 声明 `pub mod tempo_ops;` 并重导出 `TEMPO_WRITE_MIN_BPM_MILLI`、`TEMPO_WRITE_MAX_BPM_MILLI`、`TempoWriteOp`、`TimeSignatureWriteOp`、`TempoMapWriteDiff`、`TempoWriteError` 以及 `tempo_ops` 公共函数签名；
     - `crates/unbound-daw-core/src/bus/command.rs` 扩展 `Command` 变体（Wave 0 冻结并接入 `bus/apply.rs` 与 `bus/conflict.rs`）：
       - `Command::ApplyTempoWriteOp { op: TempoWriteOp }`
       - `Command::ApplyTimeSignatureWriteOp { op: TimeSignatureWriteOp }`
       - `Command::SetAudioClipStretch { track_id: TrackId, clip_id: AudioClipId, stretch_mode: AudioStretchMode, stretch_ratio_milli: StretchRatioMilli, source_bpm_milli: Option<BpmMilli> }`
   - **`crates/unbound-daw-dsp/src/lib.rs` 与 `plan/clip_compile.rs` 冻结导出**：
     - `crates/unbound-daw-dsp/src/lib.rs` 声明 `pub mod phase_vocoder;` 并重导出 `PhaseVocoderConfig`、`PhaseVocoderStretcher`、`stretch_stereo_phase_vocoder` 以及 `time_stretch::stretch_stereo_with_mode`；
     - `crates/unbound-daw-dsp/src/plan/clip_compile.rs` 在 Wave 0 统一改为委托 `stretch_stereo_with_mode(clip.stretch_mode, &base_left[start_idx..src_len], &base_right[start_idx..src_len], sample_rate.get(), ratio)`，使 Wave 1A 在独占围栏内实现 `phase_vocoder.rs` 与 `time_stretch.rs` 时无需触碰 `plan/clip_compile.rs` 或 `lib.rs`。

2. **Core 变速与多拍号事务写模型（`crates/unbound-daw-core/src/tempo_ops.rs`，目标 `< 450` LOC）**：
   - **公开函数契约**：
     ```rust
     pub fn validate_write_bpm(bpm_milli: BpmMilli) -> Result<(), TempoWriteError>;
     pub fn apply_tempo_write_op(
         map: &TempoMap,
         op: &TempoWriteOp,
     ) -> Result<(TempoMap, TempoMapWriteDiff), TempoWriteError>;
     pub fn apply_time_signature_write_op(
         map: &TempoMap,
         op: &TimeSignatureWriteOp,
     ) -> Result<(TempoMap, TempoMapWriteDiff), TempoWriteError>;
     pub fn apply_tempo_write_batch(
         map: &TempoMap,
         tempo_ops: &[TempoWriteOp],
         ts_ops: &[TimeSignatureWriteOp],
     ) -> Result<(TempoMap, TempoMapWriteDiff), TempoWriteError>;
     pub fn apply_tempo_ops_to_project(
         project: &mut Project,
         tempo_ops: &[TempoWriteOp],
         ts_ops: &[TimeSignatureWriteOp],
     ) -> Result<TempoMapWriteDiff, TempoWriteError>;
     ```
   - **变速点写入与平滑语义**：
     - 所有涉及 `BpmMilli` 的写操作均强制通过 `validate_write_bpm` 校验（`20_000..=300_000`，即 `20.0..=300.0` BPM）；
     - `UpsertPoint`：若 `tick` 已存在则原地更新 `bpm_milli` 与 `curve`，否则按 `tick` 严格升序插入；
     - `RemovePoint`：严禁删除 `Tick::ZERO` 初始锚点（返回 `TempoWriteError::CannotRemoveInitialPoint`），未命中返回 `TempoWriteError::PointNotFound(tick)`；
     - `SetCurve`：在既有 `tick` 切换 `TempoCurve::Step` / `TempoCurve::Linear`，未命中返回 `PointNotFound`；
     - `SmoothRange`：校验 `start_tick < end_tick` 与起止 BPM 合法性，清除开区间 `(start_tick, end_tick)` 内全部中间碎点，在 `start_tick` 写入 `(start_bpm_milli, TempoCurve::Linear)`，并在 `end_tick` 保留或写入 `end_bpm_milli`（若 `end_tick` 原先已有节点则保留其原出边曲线，否则设为 `TempoCurve::Step`）；
     - `ReplaceAll`：校验非空、首点 `Tick::ZERO`、严格升序无重复且全量 BPM 落于 `20_000..=300_000`。
   - **多拍号小节边界对齐与冲突拒绝语义**：
     - `UpsertPoint { tick, time_signature }`：先定位前驱拍号段 `prev`，校验 `(tick - prev.tick) % prev.time_signature.ticks_per_bar() == 0`（失败返回 `UnalignedBarBoundary`）；写入后向后重排校验所有后续拍号点 `next[k]`，若任一后续点不再对齐新拍号的小节长度，原子拒绝并返回 `DownstreamBarAlignmentConflict { conflict_tick }`，绝不静默丢弃或偏移下游音符/拍号；
     - `UpsertAtBar { bar, time_signature }`：校验 `bar >= 1`（否则 `InvalidBarNumber`），调用 `TempoMap::bar_beat_tick_to_tick(BarBeatTick { bar, beat: 1, tick: 0 })` 解析精确小节起点后复用 `UpsertPoint` 校验链；
     - `RemovePoint { tick }`：严禁删除 `Tick::ZERO`；删除后同样执行全表下游小节边界重排校验，避免移除中间变拍点导致后续拍号悬空失配；
     - `apply_tempo_ops_to_project`：在事务提交前把新 `TempoMap` 的 `Tick::ZERO` 锚点速度与拍号同步回写至 `project.timebase`，保证 `project.timebase` 与 `project.tempo_map` 永不漂移。
   - **确定性撤销/重做差异结构**：
     - `TempoMapWriteDiff::compute(before: TempoMap, after: TempoMap) -> Self` 按 `tick` 升序确定性计算增/删/改集合；
     - 提供 `is_empty(&self) -> bool` 与 `inverse(&self) -> Self`（无损对调 `before`/`after` 及增删改对称项），供 `TransactionBus` 撤销栈、Wave 1B MCP A/B 试听对比与 Wave 1C/Wave 2 UI 幽灵覆盖层统一消费。

3. **纯 Rust 确定性瞬态保护相位声码器算法设计（`crates/unbound-daw-dsp/src/phase_vocoder.rs` & `time_stretch.rs`，各 `< 600` LOC）**：
   - **算法定位与红线**：纯 Rust 实现、**0 `unsafe`**、**0 `extern`**、**0 外部 C/C++ FFI**、**0 新增第三方依赖**（不改 `Cargo.toml` / `Cargo.lock`）；支持拉伸倍率 $\alpha \in [0.5, 2.0]$，复用 `resolve_clip_stretch_ratio` 确定性解析倍率。
   - **固定 2 的幂次纯 Rust Radix-2 DIT FFT/IFFT**：
     - 窗口 / FFT 尺寸 $N$ 按采样率确定性选取：`sample_rate_hz <= 48_000` 时固定 $N = 1024$（`48 kHz` 下约 `21.3 ms`），`sample_rate_hz > 48_000` 时固定 $N = 2048$；
     - 在 `PhaseVocoderStretcher::new` 构造期一次性预计算位反转查找表 `bit_rev: Vec<usize>`、蝶形旋转因子表 `twiddle_cos: Vec<f64>` / `twiddle_sin: Vec<f64>` 与周期 Hann 窗 $w[n] = 0.5(1 - \cos(2\pi n / N))$；
     - 合成步长 $H_s = N / 4$（固定 `75%` 重叠），分析步长 $H_a = H_s / \alpha$，由确定性 `f64` 相位累加器推进理想分析起点 $p_k = \operatorname{round}(k \cdot H_a)$；
     - 采用分析+合成双 Hann 窗并乘以精确 COLA 归一化常数 $g_{\text{cola}} = 1 / 1.5$（对 $75\%$ 重叠的周期 Hann 平方和 $\sum_k w^2[n - k H_s] \equiv 1.5$ 严格恒定）。
   - **立体声联合瞬态起始点检测（Onset Flux）与旁路保护**：
     - 每帧基于单声道联合幅值谱 $M_k[b] = 0.5(|X_{k,L}[b]| + |X_{k,R}[b]|)$（$0 \le b \le N/2$）计算半波整流谱通量（Half-Wave Rectified Spectral Flux）：
       $$F_k = \sum_{b=0}^{N/2} \max\!\bigl(0,\; M_k[b] - M_{k-1}[b]\bigr)$$
     - 维护确定性指数平滑通量基线 $\bar{F}_k = 0.85 \bar{F}_{k-1} + 0.15 F_k$（首帧初始化为 $F_0$）与冷却计数器 `cooldown_hops`（默认 `3` 帧，避免同一鼓点重复触发）；
     - 当 `cooldown_hops == 0` 且 $F_k > \max(\text{transient\_threshold} \cdot \bar{F}_k,\; F_{\text{floor}})$（默认 `transient_threshold = 2.2`、`F_floor = 1e-3 * (N as f64)`）时判定为瞬态帧：
       - **瞬态保护动作**：绕过相位声码器频率积分涂抹，将左右声道全部频点的合成相位累加器直接锁定重置为当前分析相位 $\psi_k[b] = \phi_k[b]$，完整保留鼓点与拨弦瞬态的跨频带相位对齐，消除预回声（pre-echo）与涂抹感，同时左右声道共享同一瞬态判定以防声像偏移。
   - **稳态帧水平/垂直相位锁定（Identity Phase Locking）**：
     - 在非瞬态稳态帧，基于联合幅值谱 $M_k[b]$ 识别局部频谱峰值 $p$（确定性判定：$M_k[p] > M_k[p-1]$ 且 $M_k[p] \ge M_k[p+1]$）；
     - 对每个峰值频点 $p$ 计算真实瞬时频率偏差 $\Delta\phi_p = \operatorname{princarg}(\phi_k[p] - \phi_{k-1}[p] - \omega_p H_a)$（$\omega_p = 2\pi p / N$，$\operatorname{princarg}$ 映射至 $(-\pi, \pi]$），推进峰值合成相位：
       $$\psi_k[p] = \operatorname{princarg}\!\left(\psi_{k-1}[p] + \left(\omega_p + \frac{\Delta\phi_p}{H_a}\right) H_s\right)$$
     - 对峰值影响域内的非峰值频点 $b$ 实施刚性垂直相位锁定：$\psi_k[b] = \operatorname{princarg}(\psi_k[p] + (\phi_k[b] - \phi_k[p]))$，保持谐波内部相对相位关系与立体声声道间相位差（IPD），显著抑制金属味/空洞相位失真；
     - 全部复数乘加、幅值与相位计算使用确定性标量 `f64` 顺序累加，杜绝 SIMD 乱序规约差异，保证 Linux 与 Windows 逐比特一致。
   - **零堆分配与实时/离线比特等价**：
     - `PhaseVocoderStretcher` 构造期预分配全部工作缓冲（`bit_rev`、`twiddle_cos`、`twiddle_sin`、`hann_window`、`fft_re_l/r`、`fft_im_l/r`、`prev_phase_l/r`、`synth_phase_l/r`、`prev_mono_mag`、`cur_mono_mag`、`peak_flags`、`ola_l/r`、`out_ring_l/r`）；
     - `render_block(&mut self, src_l, src_r, out_l, out_r) -> usize` 与 `reset(&mut self)` 执行期间 **0 堆分配**，通过 `1024` 连续 `BLOCK_FRAMES = 128` 音频块的 `assert_no_alloc` 压力门禁；
     - `OfflineRenderer` 与实时 `RenderKernel` 复用完全相同的 `CompiledRenderPlan` 与 `stretch_stereo_with_mode` 路径，确保实时与离线渲染 **`max_abs_diff == 0.0`**、重复运行逐元素 `to_bits()` 完全一致，且 **0 NaN / 0 Inf**。

4. **Wave 0 冻结边界与 Wave 1A 严格文件围栏**：
   - **Wave 0（串行冻结）**触碰范围：
     - `crates/unbound-daw-core/src/tempo_map.rs`（`AudioStretchMode::TransientPhaseVocoder`、`TEMPO_WRITE_*`、`TempoWriteOp`、`TimeSignatureWriteOp`、`TempoMapWriteDiff`、`TempoWriteError`）；
     - `crates/unbound-daw-core/src/tempo_ops.rs`（签名桩）、`crates/unbound-daw-core/src/lib.rs`、`crates/unbound-daw-core/src/bus/{command.rs,apply.rs,conflict.rs}`；
     - `crates/unbound-daw-dsp/src/phase_vocoder.rs`（签名桩）、`crates/unbound-daw-dsp/src/time_stretch.rs`（`stretch_stereo_with_mode` 签名）、`crates/unbound-daw-dsp/src/plan/clip_compile.rs`、`crates/unbound-daw-dsp/src/lib.rs`。
   - **Wave 1A（Track A 严格独占围栏）**：
     - 允许修改/新增：`crates/unbound-daw-core/src/tempo_ops.rs`、`crates/unbound-daw-core/tests/integration/e7_track_a*`、`crates/unbound-daw-dsp/src/phase_vocoder.rs`、`crates/unbound-daw-dsp/src/time_stretch.rs`、`crates/unbound-daw-dsp/tests/integration/**`（在 `dsp/tests/integration/main.rs` 挂载 `mod e7_phase_vocoder;`）；
     - 严禁触碰：`crates/unbound-daw-core/src/{tempo_map.rs,lib.rs,bus/**}`、`crates/unbound-daw-dsp/src/{lib.rs,plan/**}`、`crates/unbound-daw-mcp/**`、`crates/unbound-daw/**`、`.github/**`、`Cargo.toml`、`Cargo.lock`。

5. **声学、确定性与写模型验收测试矩阵**：
   - `crates/unbound-daw-core/tests/integration/e7_track_a.rs`：
     1. `TempoWriteOp` 全量操作（`UpsertPoint`、`RemovePoint`、`SetCurve`、`SmoothRange`、`ReplaceAll`）的 `20.0..=300.0` BPM 边界校验与 `Tick::ZERO` 保护；
     2. `TimeSignatureWriteOp`（`UpsertPoint`、`UpsertAtBar`、`RemovePoint`、`ReplaceAll`）的小节边界对齐验证、下游冲突拒绝（`DownstreamBarAlignmentConflict`）与 `project.timebase` 同步一致性；
     3. `TempoMapWriteDiff` 与 `inverse()` 撤销/重做闭环等价性及 `TransactionBus` 事务回滚回归。
   - `crates/unbound-daw-dsp/tests/integration/e7_phase_vocoder.rs`：
     1. 覆盖正弦波、多谐波和弦与脉冲瞬态鼓点在 `0.5x`、`0.75x`、`1.0x`、`1.25x`、`2.0x` 倍率下的确定性拉伸，验证重复运行逐采样 `to_bits()` 完全一致、0 NaN / 0 Inf；
     2. 实时 `RenderKernel` 与离线 `OfflineRenderer` 端到端渲染对比：`max_abs_diff == 0.0`；
     3. 瞬态保护声学有效性断言：在周期脉冲/鼓点测试信号上验证 `TransientPhaseVocoder` 保留陡峭起始包络、无前导能量涂抹异常；
     4. `1024` 连续块（`1024 × 128` 帧）压力测试通过 `assert_no_alloc` 零堆分配验证。

## Considered Options

- **引入外部 FFT crate（如 `rustfft`）或 C/C++ FFI 拉伸库（如 Rubber Band）**：修改 `Cargo.toml` / `Cargo.lock` 会突破 Wave 1A 文件围栏并引入跨平台 SIMD 调度非确定性（不同 CPU 指令集路径可能导致浮点尾数微小漂移，破坏逐比特一致与双平台 `max_abs_diff == 0.0`）；纯 Rust 预计算旋转因子的标量 Radix-2 DIT FFT 仅需 ~90 LOC，零新增依赖且跨平台 100% 确定性。
- **直接将 `timebase::MAX_BPM_MILLI` 从 `400_000` 降为 `300_000`**：会破坏 Epoch 4 既有 `smf_warnings_and_unclosed_note_policies` 对 `400_000` 钳制的断言与历史工程兼容；采用专用 `TEMPO_WRITE_MIN_BPM_MILLI = 20_000` / `TEMPO_WRITE_MAX_BPM_MILLI = 300_000` 门禁兼顾了 Spec `#146` 的写边界与历史只读/SMF 兼容性。
- **在 `TimeSignatureWriteOp` 写入冲突拍号时自动平移后续所有拍号点**：会隐式改写用户已有小节编号与后续音符对齐关系，违反无惊喜事务原则；显式返回 `DownstreamBarAlignmentConflict { conflict_tick }` 并在 MCP/UI 层由调用方决策，语义清晰且可无损撤销。

## Consequences

- `unbound-daw-core` 具备完整的变速轨与多拍号事务写模型和确定性撤销差异结构，Wave 1B（MCP 变速/拍号工具）与 Wave 1C/Wave 2（桌面速度轨曲线 UI）可直接消费统一契约。
- `unbound-daw-dsp` 补齐 `AudioStretchMode::TransientPhaseVocoder` 纯 Rust 确定性瞬态保护相位声码器，在 0 `unsafe`、0 外部依赖、`max_abs_diff == 0.0` 与 `1024` 块 `assert_no_alloc` 零分配红线下显著提升打击乐与复合音色的变速保真度。
- 通过 Wave 0 冻结共享签名与 `clip_compile.rs` 统一分发入口，Wave 1A / 1B / 1C 得以在严格互斥围栏内零冲突并行交付。
