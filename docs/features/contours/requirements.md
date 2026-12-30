# 屏幕空间轮廓线

状态 `experiment` · 功能族 `P04` · 场景 `draft` · 任务 `illustration`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

希望把技术插图中的外缘和棱线画清楚，并能调整线宽。跟踪依据是几何覆盖、法线和深度差，同深度同法线的相邻物体不保证被区分。

## 验收条件

- AC-1 101 × 101 试片把采样半径从 1 调到 3 后，变暗的边缘像素数增加。中心和远背景保持原值。
- AC-2 零宽度应去掉轮廓，同时保留可热调资源。切回标准着色后轮廓通道数归零。

## 演示与对照

[打开 draft](http://127.0.0.1:8080/?scene=draft) · [场景配置](../../../web/scenes/draft.json)

看相机镜筒外圈、机身拐角及底边。第二条命令只去掉轮廓，仍保留排线。第三条移除整套插画着色。

```sh
./xd render draft --out artifacts/contours-a.png --linear artifacts/contours-a.pfm
./xd render draft --set '/render/shading/ink_width=0' --out artifacts/contours-b.png --linear artifacts/contours-b.pfm
./xd render draft --set '/render/shading={"model":"standard"}' --out artifacts/standard.png
```
