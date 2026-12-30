# 单膜虹彩干涉 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../materials.md) · [资料来源](https://belcour.github.io/blog/research/publication/2017/05/01/brdf-thin-film.html)

## 接口与实现

`iridescence` 为 0–1 的混合权重，`film_ior` 取 1–3，`film_nm` 取 0–2000 nm。由折射角求往返光程差，拟合颜色匹配函数并累加两阶干涉项。方向光和光箱使用各自的余弦。零附近以 0–4 nm 平滑接回基底。

代码入口见 [finish.wgsl](../../../crates/xd-render/src/finish.wgsl) · [forward.wgsl](../../../crates/xd-render/src/forward.wgsl)。

## 成本与回退

消耗额外的三角与指数运算，无贴图和新通道。超范围的膜厚报错。关干涉或把膜厚设为 0 走基础 Fresnel。该膜厚以纳米计，与吸收涂层的微米参数分开。

## 验证与交接

- AC-1 `film` 记录 `film_nm=285` 和 `iridescence=0` 各自相对于原图的差。
- AC-2 检查 `film-zero` 与 `ior-15` 两张测试输出。用 [Web 回归](../../../scripts/smoke.mjs) 验证负膜厚被拒绝且保留先前值。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/materials.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
