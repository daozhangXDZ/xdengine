# 单膜虹彩干涉

状态 `experiment` · 功能族 `M03` · 场景 `film`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

美术希望通过物理膜厚和观察角控制钛金属表面的虹彩。只处理单层非吸收薄膜，不覆盖偏振、多层膜和光谱追踪。

## 验收条件

- AC-1 保持镜头不动，将膜厚从 420 改为 285 nm，线性平均绝对差大于 10⁻⁵。
- AC-2 零膜厚时恢复基底反射。固定试片上零厚与无干涉两图的平均绝对差小于 10⁻⁶。

## 演示与对照

[打开 film](http://127.0.0.1:8080/?scene=film) · [场景配置](../../../web/scenes/film.json)

沿着环结上的同一段高光观察色相。先关干涉强度再改变膜厚，区分强度和相位。

```sh
./xd render film --out artifacts/iridescence-a.png --linear artifacts/iridescence-a.pfm
./xd render film --set '/finishes/0/iridescence=0' --out artifacts/iridescence-b.png --linear artifacts/iridescence-b.pfm
./xd render film --set /finishes/0/film_nm=285 --out artifacts/film-285.png
```
