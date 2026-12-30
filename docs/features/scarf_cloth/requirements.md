# 随步态摆动的围巾

状态 `baseline` · 功能族 `V06` · 场景 `crossing` · 任务 `motion_output`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

动画师检查随领口移动的围巾在加速、迎风和停下时的惯性。布条单向跟随角色，不向刚体施力。实验只处理围巾，不提供通用衣物、自碰撞或撕裂。

## 验收条件

- AC-1 约束根部始终贴合领口，节点和尺寸有限，过桥期间保持有界伸长，停步后可结束调度。
- AC-2 关闭布料求解后的围巾姿态可作对照，切换布料和风速不改变球体接触事件或关节结果。

## 演示与对照

[定位第 196 步](http://127.0.0.1:8080/?scene=crossing&tick=196) · [场景配置](../../../web/scenes/crossing.json) · [实测](../../baselines/crossing.md)

切换「围巾模拟」后定位同一步，对照围巾下垂与自由端横摆。调低风速仍有步态惯性。

```sh
./xd render crossing --tick 196 --out artifacts/cloth.png
./xd render crossing --tick 196 --set /motion/cloth=false --out artifacts/pinned.png
./xd render crossing --tick 196 --set /motion/wind_mps=0 --out artifacts/calm.png
```
