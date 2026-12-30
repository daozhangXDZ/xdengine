# 物体空间交叉排线 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../npr.md) · [资料来源](https://gfx.cs.princeton.edu/pubs/Praun_2001_RH/index.php)

## 接口与实现

在局部空间把顶点位置投到两组固定方向，以 `hatch_scale` 控制每单位的周期数，范围 1–512。用 `fwidth` 控制线条滤波，按明暗调节两组方向的覆盖。`hatch` 是 0–1 的整体权重。

代码入口见 [illustration.wgsl](../../../crates/xd-render/src/illustration.wgsl) · [shading.rs](../../../crates/xd-scene/src/shading.rs) · [forward.wgsl](../../../crates/xd-render/src/forward.wgsl)。

## 成本与回退

额外计算两组相位和导数，无历史纹理。亚像素时收敛到平均覆盖，不能保证所有方向上的时域稳定。强度归零移除笔触，保留色阶和轮廓。

## 验证与交接

- AC-1 比较 `hatch-origin` 与 `hatch-plain`，读取 `hatch_translation.contrast`。
- AC-2 相机目标和试片同时沿 X 平移 0.317 m，核对 `hatch_translation.drift`。旋转与遮挡仍需未来的时序实验。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/shading.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
