# 静态 GLB 与材质输入 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../architecture.md)

## 接口与实现

`model` 为相邻 GLB 文件名。CPU 解析访问器、节点变换和内嵌 PNG/JPEG，整理成网格和实例。基础色按 sRGB 解码，金属粗糙度和法线纹理走线性采样。负缩放通过实例手性修正。

代码入口见 [import.rs](../../../crates/xd-scene/src/import.rs) · [forward.rs](../../../crates/xd-render/src/forward.rs)。

## 成本与回退

贴图和几何在载入阶段上传。按图像索引和解码空间复用纹理。缺法线图回退到网格法线。不支持的必需扩展须报错，切换资产重新加载。

## 验证与交接

- AC-1 在 `xd-scene` 的导入测试核对图像与图元数量。[页面检查](../../../scripts/smoke.mjs) 对暖色外壳采样，红与蓝码值之差应大于 60。
- AC-2 使用导入模块的变异 GLB 测试核对错误原因。CLI `inspect` 和 `validate` 均走同一解析器。
- AC-3 [分层输出回归](../../../scripts/check-imaging.py) 生成小索引和大索引 GLB，比较颜色与过滤。每张纹理的采样器按地址、缩小、放大、mip 策略缓存，缺省使用重复和三线性。

[验证代码](../../../crates/xd-scene/src/import.rs) · [实测记录](../../baselines/m1.md) · [接口契约](../../agent-api.md)

用 `make check` 验证接口和单元测试，`make gpu-test` 与 `make smoke` 分别覆盖原生读回和浏览器交互。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
