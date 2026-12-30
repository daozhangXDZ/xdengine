# 屏幕空间次表面扩散

状态 `experiment` · 功能族 `M04` · 场景 `wax`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

蜡器的明暗交界需要出现分色的柔化，同时保留锐利的表面高光。扩散限定在可见、相同扩散配置的表面。背光透射和真实内部光程另立需求。

## 验收条件

- AC-1 侧光试片暗侧的红、绿、蓝通道依次减弱。无扩散时同一点各通道小于 10⁻⁵。
- AC-2 纯金属开启扩散的平均差小于 10⁻⁵。相邻红蓝试片交界的绿色污染小于 0.0001。
- AC-3 蜡器开启时有两个扩散通道。关闭全部材质层后两个通道都消失。

## 演示与对照

[打开 wax](http://127.0.0.1:8080/?scene=wax) · [场景配置](../../../web/scenes/wax.json)

先只关 `rose` 的扩散。另两件器物仍需扩散资源，所以统计不应降至零。再关闭全部扩展，检查 `diffusion_passes`。

```sh
./xd render wax --out artifacts/subsurface-a.png --linear artifacts/subsurface-a.pfm
./xd render wax --set '/finishes/0/subsurface=0' --out artifacts/subsurface-b.png --linear artifacts/subsurface-b.pfm
./xd render wax --set /render/finishes=false --out artifacts/wax-local.png
```
