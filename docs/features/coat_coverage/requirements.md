# 清漆覆盖与露底

状态 `experiment` · 功能族 `M03` · 场景 `patina` · 任务 `material_layers`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

车漆作者要在单一车身上绘制擦痕，让局部露出金属。只改变清漆存在的面积，保留基底法线和漆层厚度。这里不挖空几何，也不改变物体轮廓。

## 验收条件

- AC-1 同一试片覆盖率为 0、0.5、1 时，中间值的线性颜色与两端平均值每通道相差小于 0.001。
- AC-2 厚度归零时覆盖图不变。关闭覆盖后，表面回到保留底层法线的金属。

## 演示与对照

[打开 patina](http://127.0.0.1:8080/?scene=patina) · [场景配置](../../../web/scenes/patina.json)

查看前轮与车门附近的划痕。先在合成通道切换裸金属，再用覆盖率通道确认划痕形状。不要关闭整张材质表，以免连底层旋转一起重置。

```sh
./xd render patina --out artifacts/coat_coverage-a.png --linear artifacts/coat_coverage-a.pfm
./xd render patina --set '/finishes/0/coat=0' --out artifacts/coat_coverage-b.png --linear artifacts/coat_coverage-b.pfm
./xd render patina --set '/render/channel="coverage"' --out artifacts/coat-mask.png
```
