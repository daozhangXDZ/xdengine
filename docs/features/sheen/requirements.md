# 绒光与边缘染色

状态 `experiment` · 功能族 `M04` · 场景 `velvet`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

让酒红绒面在掠射观察下有可调的纤维反光。绒光颜色可以独立于基色设置。本项不生成毛丝几何。

## 验收条件

- AC-1 将酒红布的 RGB 绒光置零后，平均线性差大于 10⁻⁵，仍保留平纹细节。
- AC-2 通过滑杆把强度拉到零，再切换材质并返回，零值仍可见且可以调回原色。

## 演示与对照

[打开 velvet](http://127.0.0.1:8080/?scene=velvet) · [场景配置](../../../web/scenes/velvet.json)

选中 `wine`，沿暗部褶皱的侧缘观察。保持经纬、相机和直接光固定，仅降低绒光。

```sh
./xd render velvet --out artifacts/sheen-a.png --linear artifacts/sheen-a.pfm
./xd render velvet --set '/finishes/0/sheen=[0,0,0]' --out artifacts/sheen-b.png --linear artifacts/sheen-b.pfm
```
