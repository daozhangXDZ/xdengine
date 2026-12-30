# 分屏、字幕与视频回放

状态 `baseline` · 功能族 `X03` · 场景 `crossing` · 任务 `motion_output`

[技术设计](design.md)

## 目标与边界

在浏览器检查同步双视图、2D 叠加和逐帧字幕。覆盖 X01、X02 的裁切、层次与字体回退。

## 验收条件

- AC-1 两路图像等比显示，换帧不交错，暂停后时间不动。
- AC-2 能加载本地视频，损坏文件回退，缩放后能看到中文与双向字幕。

## 演示与对照

[打开 crossing](http://127.0.0.1:8080/?scene=crossing) · [配置](../../../web/scenes/crossing.json) · [实测与边界](../../baselines/imaging.md)

运行 `make serve` 后打开[离屏回放](http://127.0.0.1:8080/review.html)，切换左右眼或并排，跳转触球或破板，暂停后逐帧观察。可修改字幕、隐藏轨迹、更换本地影片或打开序列目录。

```sh
./xd inspect crossing
./xd sequence crossing --tick 168 --frames 18 --ipd-mm 64 --out artifacts/to-review
make movie
```
