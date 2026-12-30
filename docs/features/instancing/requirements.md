# 网格实例与参数矩阵

状态 `baseline` · 功能族 `G02` · 场景 `sweep`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

美术需要在同一灯箱比较多档金属度和粗糙度，避免为每个球单独提交一次绘制。此项限于网格与实例数据共享。

## 验收条件

- AC-1 矩阵场景的 35 个球和两个盒共 37 个实例，主几何绘制仅 2 次。
- AC-2 粗糙度视图中一排七个球从左到右严格变亮。切回合成时几何位置保持不变。

## 演示与对照

[打开 sweep](http://127.0.0.1:8080/?scene=sweep) · [场景配置](../../../web/scenes/sweep.json)

对比矩阵合成与粗糙度通道，检查两次命令返回的 `instances` 和 `opaque_draws`。

```sh
./xd render sweep --out artifacts/instancing-a.png --linear artifacts/instancing-a.pfm
./xd render sweep --set '/render/channel="roughness"' --out artifacts/instancing-b.png --linear artifacts/instancing-b.pfm
```
