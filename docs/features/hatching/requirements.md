# 物体空间交叉排线

状态 `experiment` · 功能族 `M01` · 场景 `ink` · 任务 `illustration`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

插画作者希望暗部排线能随物体移动，缩小时不过度闪烁。首版检验静态网格上的平移稳定性，不覆盖蒙皮变形或跨帧笔触跟踪。

## 验收条件

- AC-1 开启排线后，背光白试片与无排线图的平均差大于 0.002。
- AC-2 物体和镜头同向等量平移后，保持其相对位置，图像平均差小于 0.0002。

## 演示与对照

[打开 ink](http://127.0.0.1:8080/?scene=ink) · [场景配置](../../../web/scenes/ink.json)

查看船腹和尾鳍阴影，保持轮廓宽度不变。关闭排线后应仍能辨认色阶边界。

```sh
./xd render ink --out artifacts/hatching-a.png --linear artifacts/hatching-a.pfm
./xd render ink --set '/render/shading/hatch=0' --out artifacts/hatching-b.png --linear artifacts/hatching-b.pfm
```
