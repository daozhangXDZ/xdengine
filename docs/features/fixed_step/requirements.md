# 刚体固定步与实例同步

状态 `baseline` · 功能族 `G02` · 场景 `kinetic`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

物理和渲染开发者需要复现同一次弹跳，并能比较不同显示时序下的球心位置。编号对应渲染端的实例同步。仅覆盖球形刚体与固定盒。

## 验收条件

- AC-1 离屏指定第 36 步应返回 `physics_ticks=36`，弹跳位置与初始状态有别。重置后计数归零。
- AC-2 长暂停每次最多补 8 步。渲染插值不改变下一步求解结果，弹跳后可以休眠。

## 演示与对照

[打开 kinetic](http://127.0.0.1:8080/?scene=kinetic) · [场景配置](../../../web/scenes/kinetic.json)

对比初始画面与起跳 0.3 秒的画面。浏览器点起跳再重置，核对状态。CLI 取整步，浏览器两步间可见的差异属于插值。

```sh
./xd render kinetic --out artifacts/fixed_step-a.png --linear artifacts/fixed_step-a.pfm
./xd render kinetic --tick 36 --out artifacts/fixed_step-b.png --linear artifacts/fixed_step-b.pfm
```
