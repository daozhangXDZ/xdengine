# Gooch 冷暖制图

状态 `experiment` · 功能族 `M01` · 场景 `draft` · 任务 `illustration`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

技术插图需要区分背光曲面之间的朝向，即使直接照明较弱也能辨识镜筒和机身。按冷暖渐变呈现，不承诺物理测光一致性。

## 验收条件

- AC-1 切换为色阶时，镜筒和机身的连续过渡应变成离散色带。单独改动冷端或暖端均应改变结果。
- AC-2 负向余弦仍影响颜色。无排线、无轮廓的白色试片在余弦 −0.5 时符合预期的冷暖插值。

## 演示与对照

[打开 draft](http://127.0.0.1:8080/?scene=draft) · [场景配置](../../../web/scenes/draft.json)

对照相机左侧背光边缘和朝向光源的顶面。测量冷端影响时保持 `tone=gooch`，只改 `cool`。

```sh
./xd render draft --out artifacts/gooch-a.png --linear artifacts/gooch-a.pfm
./xd render draft --set '/render/shading/tone="cel"' --out artifacts/gooch-b.png --linear artifacts/gooch-b.pfm
```
