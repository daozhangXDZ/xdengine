# 绒光与边缘染色 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../materials.md) · [资料来源](https://fpsunflower.github.io/ckulla/data/s2017_pbs_imageworks_sheen.pdf)

## 接口与实现

`sheen` 为线性 RGB，`sheen_roughness` 为 0–1，默认为 0.55。Charlie 分布与简化可见性求直接绒光，环境用方向反照率拟合。底层响应按最大通道权重衰减。页面从初始颜色保留归一化色调。

代码入口见 [finish.wgsl](../../../crates/xd-render/src/finish.wgsl) · [forward.wgsl](../../../crates/xd-render/src/forward.wgsl) · [lab.js](../../../web/lab.js)。

## 成本与回退

额外求幂和拟合项，无几何扩增。RGB 全零跳过绒光。通道越界由 CPU 拒绝。拟合无法表达独立毛丝透射或飞散纤维。

## 验证与交接

- AC-1 `velvet` 的 `/finishes/0/sheen=[0,0,0]` 记录只关闭绒光的误差，人工确认纹理仍在。
- AC-2 [交互检查](../../../scripts/smoke.mjs) 验证置零、切换和返回。还原时人工确认输出色相与 `[1,0.28,0.37]` 一致。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/materials.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
