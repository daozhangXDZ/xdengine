# 清漆与金属基底的独立法线 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../architecture.md) · [资料来源](https://dev.epicgames.com/documentation/en-us/unreal-engine/using-dual-normals-with-clear-coat-in-unreal-engine)

## 接口与实现

顶层从 `varnish.texture` 指向的 GLB 内嵌图像 RG 解码 XY，再重建正向 Z。底层从 `normalTexture` 取得完整向量。CPU 将两组旋转的正余弦预乘强度，打包进 `axes`。片元分别变换 XY、归一化并处理背面。底层额外保留 glTF 法线强度。

代码入口见 [surface.wgsl](../../../crates/xd-render/src/surface.wgsl) · [forward.wgsl](../../../crates/xd-render/src/forward.wgsl) · [finish.rs](../../../crates/xd-render/src/forward/finish.rs) · [finish.rs](../../../crates/xd-scene/src/finish.rs)。

## 成本与回退

显式梯度采样顶层线性图。已有切线优先，缺少时使用位置与 UV 偏导。无有效切线时沿网格法线。旋转以 rad 输入，范围 ±6.284，默认零。强度为 0–2，默认 1。更换图像需重新加载，轴向和强度可热调。

## 验证与交接

- AC-1 读取 `layer_normal` 与 `layer_coat_normal` 两组交叉差值，分别查 `base_rotation` 与 `rotation`。
- AC-2 用 [命令测试](../../../crates/xd-lab/tests/commands.rs) 验证无底图和越界索引。用 [浏览器测试](../../../scripts/smoke.mjs) 检查热切换贴图失败后保留旧图和厚度。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/layers.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
