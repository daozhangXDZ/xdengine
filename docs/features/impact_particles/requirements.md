# 碰撞粒子与定种子回放

状态 `baseline` · 功能族 `V04` · 场景 `crossing` · 任务 `motion_output`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

特效开发者用定种子粒子显示脚击球和球击中挡板的位置、方向与强度。粒子采用不透明细小网格，由 CPU 求解，仅作视觉提示。

## 验收条件

- AC-1 接触前没有粒子，接触后出现有寿命的粒子。多次播放同一输入，位置、数量与方向一致。粒子池有上限，停步后可清空。
- AC-2 关闭粒子或改变种子不改变刚体事件、球和姿态。不同种子应能改变可见轨迹。

## 演示与对照

[定位第 196 步](http://127.0.0.1:8080/?scene=crossing&tick=196) · [场景配置](../../../web/scenes/crossing.json) · [实测](../../baselines/crossing.md)

在「冲击粒子上限」设为 0，重新定位到撞击后，对比脚边细小碎屑和保留的六块刚体。改 seed 可更换轨迹。

```sh
./xd render crossing --tick 196 --out artifacts/chips.png
./xd render crossing --tick 196 --set /motion/particles=0 --out artifacts/no-chips.png
./xd render crossing --tick 196 --set /motion/seed=9 --out artifacts/new-seed.png
```
