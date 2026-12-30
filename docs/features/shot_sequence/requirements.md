# 双视图、线性分层和影片输出

状态 `baseline` · 功能族 `X05` · 场景 `crossing` · 任务 `motion_output`

[技术设计](design.md)

## 目标与边界

技术美术需要按 30、60、120 帧导出逐帧同步的单眼或平行双眼序列，检查 R05、X04 的视差与 P05 的亮度。真实头显、显示器和交换链须另测。

## 验收条件

- AC-1 相同 tick 两眼的模拟相同，远近视差方向相反，垂直视差小于半个像素。
- AC-2 帧号连续，三档输出同 tick 姿态一致，动态对象有速度且第一帧清零。
- AC-3 输出色卡可区分线性、SDR 及 PQ，超出量程时限幅。

## 演示与对照

[打开 crossing](http://127.0.0.1:8080/?scene=crossing) · [配置](../../../web/scenes/crossing.json) · [实测与边界](../../baselines/imaging.md)

运行后用[影片回放](http://127.0.0.1:8080/review.html)选择导出目录。省略眼距或给 0 输出单眼。省略白点输出 SDR 与未映射的线性值。

```sh
./xd render crossing --tick 196 --out artifacts/hit.png
./xd sequence crossing --tick 168 --frames 36 --fps 60 --ipd-mm 64 --pq-white 203 --aovs beauty,normal,depth_meters,object_id,motion --out artifacts/shot
```
