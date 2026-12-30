# 双界面角膜与虹膜视差

状态 `experiment` · 功能族 `M04` · 场景 `gaze` · 任务 `special_surfaces`

[技术设计](design.md) · [介质反射对照](../ior/requirements.md)

## 目标与边界

角色作者要在微距下观察凸面反射和位于角膜后的虹膜，能改变瞳孔直径、关闭折射与绕行比较。支持标准 Forward 中按约定映射的角膜球冠。只追踪到虹膜平面，不显示任意背景，不模拟晶状体、视网膜、连续泪膜或临床光学成像。

## 验收条件

- AC-1 正视与偏转时，瞳孔左右边界和独立双界面 Snell 追踪预测的误差均不超过 2 像素。向相反方向转动时，折射相对贴图的视差方向反转。
- AC-2 从 3.6 mm 改到 6 mm，正视瞳孔显著扩大，表面法线不变。权重归零与删除专用层的线性差小于 0.00001。
- AC-3 缺失所需贴图、错误映射或数值越界时拒绝，失交时保持有限。记录同机位开关耗时。

## 演示与对照

[打开虹膜微距](http://127.0.0.1:8080/?scene=gaze) · [配置](../../../web/scenes/gaze.json) · [实测与限制](../../baselines/gaze.md)

选中 `iris`，从「恢复微距」切到「瞳孔 6 mm」，观察黑色瞳孔扩大，镜面亮点仍在球冠上。保持斜视，切换「关闭折射」检查虹膜相对角膜的位置。使用基础色通道可排除表面高光。

```sh
./xd render gaze --preset dilated --out artifacts/gaze-dilated.png
./xd render gaze --set /camera/yaw=0.34 --out artifacts/gaze-side.png
./xd render gaze --set /camera/yaw=0.34 --set /finishes/2/cornea/weight=0 --out artifacts/gaze-flat.png
```
