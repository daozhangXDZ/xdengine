# 平纹经纬与微法线

状态 `experiment` · 功能族 `M03` · 场景 `velvet`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

让平纹近看能分辨经纬交替，远看不出现持续的高频条带。只改变表面颜色、法线和切向，不模拟织物形变。

## 验收条件

- AC-1 蓝绿色布面关闭经纬后，平均线性差大于 10⁻⁵，布面外轮廓保持不变。
- AC-2 缩小时细纹逐渐淡出。超出纱线密度范围或缺 UV0 的资产在加载时明确失败。

## 演示与对照

[打开 velvet](http://127.0.0.1:8080/?scene=velvet) · [场景配置](../../../web/scenes/velvet.json)

观察 `lagoon` 的褶皱和相邻织格。切到法线通道，再拉远镜头，对照经纬强度归零前后的扰动。

```sh
./xd render velvet --out artifacts/weave-a.png --linear artifacts/weave-a.pfm
./xd render velvet --set '/finishes/2/weave=0' --out artifacts/weave-b.png --linear artifacts/weave-b.pfm
```
