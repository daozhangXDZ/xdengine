# 粗糙漫反射与漫射白炉

状态 `experiment` · 功能族 `M01` · 场景 `clay` · 任务 `rough_diffuse`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

让陶土、粉笔和哑光颜料在侧光、顺光及掠射角下保留各自的明暗层次。单独调节漫反射粗糙度，保留既有镜面宽度和折射率。白炉只隔离漫反射分量。

## 验收条件

- AC-1 粗糙度为零时恢复 Lambert。7 组方向与粗糙度下的 π 倍漫射 BRDF 与独立积分的相对误差小于等于 0.15% 或绝对误差小于等于 0.001。
- AC-2 单位照明下白色通道与 1 的差小于 0.001，有色方向反照率与积分的差也小于 0.001。
- AC-3 切换整组预设应保持相机与 IOR，切回 EON 后复现初始输出。

## 演示与对照

[打开 clay](http://127.0.0.1:8080/?scene=clay) · [场景配置](../../../web/scenes/clay.json)

先只将陶土瓶的粗糙度归零，再用 Lambert 预设切换三件器物。旋转查看白环内壁和瓶肩棱线。全局关闭扩展会把 IOR 一并重置。

```sh
./xd render clay --out artifacts/eon-a.png --linear artifacts/eon-a.pfm
./xd render clay --set '/finishes/0/diffuse_roughness=0' --out artifacts/eon-b.png --linear artifacts/eon-b.pfm
./xd render clay --preset lambert --out artifacts/lambert.png
./xd render clay --preset eon --set '/render/channel="diffuse_furnace"' --out artifacts/white.png --linear artifacts/white.pfm
```
