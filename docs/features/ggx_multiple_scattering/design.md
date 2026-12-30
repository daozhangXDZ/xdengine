# 粗糙金属的多次散射补偿 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../shading-models.md) · [资料来源](https://blog.selfshadow.com/2018/06/04/multi-faceted-part-2/)

## 接口与实现

`render.shading.model=ggx` 时用 `multiple_scattering` 选择补偿，`furnace` 在合成视图指定单位入射。构建时对方向余弦和粗糙度预积分。片元通过表内插值取方向与平均反照率，将损失能量按平均 Fresnel 着色并构造互易补偿瓣。

代码入口见 [build.rs](../../../crates/xd-render/build.rs) · [energy.wgsl](../../../crates/xd-render/src/energy.wgsl) · [forward.wgsl](../../../crates/xd-render/src/forward.wgsl)。

## 成本与回退

49 × 49 组 vec4 共 38,416 B，主通道直接读表。关闭补偿保留表供单次环境反射使用。切换 `standard` 释放该表。该实验要求 Forward 和空材质扩展表，不能与分层涂漆一起启用。

## 验证与交接

- AC-1 核对 `white_furnace` 九组、`furnace_color` 有色片。独立 192 × 192 立体角积分防止只看补偿结果而遗漏错误表值。
- AC-2 `reciprocal_brdf` 比较两次直接光增量除以入射余弦后的结果。另核对两种状态下的 `ggx_lut_bytes`。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/shading.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
