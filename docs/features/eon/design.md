# 粗糙漫反射与漫射白炉 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../shading-models.md) · [资料来源](https://jcgt.org/published/0014/01/06/paper.pdf)

## 接口与实现

`diffuse_roughness` 默认 0，范围 0–1。非纯金属且参数大于零时求 EON 的单次和多次漫射。光源方向使用 BRDF，均匀光用方向反照率。通过损失项约去共同的小粗糙度因子，并有理化掠射角处的除法。`diffuse_furnace` 乘非金属比例，绕过镜面、实际灯光和涂层。

代码入口见 [surface.wgsl](../../../crates/xd-render/src/surface.wgsl) · [forward.wgsl](../../../crates/xd-render/src/forward.wgsl) · [finish.rs](../../../crates/xd-scene/src/finish.rs)。

## 成本与回退

在标准 Forward 材质表中求解析式，增加三角函数与算术，不占用 GGX 查找表或新附件。粗糙度归零走原有 Lambert。程序天空用均匀光近似，完整材质仍需单独检验联合能量。

## 验证与交接

- AC-1 `eon_reference` 以 96 个余弦和 96 个方位角样本积分，再积出平均反照率。用有色试片减去黑片消除镜面。对调光线与观察方向检查互易性。
- AC-2 对照 `eon[].furnace` 和 `integral`，线性试片为 [1, 0.45, 0.11]。记录最大通道误差。
- AC-3 检查 `clay.preset_eon` 小于 10⁻⁶，`preset_lambert` 大于 0.0001。用 [浏览器回放](../../../scripts/smoke.mjs) 比较切回后的配置和画面。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/layers.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
