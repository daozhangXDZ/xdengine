# GLB 覆盖裁剪和半透明叠色

状态 `experiment` · 功能族 `M05` · 场景 `vitrail` · 任务 `special_surfaces`

[技术设计](design.md)

## 目标与边界

美术要从正反两侧核对带透明通道的平面叠色、剪纸空洞与投影。颜色以线性 sRGB 合成。按覆盖率混色不描述介质内的折射。透明面必须能按实例中心排序。

## 验收条件

- AC-1 两片不同色料的平面按深度从远到近叠放。对调提交顺序结果不变，翻到背面后顺序相反，两侧中心线性读回与独立计算相差小于 0.002。
- AC-2 镂空与实心部分的背景和阴影可区分，强制不透明恢复实体投影。切换裁剪时照片边缘不作整图逐字节比较。
- AC-3 仅在场景需要时增加透明绘制。禁止与不支持的渲染模式混用。

## 演示与对照

[打开 vitrail](http://127.0.0.1:8080/?scene=vitrail) · [配置](../../../web/scenes/vitrail.json) · [实测与边界](../../baselines/imaging.md)

观察金色镂空花盘的落影。面向背面时青橙两层的次序变化。关闭「透明度与镂空」使三片都不透明。

```sh
./xd render vitrail --out artifacts/vitrail.png
./xd render vitrail --set /camera/yaw=3.14 --out artifacts/reverse.png
./xd render vitrail --set /render/alpha_layers=false --out artifacts/solid.png
```
