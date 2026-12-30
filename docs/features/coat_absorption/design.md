# 涂层厚度与有色吸收 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../shading-models.md) · [资料来源](https://www.pbr-book.org/4ed/Volume_Scattering/Transmittance)

## 接口与实现

`varnish.thickness_um` 取 0–1000，转为毫米再乘 A 遮罩。`absorption_per_mm` 为三通道 0–100，默认零。固定折射率 1.5，以 Snell 定律求入层和出层的折射角。两程光程合计 `D = d(1/cos θᵢ′ + 1/cos θₒ′)`。每通道乘 `exp(−σₐD)` 和两次界面透射因子。顶层反射独立计算。

代码入口见 [surface.wgsl](../../../crates/xd-render/src/surface.wgsl) · [forward.wgsl](../../../crates/xd-render/src/forward.wgsl) · [finish.rs](../../../crates/xd-render/src/forward/finish.rs)。

## 成本与回退

沿用同一主绘制。方向光和光箱分别求衰减，光箱入射余弦用 2/3 近似。缺少贴图时使用均匀厚度，缺少 `varnish` 时保留旧清漆。层间反弹和方向重映射会带来额外代价，留给后续分层参照。

## 验证与交接

- AC-1 从 `varnish[0].interface` 读正视黑试片，红通道需大于 0.01。比较覆盖为零的读回与厚度为零的读回。
- AC-2 同角度对有色试片减去黑片，再取吸收层与无色层的比。正视参考约为 [0.22313, 0.47237, 0.77880]。另测观察与入射余弦 0.35 和 0.7，避免只验证法向光程。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/layers.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
