# 网格实例与参数矩阵 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../architecture.md)

## 接口与实现

`geometry.spheres` 和 `geometry.blocks` 按网格类型打包。每实例携带模型变换、逆转置法线基、材质和参数。批次复用一份索引网格。顶点流读取实例属性，片元按需查询材质行。

代码入口见 [forward.rs](../../../crates/xd-render/src/forward.rs) · [forward.wgsl](../../../crates/xd-render/src/forward.wgsl)。

## 成本与回退

增加实例只增加相应实例数据与光栅工作。`opaque_draws` 不含阴影和显示，不能等同于一帧的所有绘制。超出场景实例上限直接拒绝，不截断。

## 验证与交接

- AC-1 在 `sweep` 检查统计项，并对比切换通道前后的绘制数。
- AC-2 浏览器 `probe().sweep` 在同一排七处取样，测试遍历整个序列。外观检查不要用合成亮度代替粗糙度通道。

[验证代码](../../../scripts/smoke.mjs) · [实测记录](../../baselines/m1.md) · [接口契约](../../agent-api.md)

用 `make check` 验证接口和单元测试，`make gpu-test` 与 `make smoke` 分别覆盖原生读回和浏览器交互。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
