# 薄片背光透射

状态 `experiment` · 功能族 `M04` · 场景 `amber` · 任务 `special_surfaces`

[技术设计](design.md) · [功能索引](../README.md) · [可见面扩散对照](../subsurface/design.md)

## 目标与边界

材质作者要在逆光下比较相同蜡片的颜色、厚度和外部遮挡。用一盏方向灯照亮平面薄片，给出均匀厚度与 RGB 消光系数。改变背光透射时，正面直射和镜面高光保持原样。旧场景缺省关闭。

仅支持标准 Forward 的平面介质 GLB 和薄盒的两个宽面。薄片仍遮住背景，向其他物体投下不透明阴影。不含折射背景、闭合网格厚度估算、嵌套介质或皮肤多层散射。

## 验收条件

比较曝光前线性直接光。在同一机位扣除透射权重为零的对照，取远离轮廓和阴影边界的区域均值。

- AC-1 正背光、相同色料和光强下，厚度为 0.5、1、2 mm 的三个区域透光量严格递减。设消光系数为 ln(2) mm⁻¹ 时，2 mm 与 1 mm 的净透光比应为 0.50 ± 0.01。
- AC-2 不透明挡板投影覆盖薄片的一半。完全遮挡区的净透射不得超过未遮挡同厚区的 1%。移开挡板后恢复。
- AC-3 将透射权重置零或省略新字段，旧蜡器画面的线性平均绝对差小于 10⁻⁵。负厚度和不支持的组合应在上传前失败。
- AC-4 Web 与原生均能在固定机位调节厚度，导出并回放配置。同尺寸下记录开关两组的原生 P95、浏览器帧间隔与额外资源。

## 演示与对照

[打开琥珀光屏](http://127.0.0.1:8080/?scene=amber) · [场景](../../../web/scenes/amber.json) · [实测与对照图](../../baselines/amber.md)

在画面下切换「关闭透射」「等厚 1 mm」「厚度阶梯」。观察屏后枝叶投影与三片亮度。选择「半幅遮挡」再「移开挡板」，上部保持明亮，下部先暗后亮。选择 middle 调节厚度，再导出 JSON。切到直接光可以排除环境光。另用[彩蜡浮雕](http://127.0.0.1:8080/?scene=wax)检查旧版可见面扩散。

```sh
./xd render amber --preset steps --out artifacts/amber.png --linear artifacts/amber.pfm
./xd render amber --set /finishes/0/thin_transmission/weight=0 --out artifacts/amber-left-off.png
./xd render amber --preset opaque --out artifacts/amber-opaque.png
./xd render amber --set /geometry/blocks/0/center/1=0.82 --out artifacts/amber-blocked.png
./xd render amber --set /finishes/1/thin_transmission/thickness_mm=3 --out artifacts/amber-thick.png
```

单独关闭左片只改第一行。整组对照用 `opaque` 保留 IOR，重置三片权重与厚度用 `steps`。演示采用有色消光，AC-1 的等通道试片由测试脚本单独生成。
