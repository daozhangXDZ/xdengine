# 清漆与金属基底的独立法线

状态 `experiment` · 功能族 `M03` · 场景 `patina` · 任务 `material_layers`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

同一表面需要同时呈现轻微起伏的漆面和有方向的基底纹路。美术可以单独旋转或缩放两组扰动。本期共用 UV0 和切线基，不支持两套纹理变换。

## 验收条件

- AC-1 独立旋转一层至 2.5 rad，该层法线图的平均绝对变化大于 10⁻⁵，另一层小于 10⁻⁶。
- AC-2 顶层法线强度归零时保留底纹。引用不存在的图像或无底图时设置底层旋转必须报错。

## 演示与对照

[打开 patina](http://127.0.0.1:8080/?scene=patina) · [场景配置](../../../web/scenes/patina.json)

在法线和漆面法线通道之间切换。只变更其中一组旋转，检查另一组的反射纹理方向。第二条命令只取消顶层扰动。

```sh
./xd render patina --out artifacts/dual_normals-a.png --linear artifacts/dual_normals-a.pfm
./xd render patina --set '/finishes/0/varnish/normal_scale=0' --out artifacts/dual_normals-b.png --linear artifacts/dual_normals-b.pfm
./xd render patina --set '/render/channel="coat_normal"' --out artifacts/top-normal.png
```
