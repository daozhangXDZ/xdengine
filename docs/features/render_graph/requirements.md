# 帧图调度与资源寿命

状态 `baseline` · 功能族 `R02` · 场景 `wax` · 任务 `render_graph`

[技术设计](design.md)

## 目标与边界

渲染开发者要从输出反查通道依赖，核对镜面、扩散、轮廓、历史和缓存投影。

## 验收条件

- AC-1 固定与图调度的 PFM 等价。能定位资源版本、生产者和最后消费者。
- AC-2 非法反馈、环、缺少生产者和跨代资源必须失败。

## 演示与对照

在“管线与设备”切换固定顺序与帧图。蜡材质的分离扩散应保持，检查通道序列中 Horizontal 与 Vertical 的顺序。

[打开 wax](http://127.0.0.1:8080/?scene=wax) · [场景配置](../../../web/scenes/wax.json)

```sh
./xd inspect wax
./xd render wax --set '/render/pipeline/schedule="graph"' --out artifacts/wax.png
./xd render wax --set '/render/pipeline/schedule="fixed"' --linear artifacts/fixed.pfm --out artifacts/fixed.png
```

[数值对照与平台范围](../../baselines/pipeline.md)
