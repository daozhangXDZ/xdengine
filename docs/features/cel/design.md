# 插画色阶 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../npr.md) · [资料来源](https://markmark.net/npar/npar2000_lake_et_al.pdf)

## 接口与实现

`render.shading` 的 `model` 为 `illustration`，`tone` 为 `cel`。`bands` 取 2–8。将可见正向光照和负向余弦组合，按阶数离散化，使用窄平滑区缓和边缘，最后叠加局部高光。

代码入口见 [illustration.wgsl](../../../crates/xd-render/src/illustration.wgsl) · [shading.rs](../../../crates/xd-scene/src/shading.rs)。

## 成本与回退

色阶修改只更新帧常量。插画路径还占用法线与深度引导图，不能与扩展材质表共用。改 `tone` 保留附件，改 `model` 需要重建。缺少插画配置时使用默认标准着色。

## 验证与交接

- AC-1 `ink` 的 `bands=5` 与默认值的平均差应大于 10⁻⁵。[非法阶数测试](../../../crates/xd-lab/tests/commands.rs)检查参数边界。
- AC-2 `backlit_card.cel` 与冷色加 [0.22, 0.25, 0.34] 的各通道差小于 0.001。`ink` 的法线与直接光与标准模式差小于 10⁻⁵。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/shading.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
