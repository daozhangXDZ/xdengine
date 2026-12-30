# 切线方向与各向异性高光 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../materials.md) · [资料来源](https://jcgt.org/published/0003/02/03/)

## 接口与实现

`anisotropy` 范围 0–1，`rotation` 取 ±6.284 rad。将半程向量投到切线基，用 `y=r²` 和 `x=mix(y,1,s²)` 控制两轴宽度。切线绕法线旋转，方向光用各向异性 Smith 遮蔽。

代码入口见 [finish.wgsl](../../../crates/xd-render/src/finish.wgsl) · [forward.wgsl](../../../crates/xd-render/src/forward.wgsl)。

## 成本与回退

方向光增加切线基变换。环境用中心和两侧三个方向近似，不做各向异性预积分。零强度恢复各向同性 GGX，但仍应保留其它需要切线的项。

## 验证与交接

- AC-1 查 `velvet` 中 `/finishes/1/anisotropy=0` 的单项差并在同机位放大中幅。
- AC-2 用 `direct`、`weave=0` 比较旋转 0 与 1.57 rad。该方向检查为人工检查。检查 [模型约束](../../../crates/xd-scene/src/finish.rs) 的 `TEXCOORD_0` 分支。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/materials.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
