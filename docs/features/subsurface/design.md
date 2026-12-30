# 屏幕空间次表面扩散 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../subsurface-research.md) · [资料来源](https://www.iryoku.com/separable-sss/)

## 接口与实现

`subsurface` 为 0–1 的漫射分配权重。`diffusion_mm` 为 RGB 扩散长度，每项 0.001–1000 mm。预计算七组对称采样权重，在两个轴上各做 13 点过滤。只分离漫射，逐样本核对材质行并按深度差抑制跨物体串色。

代码入口见 [diffusion.wgsl](../../../crates/xd-render/src/diffusion.wgsl) · [finish.rs](../../../crates/xd-render/src/forward/finish.rs) · [targets.rs](../../../crates/xd-render/src/forward/targets.rs)。

## 成本与回退

需额外多采样和中间附件，增量约 48 B/像素。过滤半径限于 80 px。扩散开关跨越零值时重建会话。全关后回到局部反射。长度是滤波参数，不能直接作为传输平均自由程。

## 验证与交接

- AC-1 读 `terminator_rgb` 和无扩散对照，以试片中心偏移四像素定位暗侧。
- AC-2 用 `metal_diffusion_delta` 检查金属，用 `mixed_edge_rgb` 检查剖面交界。跨像素轮廓的误差不能靠整图平均判断。
- AC-3 读两次 `stats.raster.diffusion_passes`。额外由 [组合回归](../../../scripts/smoke.mjs) 检查镜面和扩散共同存在时的重设尺寸。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/materials.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
