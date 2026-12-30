# 介质折射率与法向反射

状态 `experiment` · 功能族 `M01` · 场景 `wax`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

材质作者希望只调一个介质的反光强度，不修改基础颜色。覆盖空气到无吸收介质的表面反射，金属继续使用基础色。折射背景和复数折射率不在本项内。

## 验收条件

- AC-1 黑介质正入射时，将 IOR 从 1.5 改为 2.5，高光比值应与两次 F₀ 之比相差小于 0.01。
- AC-2 把玫瑰蜡的 IOR 恢复到 1.5 会改变高光，扩散长度和另外两件蜡器的配置保持原值。

## 演示与对照

[打开 wax](http://127.0.0.1:8080/?scene=wax) · [场景配置](../../../web/scenes/wax.json)

选择 `rose`，看亮侧的镜面高光。原始折射率为 1.42。第二条命令保持扩散开启，只调折射率。

```sh
./xd render wax --out artifacts/ior-a.png --linear artifacts/ior-a.pfm
./xd render wax --set '/finishes/0/ior=1.5' --out artifacts/ior-b.png --linear artifacts/ior-b.pfm
```
