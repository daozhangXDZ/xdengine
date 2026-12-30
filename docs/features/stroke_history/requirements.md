# 笔触重投影与物体遮挡

状态 `experiment` · 功能族 `R06` · 场景 `passage` · 任务 `illustration`

[技术设计](design.md)

## 目标与边界

插画作者需要沿轨道平移、缩放与旋转时保留艇身排线，前景栅栏不应将颜色留在重新显露的表面。对照 P01 的四采样覆盖和 P04 的轮廓宽度。

## 验收条件

- AC-1 静止视角有效比例超过完整覆盖区的 95%，边缘不把背景混入笔触。
- AC-2 平移、旋转和缩放时检测遮挡，记录重现区拒绝、笔触漂移与线宽变化。
- AC-3 启用与关闭可复现，非法权重失败。开启历史时，校验须接受 2048 个实例，在设备分配前拒绝 2049 个实例。

## 演示与对照

[打开 passage](http://127.0.0.1:8080/?scene=passage) · [配置](../../../web/scenes/passage.json) · [实测与边界](../../baselines/imaging.md)

浏览器拖动相机，切到「历史有效性」并继续拖动。白色表示重用，青色表示完整覆盖但历史被舍弃，蓝色为部分覆盖。将「笔触历史」设为 0 对照。单张渲染没有上一帧。

```sh
./xd inspect passage
./xd sequence passage --fps 30 --frames 5 --orbit .62 --pan .56 --zoom -1.1 --aovs beauty,motion,object_id,reprojection --out artifacts/track
./xd sequence passage --fps 30 --frames 5 --orbit .62 --pan .56 --zoom -1.1 --set /render/stroke_history=0 --out artifacts/single
```
