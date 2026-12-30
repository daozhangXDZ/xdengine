# 日照、体积雾云与波面

状态 `experiment` · 功能族 `V01` · 场景 `headland` · 任务 `motion_output`

[技术设计](design.md)

## 目标与边界

环境美术按指定时间复现太阳、云层、海面反射和空气透射。覆盖 V02、V03、V05，限定为解析海面和程序密度场。

## 验收条件

- AC-1 日照随方向变动，开启雾后远处对比度降低。
- AC-2 采样时间一致时波高与画面均可回放，云层、波浪可以独立关闭。

## 演示与对照

[打开 headland](http://127.0.0.1:8080/?scene=headland) · [配置](../../../web/scenes/headland.json) · [实测与边界](../../baselines/imaging.md)

调整「环境时间」或 `window.xd.time(17.5)`，用 `window.xd.waterHeight(0,0)` 读取原点高度。云层步数设为 0 停止积分，波幅设为 0 检查平面反光。

```sh
./xd render headland --out artifacts/sea.png
./xd render headland --set /render/environment/cloud_steps=0 --out artifacts/clear.png
./xd render headland --set /render/environment=null --out artifacts/studio-light.png
./xd sequence headland --frames 30 --fps 30 --out artifacts/sea
```
