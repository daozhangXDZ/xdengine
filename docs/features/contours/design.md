# 屏幕空间轮廓线 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../npr.md) · [资料来源](https://www.sci.utah.edu/~kpotter/Library/Papers/saito%3A1990%3ACRDS/)

## 接口与实现

`ink_width` 取 0–4，单位是渲染像素。读取解析后的覆盖、世界法线和视深，比较横纵四邻。小数半径在相邻整数采样之间插值。用检测到的边缘强度混合线性墨色 `ink`。

代码入口见 [illustration.wgsl](../../../crates/xd-render/src/illustration.wgsl) · [shading.rs](../../../crates/xd-scene/src/shading.rs) · [targets.rs](../../../crates/xd-render/src/forward/targets.rs)。

## 成本与回退

插画模式多一次合成并使用额外引导附件，约增加 48 B/像素。宽度为零时合成直接返回颜色，仍占用该通道。切换到标准模式释放资源。无跨帧历史。

## 验证与交接

- AC-1 `contour_pixels` 统计红通道降低超过 0.2 的像素。检查 `120 < N₁ < N₃ < 1500`，并比较中心和首像素。
- AC-2 `draft` 的单项对照验证差值。检查 `contour_passes` 由 1 变为 0 以及 [Web 尺寸重建](../../../scripts/smoke.mjs)。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/shading.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
