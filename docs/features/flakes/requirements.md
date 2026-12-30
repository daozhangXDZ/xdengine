# 程序金属闪片

状态 `experiment` · 功能族 `M03` · 场景 `lacquer`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

车漆特写要能看到离散反光，缩小时细小亮点应逐步淡出。只处理表面闪片，不拟合实测闪点统计或面光源分布。

## 验收条件

- AC-1 在 960 × 600 下单独取消闪片，平均线性差大于 10⁻⁵。清漆亮带仍保留。
- AC-2 同一视角缩至 480 × 300 后，闪片开关的平均绝对差小于原尺寸。

## 演示与对照

[打开 lacquer](http://127.0.0.1:8080/?scene=lacquer) · [场景配置](../../../web/scenes/lacquer.json)

放大前翼子板看细节。分辨率实验必须对开关两张都设置相同的宽和高，保持相机、清漆与曝光不变。

```sh
./xd render lacquer --out artifacts/flakes-a.png --linear artifacts/flakes-a.pfm
./xd render lacquer --set '/finishes/0/flakes=0' --out artifacts/flakes-b.png --linear artifacts/flakes-b.pfm
```
