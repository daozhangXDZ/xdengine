# 解析场景的渐进参考图 · 技术设计

[需求与验收](requirements.md) · [原理与约束](../../architecture.md)

## 接口与实现

`render.path=reference` 选择解析相交路径。输入不超过 32 个解析图元。每次采样读上一张历史、写下一张。相机、场景和视图参与历史比较，曝光与显示滤波在输出端生效。

代码入口见 [lib.rs](../../../crates/xd-render/src/lib.rs) · [studio.wgsl](../../../crates/xd-render/src/studio.wgsl)。

## 成本与回退

两张 RGBA32Float 历史共 32 B/像素。尺寸变化重建历史，运动持续时无法积累足够样本。实时浏览默认使用 Forward，导出时按实际历史格式从 32 位浮点提取 RGB 均值，略去图元号。

## 验证与交接

- AC-3 对照固定采样数两档曝光的 PFM，检查所有像素有限，曝光只影响 PNG。

- AC-1 [浏览器检查](../../../scripts/smoke.mjs) 等待 `idle()` 再读取 `samples`。固定 512 次采样的原生参照另用 `make capture`。
- AC-2 `history_tracks_geometry_camera_and_view_but_not_exposure` 覆盖历史条件。用 `./xd validate camera --set '/render/path="reference"'` 检查非零退出。

[验证代码](../../../crates/xd-render/src/lib.rs) · [实测记录](../../baselines/m0.md) · [接口契约](../../agent-api.md)

用 `make check` 验证接口和单元测试，`make gpu-test` 与 `make smoke` 分别覆盖原生读回和浏览器交互。记录覆盖 Apple M4 Pro 上的 Metal 和 Chromium WebGPU。真机移动端尚未验证。
