# 程序金属闪片 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../materials.md) · [资料来源](https://www.johannes-guenther.net/carpaint/carpaint.pdf)

## 接口与实现

`flakes` 范围 0–1，`flake_density` 为每单位 UV 的 1–4096 个单元。由单元坐标生成稳定方向，用切线基扰动法线并求局部高光。根据 UV 屏幕导数估计一个像素跨越的单元数，越过足迹区间后淡出。

代码入口见 [finish.wgsl](../../../crates/xd-render/src/finish.wgsl) · [forward.wgsl](../../../crates/xd-render/src/forward.wgsl)。

## 成本与回退

无需独立纹理或历史。高密度会提早触发淡出，避免用增加密度换远景亮度。无 UV0 的 GLB 禁止开启，零权重恢复无闪片反射。

## 验证与交接

- AC-1 读取 `lacquer` 中 `/finishes/0/flakes=0` 的差值。人工核对清漆未随闪片一起消失。
- AC-2 比较 `half_size_flake_delta` 和原尺寸差值。该检查只覆盖两档尺寸，连续运动下的闪烁仍需时序测试。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/materials.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
