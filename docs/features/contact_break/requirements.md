# 物理接触与挡板碎裂

状态 `baseline` · 功能族 `V07` · 场景 `crossing` · 任务 `motion_output`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

玩法开发者需要用同一组输入复现脚推球、球撞击挡板、碎块落地。接触记录可离屏复查。限单块预分割挡板，物理代理按场景配置绑定。

## 验收条件

- AC-1 实际接触事件带步号、稳定的对象标识、世界接触点、单位法线和正冲量。移走球不产生脚击球和对应碎裂，暂停期间不新增事件。
- AC-2 默认场景在球击中挡板时碎裂一次，旧碰撞体移除，碎块由动力学求解。提高阈值后保留接触且挡板不破碎。
- AC-3 角色移出画面不影响物理结算，重新播放恢复初态。

## 演示与对照

[定位第 196 步](http://127.0.0.1:8080/?scene=crossing&tick=196) · [场景配置](../../../web/scenes/crossing.json) · [实测](../../baselines/crossing.md)

定位到第 179 步附近检查橙色挡板。调大冲量阈值后仍能查到碰撞，挡板保持完整。把球移到另一侧可得到未命中的对照。

```sh
./xd render crossing --tick 196 --out artifacts/broken.png
./xd render crossing --tick 196 --set /motion/fracture_impulse=1000 --out artifacts/intact.png
./xd render crossing --tick 196 --set /geometry/spheres/0/center/2=-0.58 --out artifacts/miss.png
```
