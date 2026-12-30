# 分层投影贴花

状态 `experiment` · 功能族 `M06` · 场景 `orbis` · 任务 `special_surfaces`

[技术设计](design.md) · [介质对照](../nested_dielectric/requirements.md)

## 目标与边界

美术需要把刻度、色块和局部反光印到指定物体，检查交叠区域，并且在玻璃反射和折射中看到图案。每层限定接收图元、投影盒、朝向和图案。改变观察角度时，印刷位置随物体保持固定。支持解析参考路径的球和轴对齐盒，不接收任意网格、外部图像和动画。

## 验收条件

- AC-1 两个半透明色块按声明顺序叠加，线性基础色及逆序对照与 CPU 按覆盖率计算的结果相差小于 0.001。逐层置零后露出原色。
- AC-2 只改变法线或粗糙度时，其余通道保持不变。倒向投影、投影深度外以及未绑定的邻物体不着色。非法投影参数在上传前失败。
- AC-3 玻璃上的实心油墨遮住背景，镂空部分保留折射。关闭全部贴花后仍可检查介质。旧场景不申请贴花资源。

## 演示与对照

[打开晶潮标本](http://127.0.0.1:8080/?scene=orbis) · [场景](../../../web/scenes/orbis.json) · [实测与对照图](../../baselines/optics.md)

关闭「投影贴花」时，球面和地面的刻度、底座图案、墙上的日轮和条纹一起消失。重新开启后切到贴花覆盖诊断，检查图形边缘和背面。单独把第 25 行的覆盖率归零，只移除左球的刻度。

```sh
./xd render orbis --set '/render/channel="albedo"' --out artifacts/orbis-print.png
./xd render orbis --set '/optics/probe="coverage"' --out artifacts/orbis-coverage.png
./xd render orbis --set /optics/decals/24/opacity=0 --out artifacts/orbis-no-ticks.png
./xd render orbis --set /optics/decals_enabled=false --out artifacts/orbis-unprinted.png
```
