# 方向光阴影复用与按需绘制

状态 `baseline` · 功能族 `L04` · 场景 `studio`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

交互浏览时希望静止画面停止提交，移动相机时复用方向光阴影，球体运动时阴影跟随。此项限于现有单方向光 Forward。

## 验收条件

- AC-1 日光展台首次绘制一次，之后静止 90 次浏览器刷新不新增提交。只旋转相机后阴影累计绘制仍为 1。
- AC-2 球体起跳后连续更新阴影，休眠后恢复停帧。

## 演示与对照

[打开 studio](http://127.0.0.1:8080/?scene=studio) · [场景配置](../../../web/scenes/studio.json)

下面可比较展台静止和起跳时的接触阴影。判定复用必须在同一个浏览器会话读计数，两次离屏进程各自会重建阴影。

```sh
./xd render studio --out artifacts/shadow_cache-a.png --linear artifacts/shadow_cache-a.pfm
./xd render studio --tick 24 --out artifacts/shadow_cache-b.png --linear artifacts/shadow_cache-b.pfm
```
