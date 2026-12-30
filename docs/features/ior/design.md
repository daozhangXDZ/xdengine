# 介质折射率与法向反射 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../materials.md) · [资料来源](https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0/Khronos/KHR_materials_ior)

## 接口与实现

`finishes[].ior` 为 1–3 的无量纲值，默认为 1.5。由 CPU 在材质行编码时算出 `F₀=((η−1)/(η+1))²`，着色时在 F₀ 与基色间按金属度插值。把折射率放在材质行使同名图元共享一次换算。

代码入口见 [finish.rs](../../../crates/xd-render/src/forward/finish.rs) · [forward.wgsl](../../../crates/xd-render/src/forward.wgsl)。

## 成本与回退

修改只写一个表行，无需换管线。超界输入在场景校验时拒绝。金属度为 1 时由基色决定 F₀，不能用纯金属来检验标量 IOR。

## 验证与交接

- AC-1 `fresnel_ratio` 读取黑介质中央的直接光，固定粗糙度、入射角和曝光。理论比值约 4.59184。
- AC-2 用 `wax` 中的单项覆盖检查线性平均绝对差大于 10⁻⁵。分别 `inspect` 两份配置，核对其余材质及 `diffusion_mm`。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/materials.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
