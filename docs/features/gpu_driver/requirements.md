# 设备协商、故障恢复与时间戳

状态 `baseline` · 功能族 `X06` · 场景 `studio` · 任务 `gpu_driver`

[技术设计](design.md)

## 目标与边界

平台开发者要区分适配器、已申请能力和实际提交。验证资源重建和历史失效，暴露限制不足的原因。

## 验收条件

- AC-1 重建设备后同机位线性图一致，设备代次变更，首帧拒绝历史。跨设备编辑须失败且不改变原参数。调用者复用外部模型数组后仍能重置和恢复。
- AC-2 低尺寸或绑定预算可重现失败，Web 不申请可选特性。参考路径每组允许两个绑定时应能提交，只允许一个时拒绝。

## 演示与对照

在“管线与设备”点击重建设备，设备序号应改变。过桥动作与相机保持，笔触历史从首帧重新积累。

[打开 studio](http://127.0.0.1:8080/?scene=studio) · [场景配置](../../../web/scenes/studio.json)

```sh
./xd inspect studio
./xd recover studio
./xd render studio --max-dimension 512 # 预期返回低预算错误
./xd recover crossing --tick 196
./xd bench arcade --timestamps on --warmup 300 --frames 1800
```

[数值对照与平台范围](../../baselines/pipeline.md)
