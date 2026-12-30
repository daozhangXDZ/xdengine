# Gooch 冷暖制图 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../npr.md) · [资料来源](https://users.cs.northwestern.edu/~ago820/SIG98/abstract.html)

## 接口与实现

`illustration` 的 `tone=gooch` 使用有符号余弦和阴影可见性求插值参数。冷、暖两端分别为 `cool+0.26×base` 和 `warm+0.72×base`，在 0.13–0.82 间平滑插值。输入色为线性 RGB，每通道 0–1。

代码入口见 [illustration.wgsl](../../../crates/xd-render/src/illustration.wgsl) · [shading.rs](../../../crates/xd-scene/src/shading.rs)。

## 成本与回退

沿用插画引导图与最终轮廓通道。热改端点不增加绘制。色阶参数在连续模式下不起作用。颜色越界拒绝更新，切回 `standard` 可移除插画附件。

## 验证与交接

- AC-1 检查 `draft` 的 `cool`、`warm` 和 `tone` 三项开关，各自的平均绝对差都应大于 10⁻⁵。
- AC-2 `backlit_card.gooch` 对照标量插值，令 `t=0.25`，每通道偏差小于 0.001。与阶梯分支比较，避免错误截断负余弦。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/shading.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
