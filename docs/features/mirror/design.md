# 水平单跳平面镜 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../architecture.md) · [资料来源](https://dev.epicgames.com/documentation/unreal-engine/planar-reflections?application_version=4.27)

## 接口与实现

程序盒的 `finish` 指向含 `mirror` 权重的材质行。由盒顶高度计算镜像相机，翻转正反面判定并裁剪镜后几何。主视图按像素位置从镜像 HDR 结果取色，与本地响应混合。

代码入口见 [targets.rs](../../../crates/xd-render/src/forward/targets.rs) · [forward.rs](../../../crates/xd-render/src/forward.rs) · [forward.wgsl](../../../crates/xd-render/src/forward.wgsl)。

## 成本与回退

增加一次几何绘制和镜像目标，复用深度及阴影资源。镜内无递归反射与扩散。权重从正值跨到 0 需重新加载。未绑定时使用占位纹理并跳过镜像绘制。

## 验证与交接

- AC-1 PFM 为自底向上排列，比较前后半段的绝对差。人工检查镜中相机底部，排除单纯改变地面色调。
- AC-2 核对 `mirror_draws`、`opaque_draws`，并查 [配置测试](../../../crates/xd-lab/tests/commands.rs) 对多镜及不支持绑定的错误处理。

[验证代码](../../../scripts/check-materials.py) · [实测记录](../../baselines/materials.md) · [接口契约](../../agent-api.md)

运行 `make gpu-test`，在线性读回中检查 `artifacts/material-checks/checks.json`。`make smoke` 用于浏览器交互回归。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
