# 0001：双时基正交分离与整数有理数精确换算

**Status**: accepted

我们决定将音乐时基与物理采样时基在 `unbound-daw-core` 中正交分离：音乐时基采用固定 `PPQ = 960` 的整数类型（`Tick(u64)`、`TickDelta(i64)`、`TickDuration(NonZeroU64)`），物理时基采用 `SampleFrame(u64)` 与 `SampleRate(NonZeroU32)`，速度采用定点千分之一拍 `BpmMilli(NonZeroU32)`（显式范围 `20_000..=400_000`），拍号分母采用封闭枚举 `BeatUnit`（`1 / 2 / 4 / 8 / 16`）；所有 `Tick ↔ SampleFrame` 换算统一以 `u128` 整数有理数公式 `ticks * 60_000 * sample_rate / (960 * bpm_milli)` 执行并检查溢出，区间统一采用半开区间 `[start, end)`，且必须显式传入 `RoundingMode::{Floor, Nearest, Ceil}`。这样做是为了彻底消除长工程循环与切片中的浮点累积漂移，保证相邻 Clip 边界在离线与实时双路径下零 1-sample 缝隙或重叠，并从类型层杜绝零采样率、零时长与非法拍号。

## Considered Options

- **浮点拍数/秒数与浮点 BPM**：实现简单，但在长工程循环、切片与跨平台构建下必然产生累积漂移，破坏 `Eq`/`Ord` 确定性与边界零缝隙契约。
- **工程级可变 PPQ**：灵活性更高，但 Epoch 1 无跨工程不同 PPQ 的真实需求，会徒增换算与序列化契约复杂度。

## Consequences

- `E1-audio-dsp-engine` 与 `E1-ui-shell-visual` 共享完全确定、零漂移的换算原语，无需在各自层重复处理取整歧义。
- Epoch 1 仅锁定工程级恒定 `BpmMilli` 与恒定 `TimeSignature`；分段变速 `TempoMap`、变速斜坡与高阶连音（如 7/9/11 连音）精度演进保留在 `Timebase` 扩展接口之后并沉淀至 `Living Fog of War`。
