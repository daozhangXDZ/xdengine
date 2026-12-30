# 表皮吸收与双瓣高光

状态 `experiment` · 功能族 `M04` · 场景 `gaze` · 任务 `special_surfaces`

[技术设计](design.md) · [可见面扩散](../subsurface/requirements.md)

## 目标与边界

材质作者需要分别改变表皮色素、表面窄高光及真皮漫射扩散。使用真实尺度的眼睑近景，固定机位比较，不改变眉睫几何。仅限标准 Forward 的非金属材质。输入色为扩散层的线性反照率，色素吸收使用三个波段估算，结果不能用来推断个人肤色、组织性质或真实光谱。

## 验收条件

- AC-1 同机位平面试片上，0.06 mm 表皮按色素体积分数增加时蓝光衰减快于红光。法向直接光比值与独立 CPU 双程吸收公式的绝对误差小于 0.005。
- AC-2 同一表面增加窄瓣权重，中心峰值提高且偏离高光时降低。扩散仅影响漫射。近景有可见色素差异，权重归零与删除专用层的线性差小于 0.00001。
- AC-3 范围错误、金属及冲突组合在上传前拒绝。记录同机位开关耗时与附件开销。

## 演示与对照

[打开虹膜微距](http://127.0.0.1:8080/?scene=gaze) · [配置](../../../web/scenes/gaze.json) · [实测与限制](../../baselines/gaze.md)

选中 `eyelids`，调节表皮色素和油脂。比较「增多表皮色素」「恢复微距」「关闭表皮」，保持原有扩散、真皮纹理与 IOR。单独将扩散归零需要重载。普通蜡器仍可用 `./xd inspect wax` 查看。

```sh
./xd render gaze --preset tan --out artifacts/gaze-tan.png
./xd render gaze --set /finishes/0/skin/weight=0 --out artifacts/gaze-plain.png
./xd render gaze --set /finishes/0/subsurface=0 --out artifacts/gaze-local.png
```
