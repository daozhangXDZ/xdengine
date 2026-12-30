# 水平单跳平面镜

状态 `experiment` · 功能族 `L09` · 场景 `mirror`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

展示相机底部、镜筒和球体在台面中的真实空间关系。范围为一个水平盒顶上的一次镜像视图。曲面、多镜互照与粗糙倒影另行处理。

## 验收条件

- AC-1 同一机位关闭镜面后，画面下半部的线性变化应超过上半部的五倍。
- AC-2 开启时镜像绘制次数等于主几何绘制次数，关掉镜面后归零。第二面镜子、球面镜和 GLB 镜面绑定均应被拒绝。

## 演示与对照

[打开 mirror](http://127.0.0.1:8080/?scene=mirror) · [场景配置](../../../web/scenes/mirror.json)

降低机位，检查镜头下方与球接地点。镜面权重归零后确认台面仍存在，同时检查命令返回的 `mirror_draws`。

```sh
./xd render mirror --out artifacts/mirror-a.png --linear artifacts/mirror-a.pfm
./xd render mirror --set '/finishes/0/mirror=0' --out artifacts/mirror-b.png --linear artifacts/mirror-b.pfm
```
