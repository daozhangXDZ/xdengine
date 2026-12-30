# 发束的反射与透射

状态 `experiment` · 功能族 `M04` · 场景 `gaze` · 任务 `special_surfaces`

[技术设计](design.md) · [织物对照](../anisotropy/requirements.md)

## 目标与边界

材质作者要比较发束的正面高光、背光透射与一次内反射。毛发使用朝向发梢的切线、毫米量纲的消光及可控的鳞片倾角。标准 Forward，静态非金属网格。几何按不透明轮廓覆盖，发丝之间的多次散射、透色阴影和随动模拟另立任务。

## 验收条件

- AC-1 已知切线的试片在背光下，TT 比正面更强。法向改变直径时，消光后的 TT 与 TRT 比值分别符合独立一次、二次路径求积，误差小于 0.01。R 不随吸收改变。50 µm 试片三条路径的线性直接光与独立积分的相对误差各小于 0.5%。
- AC-2 单独开启 R、TT、TRT 的线性和与三项同时开启相符。改变鳞片倾角能移动亮带。在眉睫近景，改变吸收能改变发色，权重归零恢复普通材质。
- AC-3 无方向输入、金属和数值越界在上传前失败。记录同机位的开关耗时。

## 演示与对照

[打开虹膜微距](http://127.0.0.1:8080/?scene=gaze) · [配置](../../../web/scenes/gaze.json) · [实测与限制](../../baselines/gaze.md)

选中 `lashes`，比较「浅色眉睫」「恢复微距」「关闭发丝散射」。通过 CLI 调整光学直径、吸收和倾角时，几何轮廓固定。R 为外表面反射，TT 为穿过一程，TRT 为内部反射后透出。与 `velvet` 的织物切线高光分开查看。

```sh
./xd render gaze --preset blond --out artifacts/gaze-blond.png
./xd render gaze --set /finishes/1/hair/weight=0 --out artifacts/gaze-matte.png
./xd render gaze --set '/finishes/1/hair/r_tt_trt=[0,1,0]' --out artifacts/gaze-tt.png
```
