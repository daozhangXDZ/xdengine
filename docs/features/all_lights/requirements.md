# 点光、聚光与局部投影

状态 `baseline` · 功能族 `L01` · 场景 `arcade` · 任务 `all_lights`

[技术设计](design.md)

## 目标与边界

灯光作者要逐灯设置色彩、坎德拉、位置、半径、内外锥和投影，比较方向光和局部贡献。

## 验收条件

- AC-1 在无衰减窗影响的位置距离翻倍，直射值变为四分之一。单灯可叠加且关灯还原。
- AC-2 内外锥、局部阴影、缓存命中和失效分开验证。

- AC-3 局部照度与试片底色、金属度、粗糙度无关。2 cd 白光正入射 1 m 为 2 lx，2 m 为 0.5 lx，1 m 斜入射 60° 为 1 lx。
- AC-4 按灯具 ID 在线调光保留机位与阴影缓存，非法灯具或强度不修改会话。改尺寸和设备恢复后保留强度。

## 演示与对照

在“管线与设备”选 lamp_00，将光强调到零再复位，观察天球仪的暖色高光。关闭局部阴影与首灯可见性图对照。

[打开 arcade](http://127.0.0.1:8080/?scene=arcade) · [场景配置](../../../web/scenes/arcade.json)

```sh
./xd inspect arcade
./xd render arcade --set '/render/channel="local_lux"' --out artifacts/lux.png --linear artifacts/lux.pfm
./xd render arcade --set '/render/pipeline/lights="all"' --out artifacts/all.png
./xd render arcade --set /lighting/local/0/candela=0 --out artifacts/key-off.png
./xd render arcade --set /render/pipeline/local_shadows=false --out artifacts/no-local-shadow.png
```

[数值对照与平台范围](../../baselines/pipeline.md)
