# 瓦片与三维分簇照明

状态 `baseline` · 功能族 `L02` · 场景 `arcade` · 任务 `forward_plus`

[技术设计](design.md)

## 目标与边界

美术与引擎开发者要在密集灯光下切换全灯、Forward+ 和对数深度分簇，检查透明层和溢出。

## 验收条件

- AC-1 0、1、64、256、1024 灯与全灯参照没有遗漏，报告分区长度与像素误差。
- AC-2 容量不足时仅超容区回退全灯，保留远处和跨近面的灯。

## 演示与对照

在“管线与设备”切换全灯、Forward+ 和三维分簇。在灯表视图把每格容量调到 1，红色区域表示走全灯。合成视图应保持亮度。

[打开 arcade](http://127.0.0.1:8080/?scene=arcade) · [场景配置](../../../web/scenes/arcade.json)

```sh
./xd inspect arcade
./xd render arcade --set '/render/pipeline/lights="clustered"' --out artifacts/grid.png
./xd render arcade --audit on --set '/render/pipeline/lights="tiled"' --out artifacts/tiles.png
./xd render arcade --audit on --set /render/pipeline/capacity=1 --set '/render/channel="light_count"' --out artifacts/overflow.png
```

[数值对照与平台范围](../../baselines/pipeline.md)
