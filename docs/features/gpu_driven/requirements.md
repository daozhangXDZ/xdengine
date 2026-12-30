# GPU 实例和间接提交

状态 `baseline` · 功能族 `G02` · 场景 `sweep` · 任务 `gpu_driven`

[技术设计](design.md)

## 目标与边界

开发者要比较计算生成的实例流和直接提交，保留稳定对象编号及批次边界。

## 验收条件

- AC-1 全部可见时颜色、深度、实例编号与 CPU 一致，覆盖镜像变换。
- AC-2 零可见不绘制。容量不足或设备不支持时显式降级。

## 演示与对照

在“管线与设备”切换绘制方式，核对铜色矩阵 35 个球的物体编号和粗糙度。勾选隐藏全部实例，检查空背景和零提交。

[打开 sweep](http://127.0.0.1:8080/?scene=sweep) · [场景配置](../../../web/scenes/sweep.json)

```sh
./xd inspect sweep
./xd render sweep --set '/render/pipeline/submission="indirect"' --out artifacts/gpu.png
./xd render sweep --set '/render/pipeline/submission="indirect"' --set /render/pipeline/indirect_capacity=34 --out artifacts/fallback.png
```

[数值对照与平台范围](../../baselines/pipeline.md)
