# 切线方向与各向异性高光

状态 `experiment` · 功能族 `M03` · 场景 `velvet`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

缎面作者需要按纤维方向拉伸高光，在保持材质颜色和光源不变时旋转主轴。本项限于切线空间的表面反射。

## 验收条件

- AC-1 将中间金色布面各向异性从 0.78 调到 0，画面平均线性差大于 10⁻⁵。
- AC-2 在直接光下旋转主轴，观察金色布面的亮斑方向变化。没有 UV0 的 GLB 开启此项时必须报告绑定错误。

## 演示与对照

[打开 velvet](http://127.0.0.1:8080/?scene=velvet) · [场景配置](../../../web/scenes/velvet.json)

选择 `marigold`。实验室的旋转角同时影响经纬基，单独评判高光方向时将经纬强度设为 0，再比较两个旋转角。

```sh
./xd render velvet --out artifacts/anisotropy-a.png --linear artifacts/anisotropy-a.pfm
./xd render velvet --set '/finishes/1/anisotropy=0' --out artifacts/anisotropy-b.png --linear artifacts/anisotropy-b.pfm
```
