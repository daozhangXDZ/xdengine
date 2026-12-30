# 机械信使步态与关节回放

状态 `baseline` · 功能族 `G08` · 场景 `crossing` · 任务 `motion_output`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

动画师在桥面上检查支撑脚打滑、摆动腿穿插和过栏杆时的遮挡。用定长骨段、关节和椭球外壳构成机械角色，手臂与腿反向摆动。实验限水平直线步行和刚性部件绑定，外部 GLB 保持静态。

## 验收条件

- AC-1 用同一输入分别按 30、60、120 Hz 推进，比较相同 tick 的根、膝、踝、球、速度与接触序列。支撑脚固定，腿长保持不变，首尾姿态可静止。
- AC-2 显示用相邻快照插值，离屏输出完整 tick，插值不影响后续求解。检查视图、深度、影子及重放清零。
- AC-3 拒绝未开启物理、非 Forward 和无效桥面引用，原有球阵列可继续回放。

## 演示与对照

[定位第 196 步](http://127.0.0.1:8080/?scene=crossing&tick=196) · [场景配置](../../../web/scenes/crossing.json) · [实测](../../baselines/crossing.md)

比较起始、跨步、挡板碎裂和收步。浏览器可拖动「定位物理步」，按「播放过桥」从头开始。

```sh
./xd render crossing --out artifacts/start.png
./xd render crossing --tick 196 --out artifacts/stride.png
./xd render crossing --tick 196 --set /motion=null --out artifacts/legacy.png
./xd sequence crossing --tick 192 --fps 60 --frames 3 --aovs beauty,depth_meters,motion --out artifacts/stride
```
