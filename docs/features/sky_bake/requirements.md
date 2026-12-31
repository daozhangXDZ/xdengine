# 静态天空光烘焙

状态 `baseline` · 功能族 `L05` · 场景 `atrium` · 任务 `light_probe`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

灯光作者需要可独立导出和核对的世界空间辐照度。取上一阶段的 RGB 天空和静态盒体，可选仅遮挡或增加一次漫反弹。保留 9 项低成本和 18 项高精度两档。方向光、局部灯和镜面反射继续独立求值。没有动态反弹或绝对光度校准。

## 验收条件

- AC-1 恒定入射下无遮挡试片的辐照度相对 πL 误差小于 1%。对无限平面近似和有色反射面检查遮挡与一次反弹的方向及尺度。保持世界光向不变，补偿全景旋转后，掠射白墙的反弹变化小于 0.002。
- AC-2 只替换全局漫射项。开关探针时直接光与环境镜面保持不变。导出包含位置、有效性、遮挡几何和世界空间系数，改变光源方向后重烘焙。
- AC-3 拒绝超限网格、非法页、动态墙体与不支持的组合。缺少 HDR 时沿用环境光降级行为。
- AC-4 对两张实拍全景的无遮挡正视方向，与全图积分比较，9 项最大通道相对误差低于 10%，18 项低于 4%。128 与 512 条射线的通道差低于 0.005。

## 演示与对照

在[向光双室](http://127.0.0.1:8080/?scene=atrium&tick=120)切换方向精度和一次漫反弹。[场景](../../../web/scenes/atrium.json)默认 18 项，每点 512 条射线。用 `./xd bake atrium` 导出探针。以 `/render/ibl/probes/bounce=false` 对照一次反弹。

```sh
./xd inspect atrium
./xd bake atrium > artifacts/atrium-sh.json
./xd render atrium --set /render/ibl/probes/bounce=false --out artifacts/sky-only.png
```
