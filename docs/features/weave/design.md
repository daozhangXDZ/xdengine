# 平纹经纬与微法线 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../materials.md) · [资料来源](https://www.cs.cornell.edu/~srm/publications/TOG12-cloth.html)

## 接口与实现

`weave` 为 0–1 的权重，`threads` 取 1–4096 个单元每 UV。根据网格奇偶交换经纬主轴，以局部脊线扰动法线，调制基色并重建切线。用 UV 导数过滤细节，避免屏幕分辨率低时保留完整对比度。

代码入口见 [forward.wgsl](../../../crates/xd-render/src/forward.wgsl) · [finish.rs](../../../crates/xd-scene/src/finish.rs)。

## 成本与回退

在原片元中计算，不增加顶点、纹理和历史。开启要求可用 UV0。`weave=0` 跳过织纹分支，保留独立绒光和各向异性。

## 验证与交接

- AC-1 查看 `velvet` 的 `/finishes/2/weave=0` 差值。用法线图确认扰动位置，以物体外缘检查轮廓。
- AC-2 远景衰减人工检查。用 `./xd validate velvet --set /finishes/2/threads=0` 验证非零退出，另检查无 UV 绑定的失败分支。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/materials.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
