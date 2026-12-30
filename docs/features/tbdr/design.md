# 多重采样附件保存策略 · 设计

[需求与验收](requirements.md) · [方案对照](../../pipeline.md)

## 接口与实现

根据后续读取决定 StoreOp。已解析的四采样源和不再使用的深度可丢弃。

[附件编码](../../../crates/xd-render/src/forward/targets.rs)始终清除主深度与颜色。若源有独立解析目标且不再读取，discard 路径允许丢弃该源。扩散在后续通道读取逐样本材质编号，主多采样源必须 Store。描边采样解析后的颜色和引导图。镜像、历史与可读回 HDR 均保留。

## 成本与回退

[逻辑统计](../../../crates/xd-render/src/forward/graph.rs)按视图记录多采样深度 16 B/像素和每个可丢弃颜色附件 32 B/像素。retain 的可丢弃计入量为零。WebGPU 无外存实际读写计数，external_memory_traffic_bytes 为 null。手机持续负载与片上计数仍待实机复核。

逻辑字节与硬件流量分列，缺少硬件带宽计数时只报告前者。

## 验证与交接

- AC-1 在普通、历史和扩散场景逐通道读回。
- AC-2 核对保留条件、逻辑字节和帧时。

[原生验证](../../../scripts/check-pipeline.py) · [Web 交互](../../../scripts/smoke.mjs) · [实测](../../baselines/pipeline.md)
