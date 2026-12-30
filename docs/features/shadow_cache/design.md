# 方向光阴影复用与按需绘制 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../performance.md)

## 接口与实现

场景使用 1024² 方向光深度图。光源投影与球心是缓存判定依据。相机绕固定目标转动不改变灯光投影。页面仅在交互、动画或采样未结束时继续调度。

代码入口见 [forward.rs](../../../crates/xd-render/src/forward.rs) · [lab.js](../../../web/lab.js)。

## 成本与回退

复用时省去阴影绘制，仍保留深度纹理。更换投影、物体移动或重建会话后重新绘制。新增动态几何时要把新的遮挡物变化纳入失效条件。

## 验证与交接

- AC-1 用 `XD_BENCH=1 make smoke` 检查 `idleSubmits=0`。相机输入后比较 `shadow_frames` 和法线图，确认画面确实更新。
- AC-2 浏览器等到 `idle()`，检查 `physics_ticks>120` 且 `shadow_frames>10`。后续静止期用提交次数核对。

[验证代码](../../../scripts/smoke.mjs) · [实测记录](../../baselines/m1.md) · [接口契约](../../agent-api.md)

用 `make check` 验证接口和单元测试，`make gpu-test` 与 `make smoke` 分别覆盖原生读回和浏览器交互。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
