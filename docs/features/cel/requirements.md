# 插画色阶

状态 `experiment` · 功能族 `M01` · 场景 `ink` · 任务 `illustration`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

插画作者希望用可数的明暗带组织艇身形体，同时保留舷窗和高光。色阶只作用于合成视图，直接光与法线仍提供分析数据。

## 验收条件

- AC-1 从 3 阶改到 5 阶，艇身色带应变化。设置 1 阶时校验失败，保留上次有效状态。
- AC-2 关闭排线和描边的白试片在入射余弦 −0.5 时落到冷端。切到 Gooch 后可见连续过渡。

## 演示与对照

[打开 ink](http://127.0.0.1:8080/?scene=ink) · [场景配置](../../../web/scenes/ink.json)

对比艇身和舷窗。第一组只切着色方式，第三张保持阶梯着色，仅变更阶数。

```sh
./xd render ink --out artifacts/cel-a.png --linear artifacts/cel-a.pfm
./xd render ink --set '/render/shading/tone="gooch"' --out artifacts/cel-b.png --linear artifacts/cel-b.pfm
./xd render ink --set /render/shading/bands=5 --out artifacts/five-bands.png
```
