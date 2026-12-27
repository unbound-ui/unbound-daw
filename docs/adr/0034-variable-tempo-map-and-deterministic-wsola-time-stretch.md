# 0034：可变速度轨（TempoMap）、多拍号与纯 Rust 确定性 WSOLA 时间拉伸算法契约

**Status**: accepted

我们决定在 Epoch 6 Track B（Milestone `#17`，Spec Issue `#135`，对应 `A6-5 Phase 1`）中，为 `unbound-daw` 建立可变速度轨（`TempoMap`）、多拍号（`TimeSignaturePoint`）精确积分引擎以及纯 Rust、零 `unsafe`、跨平台逐字节确定性的 WSOLA（Waveform Similarity Overlap-Add）`AudioClip` 时间拉伸核心。相位声码器（Phase Vocoder）谐波/瞬态分离高级模式、桌面时间轴速度轨曲线绘制交互 UI 以及参考曲目引导智能编曲（`A6-6`）明确延后至 Epoch 7。具体确立五项架构决策：

1. **Core 层向后兼容数据模型契约（Wave 0 冻结，Schema v1 零破坏）**：
   - 在 `crates/unbound-daw-core/src/tempo_map.rs` 新增可变速度轨、多拍号与音频拉伸配置数据结构，并由 `crates/unbound-daw-core/src/lib.rs` 统一重导出：
     ```rust
     pub const MIN_AUDIO_STRETCH_RATIO: f64 = 0.5;
     pub const MAX_AUDIO_STRETCH_RATIO: f64 = 2.0;
     pub const DEFAULT_AUDIO_STRETCH_RATIO_MILLI: u32 = 1_000;
     pub const MIN_AUDIO_STRETCH_RATIO_MILLI: u32 = 500;
     pub const MAX_AUDIO_STRETCH_RATIO_MILLI: u32 = 2_000;

     #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
     #[serde(rename_all = "snake_case")]
     pub enum TempoCurve {
         #[default]
         Step,
         Linear,
     }

     #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
     pub struct TempoPoint {
         pub tick: Tick,
         pub bpm_milli: BpmMilli,
         #[serde(default)]
         pub curve: TempoCurve,
     }

     #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
     pub struct TimeSignaturePoint {
         pub tick: Tick,
         pub time_signature: TimeSignature,
     }

     #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
     #[serde(rename_all = "snake_case")]
     pub enum AudioStretchMode {
         #[default]
         Off,
         Wsola,
     }

     #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
     #[serde(transparent)]
     pub struct StretchRatioMilli(NonZeroU32);
     ```
   - `StretchRatioMilli` 采用与 `BpmMilli` 一致的整型毫倍率表示（`1_000 = 1.0x`，合法范围 `500..=2_000` 即 `0.5x..=2.0x`），实现 `Default`（返回 `1_000`）、自定义反序列化范围校验与 `as_ratio_f64(self) -> f64`，既保持 `AudioClip` 的 `Eq` 派生，又彻底消除浮点 JSON 序列化跨平台差异。
   - `TempoMap` 结构体及不变量：
     ```rust
     #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
     pub struct TempoMap {
         pub tempo_points: Vec<TempoPoint>,
         pub time_signature_points: Vec<TimeSignaturePoint>,
     }
     ```
     - 强制不变量（由 `TempoMap::validate(&self) -> Result<(), TempoMapError>` 校验）：
       1. `tempo_points` 非空且首点 `tick == Tick::ZERO`，后续点严格按 `tick` 升序排列、无重复 `tick`；
       2. `time_signature_points` 非空且首点 `tick == Tick::ZERO`，后续点严格按 `tick` 升序排列、无重复 `tick`；
       3. 每个拍号变化点 `ts_points[k].tick`（$k \ge 1$）必须严格对齐前一段拍号的小节边界：`(ts_points[k].tick - ts_points[k - 1].tick) % ts_points[k - 1].time_signature.ticks_per_bar() == 0`；
     - 提供确定性纯查询方法：`constant(timebase: Timebase) -> Self`、`new(...) -> Result<Self, TempoMapError>`、`validate(&self)`、`is_constant(&self) -> bool`、`bpm_at(&self, tick: Tick) -> f64`、`time_signature_at(&self, tick: Tick) -> TimeSignature`、`tick_to_bar_beat_tick(&self, tick: Tick) -> BarBeatTick` 与 `bar_beat_tick_to_tick(&self, pos: BarBeatTick) -> Result<Tick, TempoMapError>`。
   - **向后兼容 `Project` 与 `AudioClip` 扩展（`#[serde(default)]`）**：
     - `crates/unbound-daw-core/src/model.rs` 中 `Project` 新增 `#[serde(default)] pub tempo_map: Option<TempoMap>`，新增 `Project::effective_tempo_map(&self) -> TempoMap`（`None` 时自动回退为 `TempoMap::constant(self.timebase)`），并在 `Project::validate` 中调用 `tempo_map.validate()`；
     - `crates/unbound-daw-core/src/audio_clip.rs` 中 `AudioClip` 新增：
       - `#[serde(default)] pub stretch_mode: AudioStretchMode`
       - `#[serde(default)] pub stretch_ratio_milli: StretchRatioMilli`
       - `#[serde(default)] pub source_bpm_milli: Option<BpmMilli>`
     - 所有 Epoch 1–5 既有 Schema v1 工程 JSON 无需任何迁移脚本即可无损加载，且反序列化行为与原恒速工程完全一致。

2. **分段速度精确积分引擎 `TempoIntegrator`（`crates/unbound-daw-dsp/src/tempo.rs`，`< 600` LOC）**：
   - 在 `CompiledRenderPlan::compile_with_assets` 阶段由 `project.effective_tempo_map()` 与 `SampleRate` 预编译生成不可变 `TempoIntegrator`，缓存每段 $[T_i, T_{i+1})$ 的起始拍数 $b_i = T_i / \text{PPQ}$、起始 BPM $v_i$、结束 BPM $v_{i+1}$、曲线类型及起始累计秒数 $s_i$。
   - **恒速零偏差快路径**：当 `TempoMap::is_constant()` 为真时，`tick_to_sample` / `sample_to_tick` 直接委托 `Timebase` 的 `u128` 精确有理算术（ADR-0001），确保所有既有用例与 Epoch 1–5 恒速工程保持 **100% 逐采样零偏差**。
   - **变速解析闭式积分与单调可逆反函数**：
     - 记节拍变量 $b = \text{tick} / 960.0$，段内速度 $v(b)$ 单位为 BPM（拍/分），每拍耗时 $60 / v(b)$ 秒：
       - **`TempoCurve::Step`（分段恒定）**：
         $$\Delta t(b) = \frac{60 \cdot (b - b_0)}{v_0}, \qquad b(t) = b_0 + \frac{v_0 \cdot (t - t_0)}{60}$$
       - **`TempoCurve::Linear`（分段线性斜坡）**：设 $v(b) = v_0 + k(b - b_0)$，其中 $k = \frac{v_1 - v_0}{b_1 - b_0}$：
         - 当 $|v_1 - v_0| < 10^{-9}$ 时退化为恒定速度公式，消除 $0/0$ 奇点与数值抵消；
         - 当 $v_1 \neq v_0$ 时采用解析闭式积分与 `ln_1p` / `exp_m1` 稳定求值：
           $$\Delta t(b) = \frac{60 \cdot (b_1 - b_0)}{v_1 - v_0} \cdot \operatorname{ln\_1p}\!\left(\frac{v(b) - v_0}{v_0}\right)$$
           $$b(t) = b_0 + \frac{v_0 \cdot (b_1 - b_0)}{v_1 - v_0} \cdot \operatorname{exp\_m1}\!\left(\frac{(v_1 - v_0)(t - t_0)}{60 (b_1 - b_0)}\right)$$
     - 由于 $v(b) \in [20, 400]$ 严格为正，积分函数 $t(b)$ 严格单调递增且 $C^0$ 连续（斜坡段内部 $C^\infty$ 光滑），正反映射 `beat_to_sample` / `sample_to_beat` 与 `tick_to_sample` / `sample_to_tick` 通过二分查找段索引在 $O(\log N)$ 内完成且 **0 堆分配**。
     - `compile_track` 的 MIDI 音符调度、`AudioClip` 起止/淡入淡出采样位置、`compile_segments` 的自动化采样帧以及 `sync_bpm` LFO 瞬时速率均统一由 `TempoIntegrator` 驱动。

3. **纯 Rust 确定性 WSOLA `AudioClip` 时间拉伸算法契约（`crates/unbound-daw-dsp/src/time_stretch.rs`，`< 600` LOC）**：
   - **算法定位**：纯 Rust 实现、0 `unsafe`、0 C/C++ FFI、0 外部拉伸库依赖，支持拉伸比率 $\alpha \in [0.5, 2.0]$（$\alpha = \text{output\_duration} / \text{input\_duration}$；$\alpha > 1.0$ 为放慢拉长，$\alpha < 1.0$ 为加快缩短；当 `source_bpm_milli` 存在且未覆盖手动倍率时，可由目标速度比率确定性派生并钳制在 `[0.5, 2.0]`）。
   - **确定性超参数与周期 Hann 窗（严格 COLA）**：
     - 窗长 $N$：按采样率定标为约 `40 ms` 并强制取偶数，钳制于 `[512, 4096]`（例如 `48,000 Hz` 下 $N = 1920$，`44,100 Hz` 下 $N = 1764$）；
     - 合成步长（Synthesis Hop）：$H_s = N / 2$（固定 50% 重叠）；
     - 窗函数：周期对称 Hann 窗 $w[n] = 0.5 \cdot (1 - \cos(2\pi n / N))$，$0 \le n < N$，严格满足恒定重叠相加条件 $w[n] + w[n + H_s] \equiv 1.0$；在 $\alpha = 1.0$ 且输入有效范围内实现精确无损重建（最大绝对误差 $< 10^{-5}$）；
     - 分析步长（Analysis Hop）：$H_a = H_s / \alpha$，由确定性 `f64` 相位累加器推进理想分析位置 $p_k = \operatorname{round}(k \cdot H_a)$；
     - 波形相似度搜索半径：$\Delta_{\max} = H_s / 2$（约 `10 ms`），确保跨周期对齐而不破坏局部瞬态节奏。
   - **立体声联合相位对齐与确定性平局决胜**：
     - 上一合成帧的自然延续模板 $\text{nat}[m] = 0.5 \cdot (L[p_{k-1}^* + H_s + m] + R[p_{k-1}^* + H_s + m])$（$0 \le m < H_s$）；
     - 在候选偏移 $\delta \in [-\Delta_{\max}, +\Delta_{\max}]$（越界区间零填充钳制）上计算单声道混合信号 $x_{\text{mono}} = 0.5(L + R)$ 的归一化互相关（NCC）：
       $$\operatorname{score}(\delta) = \frac{\sum_{m=0}^{H_s - 1} \text{nat}[m] \cdot x_{\text{mono}}[p_k + \delta + m]}{\sqrt{\left(\sum \text{nat}[m]^2\right)\left(\sum x_{\text{mono}}[p_k + \delta + m]^2\right) + 10^{-12}}}$$
     - **零相位分裂约束**：左右声道严格共享同一最佳偏移 $\delta^*$ 进行加窗重叠叠加，彻底杜绝立体声像偏移或梳状滤波失真；
     - **确定性平局决胜**：搜索遍历顺序固定为距离零偏移由近及远（$\delta = 0, +1, -1, +2, -2, \dots$），仅当 `score > best_score + 1e-12` 时更新最优偏移，且全部乘加使用确定性标量 `f64` 顺序累加（不使用 SIMD 非确定规约或无序并行），确保 Linux（`x86_64-unknown-linux-gnu`）与 Windows（`x86_64-pc-windows-msvc`）双平台输出 **100% 逐字节一致**。
   - **实时零堆分配与实时/离线比特等价**：
     - 实时安全核心 `WsolaStretcher` 预先在构造期（非实时线程）完成所有工作缓冲（`hann_window`、`natural_template`、`overlap_l`、`overlap_r`、`out_ring_l`、`out_ring_r`）的固定容量分配；
     - `CompiledRenderPlan::compile_with_assets` 为每个 `AudioStretchMode::Wsola` 的 `AudioClip` 生成确定性拉伸视图/预分配流式拉伸器，`RenderKernel::process_block`（固定 `BLOCK_FRAMES = 128`）执行期间 **0 堆分配**，严格通过 1024-block `assert_no_alloc` 门禁；
     - `OfflineRenderer` 与实时 `RenderKernel` 复用完全相同的 `CompiledRenderPlan` 与 `WsolaStretcher` 算法路径，保证 **实时/离线输出 `max_abs_diff == 0.0`** 且 0 NaN / 0 Inf / 0 爆音跳变。

4. **MCP 协议最小契约扩展（零越界）**：
   - 仅在 `unbound-daw-mcp` 中提供与 `TempoMap` 相关的只读状态查询（如通过既有工程摘要资源透传当前 `tempo_map` 概览）及遵循 `TransactionBus` 事务契约的受控基础查询/透传能力（具体是否暴露新工具遵循 Wave 0 `Command` 边界，若 Wave 0 未扩展 `Command` 则仅做只读资源透传）；
   - 严禁引入任何 `A6-6`（参考曲目引导多轨智能编曲与母带 Agent 工具族）逻辑或 Schema。

5. **声学与确定性验收测试矩阵（挂载至单一 `tests/integration/main.rs`）**：
   - 在 `crates/unbound-daw-dsp/tests/integration/main.rs` 新增子模块 `mod e6_tempo_map_and_wsola;`：
     1. **`TempoMap` 单调性与可逆性**：覆盖分段 `Step`、上升/下降 `Linear` 斜坡及混合曲线，`tick_to_sample` 严格单调递增，`sample_to_tick(tick_to_sample(t))` 误差 $\le 1$ tick（浮点 `sample_to_beat(beat_to_sample(b))` 误差 $< 10^{-7}$ 拍）；
     2. **恒速等价性**：`TempoMap::constant` 与 `Timebase` 在全量测试点上产出 100% 相同的 `SampleFrame`；
     3. **多拍号小节对齐**：覆盖 `4/4 -> 3/4 -> 6/8 -> 5/4` 连续变拍号，`tick_to_bar_beat_tick` 与 `bar_beat_tick_to_tick` 互逆且拒绝非小节边界拍号点；
     4. **WSOLA 确定性与实时/离线一致性**：对正弦波、多谐波合成信号与立体声瞬态信号在 `0.75x`、`1.0x`、`1.25x`（及边界 `0.5x`、`2.0x`）下验证：
        - 实时 `RenderKernel` 与离线 `OfflineRenderer` 逐样本差值 `max_abs_diff == 0.0`；
        - 重复运行两次字节级一致（SHA-256 / 逐元素 `to_bits()` 相等）；
        - `1.0x` 拉伸输出无显著失真且长度精确；
        - 0 NaN / 0 Inf，且相邻采样最大跳变满足无爆音门禁；
        - 1024-block 连续渲染通过 `assert_no_alloc` 零堆分配断言。

## Considered Options

- **引入第三方 C/C++ 拉伸库（如 Rubber Band / SoundTouch FFI）**：直接违背全局不可妥协红线（0 `unsafe`、0 `extern`、0 C++ FFI、跨平台逐字节确定性），且增加双平台构建与许可证负担；纯 Rust 确定性 WSOLA 完全可控且零外部依赖。
- **在 Epoch 6 一步到位实现 Phase Vocoder 谐波/瞬态分离（HPSS + FFT 相位锁定）**：工程复杂度与代码量高（易超单文件 `< 600` LOC 预算且需引入复杂频域窗/延迟补偿状态机），存在拖累 `A6-2` 核心拆解与全仓回归质量的风险；按 Horizon Plan 分期落地，Epoch 6 专注确定性 WSOLA（Phase 1），Phase Vocoder 高级模式留待 Epoch 7。
- **使用 `f64` 直接存储 `AudioClip.stretch_ratio` 替代 `StretchRatioMilli`**：会破坏 `AudioClip` 既有的 `Eq` 派生，且在不同平台 JSON 序列化/反序列化时引入微小尾数格式差异；采用 `StretchRatioMilli(NonZeroU32)` 与 `BpmMilli` 风格保持完全一致，天然可哈希、可精确比较、零 NaN 风险。

## Consequences

- `unbound-daw` 首次具备完整的可变速度轨与多拍号时间基座，同时通过 `#[serde(default)]` 与恒速快路径确保所有历史 Schema v1 工程 100% 兼容且无回归。
- 纯 Rust 确定性 WSOLA 拉伸核心补齐了 `AudioClip` 变速不变调的关键能力，在 0 `unsafe`、1024-block 零堆分配与双平台逐字节一致的硬约束下为 Epoch 7 高级时间拉伸与速度轨 UI 奠定坚实基础。
