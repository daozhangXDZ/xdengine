# 涂层厚度与有色吸收

状态 `experiment` · 功能族 `M03` · 场景 `patina` · 任务 `material_layers`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

材质作者需要用同一块金属试出薄漆和厚漆。厚度只改变穿过清漆的光，保留无色界面高光。本项限于吸收层，散射、折射背景和干涉色分别验证。

## 验收条件

- AC-1 厚度为零且覆盖为 1 时仍能在黑基底上看到界面高光。覆盖为零后该高光消失。
- AC-2 给定厚度 125 µm 和 RGB 吸收系数 [6, 3, 1] mm⁻¹，正视和斜视的双程透射比与解析参考的单通道误差均小于 0.004。

## 演示与对照

[打开 patina](http://127.0.0.1:8080/?scene=patina) · [场景配置](../../../web/scenes/patina.json)

选择无色界面后依次切换 35、136、260 µm。观察漆面变深，裸露划痕和独立白色饰带仍然可辨。完整关闭材质层会同时改变其它参数。

```sh
./xd render patina --out artifacts/coat_absorption-a.png --linear artifacts/coat_absorption-a.pfm
./xd render patina --set '/finishes/0/varnish/thickness_um=0' --out artifacts/coat_absorption-b.png --linear artifacts/coat_absorption-b.pfm
./xd render patina --preset thick --out artifacts/thick.png
```
