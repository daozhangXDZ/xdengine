# 刚体固定步与实例同步 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../architecture.md)

## 接口与实现

`xd-physics` 按 1/120 s 步长推进 Rapier，保留上一完整区间的平移。宿主按余量在显示快照上插值，实例缓冲消费快照。离屏 `--tick` 不插值。

代码入口见 [lib.rs](../../../crates/xd-physics/src/lib.rs) · [lib.rs](../../../crates/xd-lab/src/lib.rs)。

## 成本与回退

每帧处理的追赶时间限制为八个步长。长时间暂停会丢弃超额积压。无效时间差不推进。休眠后停止持续更新，只在下一次输入时唤醒。

## 验证与交接

- AC-1 [命令测试](../../../crates/xd-lab/tests/commands.rs) 检查固定 tick，[页面检查](../../../scripts/smoke.mjs) 验证起跳与重置。另按需求命令核对 36 步样例。
- AC-2 `step_budget_survives_resuming_tab`、`interpolation_does_not_feed_back_into_physics` 和 `flight_bounce_and_sleep` 分别覆盖补步、插值和回弹休眠。

[验证代码](../../../crates/xd-physics/src/lib.rs) · [实测记录](../../baselines/m1.md) · [接口契约](../../agent-api.md)

用 `make check` 验证接口和单元测试，`make gpu-test` 与 `make smoke` 分别覆盖原生读回和浏览器交互。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
