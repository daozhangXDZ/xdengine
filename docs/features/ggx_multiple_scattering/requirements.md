# 粗糙金属的多次散射补偿

状态 `experiment` · 功能族 `M01` · 场景 `alloy`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

材质作者需要区分粗糙金属单次反射的能量损失与环境亮度不足。引入独立白炉和补偿开关。本项限于各向同性 GGX。

## 验收条件

- AC-1 白色金属的 3 个粗糙度和 3 个视角组合，单次反射与独立积分之差小于 0.004，补偿后白炉与 1 之差小于 0.001。
- AC-2 交换光照和观察方向后，恢复的多次散射 BRDF 差小于 0.001。关闭补偿后仍可查看单次反射。

## 演示与对照

[打开 alloy](http://127.0.0.1:8080/?scene=alloy) · [场景配置](../../../web/scenes/alloy.json)

对比前排有色棋子和后排白色棋子。两张常规照明对照之外，还要在白炉开关保持打开时单独切换补偿。

```sh
./xd render alloy --out artifacts/ggx_multiple_scattering-a.png --linear artifacts/ggx_multiple_scattering-a.pfm
./xd render alloy --set '/render/shading/multiple_scattering=false' --out artifacts/ggx_multiple_scattering-b.png --linear artifacts/ggx_multiple_scattering-b.pfm
./xd render alloy --set /render/shading/furnace=true --out artifacts/furnace-on.png
./xd render alloy --set /render/shading/furnace=true --set /render/shading/multiple_scattering=false --out artifacts/furnace-off.png
```
