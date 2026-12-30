# 单层清漆高光 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../materials.md) · [资料来源](https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0/Khronos/KHR_materials_clearcoat)

## 接口与实现

`coat` 与 `coat_roughness` 的范围均为 0–1，默认值分别为 0 和 0.14。几何法线上的 GGX 瓣使用独立宽度，粗糙度下限 0.065。Schlick 使用固定 F₀ 0.04，按反射权重衰减底层后加顶层。该模型保留历史配置。

代码入口见 [forward.wgsl](../../../crates/xd-render/src/forward.wgsl) · [finish.rs](../../../crates/xd-scene/src/finish.rs)。

## 成本与回退

增加一次直接光瓣和合成模式的光箱计算，无新纹理。`coat=0` 跳过该瓣。需要漆厚或独立贴图时显式添加 `varnish`，不能从旧权重推算膜厚。

## 验证与交接

- AC-1 `lacquer` 的清漆单项关闭在原分辨率下须有大于 10⁻⁵ 的平均绝对差。检查闪片仍可见。
- AC-2 人工比较 0.106 与 0.42 两张的高光带宽。原配置的[回归数据](../../baselines/layers/legacy.json)用于核对兼容性，带宽尚无自动量测。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/materials.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
