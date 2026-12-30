# 闭合玻璃与嵌套介质

状态 `experiment` · 功能族 `M05` · 场景 `orbis` · 任务 `special_surfaces`

[技术设计](design.md) · [贴花对照](../projected_decals/requirements.md)

## 目标与边界

材质作者需要能区分曲面折射、界面反射和介质内染色。以米为单位输入闭合球、轴对齐盒及其包含关系，在原生与 Web 共用的静态参考路径检查玻璃、液体和气泡。相机可以在介质内。对任意相交的介质、物理运动和 GLB 明确报错。保留不透明路径和可独立关闭的染色、折射对照。

这里的折射率是相对空气的单个实数，RGB 吸收由作者给定。边界光滑、内部均匀。偏振、色散、粗糙折射、散射和波动光学不在本实验范围内。

## 验收条件

- AC-1 法向入射折射率 1.5 的玻璃，界面反射率为 0.04 ± 0.0001。斜射的折射方向与独立 CPU 计算一致，介质内超过临界角时全反射。
- AC-2 对空气 → 玻璃 → 液体 → 玻璃 → 空气的平行层，逐段检验界面透射与 RGB 指数吸收，线性绝对误差小于 0.001。交换介质声明顺序不改变结果。关闭吸收时保留界面效应。
- AC-3 光滑无吸收试片置于恒定白环境，足够深的反射和透射路径合计接近 1。折射、吸收与关闭全部光学的同机位输出可观测地区别。改变曝光和显示平滑不改变 PFM。
- AC-4 非法绑定、非有限量、非严格嵌套、错误路径和越界值上传前失败。旧展台保留原不透明表现。记录相同输入的开销和历史失效条件。

## 演示与对照

勾选「介质 2 · 纯水吸收」可以把默认染色介质切换到三个波长的纯水系数，再取消恢复加载时的值。该对照只替换吸收，不修改折射率、灯光和贴花。见[纯水光程测试](../../baselines/imaging.md)。

[打开晶潮标本](http://127.0.0.1:8080/?scene=orbis) · [场景](../../../web/scenes/orbis.json) · [实测与对照图](../../baselines/optics.md)

关闭「界面折射」后左球背后的条纹变直。只关「介质吸收」时两球失去染色，仍然折射。分别调节介质 1 和 2 的折射率，旋转看气泡边缘和背景折射。选择「介质诊断」检查菲涅尔、折射方向或透过率。选回合成后对照焦散采样与直线阴影。整块光学配置置空可恢复不透明底材。

```sh
./xd render orbis --out artifacts/orbis.png --linear artifacts/orbis.pfm
./xd render orbis --set /optics/refraction=false --out artifacts/orbis-matched.png
./xd render orbis --set /optics/absorption=false --out artifacts/orbis-clear.png
./xd render orbis --set /optics=null --out artifacts/orbis-opaque.png
```
