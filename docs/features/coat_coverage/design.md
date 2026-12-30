# 清漆覆盖与露底 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../shading-models.md) · [资料来源](https://academysoftwarefoundation.github.io/OpenPBR/index.html)

## 接口与实现

`varnish` 存在时，`coat` 为 0–1 的全局覆盖率。局部面积 `c = coat × mix(1, B, map_strength)`。B 来自线性贴图。对已着色的底层应用 `1−c+cW` 权重，顶层反射乘 `c`。直接混合粗糙度会改变两边的高光宽度。

代码入口见 [forward.wgsl](../../../crates/xd-render/src/forward.wgsl) · [finish.rs](../../../crates/xd-scene/src/finish.rs)。

## 成本与回退

与顶层法线共用一次纹理采样。无图时使用均匀覆盖。缺 UV 或图像索引越界由场景校验拒绝。`coat=0` 仍可能读取纹理。测整套扩展开销时另用 `render.finishes=false`。

## 验证与交接

- AC-1 `varnish` 记录正视和斜视两组试片。比较 `partial` 与 `(bare+absorbing)/2`，避免对显示编码后的 PNG 求平均。
- AC-2 `layer_coverage` 比较厚度修改与遮罩修改。前者的平均绝对差须低于 10⁻⁶，后者须大于 10⁻⁵。检查零覆盖黑基底的红通道小于 0.0001。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/layers.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
