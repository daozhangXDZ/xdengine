# 多重采样附件保存策略

状态 `baseline` · 功能族 `X06` · 场景 `ink` · 任务 `tbdr`

[技术设计](design.md)

## 目标与边界

性能工程师要对照显式保存和可丢弃附件的输出及成本。

## 验收条件

- AC-1 颜色、深度、轮廓与扩散在两种策略下等价。
- AC-2 逐样本读取的附件和跨帧历史必须保留。报告逻辑字节与设备实测。

## 演示与对照

在“管线与设备”切换附件保留方式，检查线条、蜡材质和镜像没有变化。以逻辑字节和帧时分别判断代价。

[打开 ink](http://127.0.0.1:8080/?scene=ink) · [场景配置](../../../web/scenes/ink.json)

```sh
./xd inspect ink
./xd render ink --set '/render/pipeline/store="retain"' --out artifacts/store.png
./xd render ink --set '/render/pipeline/store="discard"' --out artifacts/discard.png --linear artifacts/discard.pfm
```

[数值对照与平台范围](../../baselines/pipeline.md)
