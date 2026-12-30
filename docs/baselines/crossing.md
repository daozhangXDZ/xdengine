# 过桥信使 · 固定步与离屏读回

[打开第 196 步](http://127.0.0.1:8080/?scene=crossing&tick=196) · [场景](../../web/scenes/crossing.json) · [步态](../features/stride_pose/design.md) · [围巾](../features/scarf_cloth/design.md) · [碎裂](../features/contact_break/design.md) · [粒子](../features/impact_particles/design.md)

![过桥时的机械信使、球和碎片](../../web/preview/crossing.png)

2026-12-30，Apple M4 Pro，原生 Metal 和 Chromium 161.0.8219.4 WebGPU。仅覆盖本机。脚部投影、接触和事件以本次输入为准，未用真实机器人或木材断裂实测标定。

## 复现

```sh
cargo test --locked -p xd-physics
cargo test --locked -p xd-scene motion
cargo build --locked --release -p xd-lab --bin xd
XD_BIN=target/release/xd python3 scripts/check-crossing.py --bench
./xd render crossing --tick 196 --out artifacts/crossing/main.png --linear artifacts/crossing/main.pfm
./xd sequence crossing --tick 192 --fps 60 --frames 3 --aovs beauty,motion,depth_meters --out artifacts/crossing/take
```

[检查脚本](../../scripts/check-crossing.py)把每项的 PNG、PFM、JSON 及汇总 `checks.json` 写入 `artifacts/crossing/`。不加 `--bench` 则跳过基准。程序生成的桥梁、池水和荷花来自[建模脚本](../../scripts/build-crossing.py)，运行 `python3 scripts/build-crossing.py` 可重建 2,329,260 字节的 [GLB](../../web/scenes/crossing.glb)。碰撞由 JSON 中的球和盒，以及脚尖和碎块代理提供。模型池面是静态几何。

浏览器可点击「播放过桥」或按位置检查。配置保留作者几何，读取 `stats().motion` 获取最后一个完整步的姿态。网页连续播放采用相邻两步插值，`seek` 和 CLI 按整步输出。

```js
const engine = window.xd
await engine.load('crossing')
engine.seek(196)
const ref = (await engine.idle()).motion
const reduced = engine.config()
reduced.motion.particles = 0
reduced.motion.cloth = false
await engine.load(reduced)
engine.seek(196)
const off = (await engine.idle()).motion
console.log(ref.events, off.events)
await engine.load('crossing')
engine.launch()
console.log((await engine.idle()).motion)
```

## 物理与姿态

[物理测试](../../crates/xd-physics/src/motion/tests.rs)以 1/30、1/60、1/120 秒分别提交显示帧。每隔四个物理步核对整步的根、膝、踝、速度、球、事件和全部插值实例，直到休眠。三组一致。半步插值不改变后续求解。支撑脚位移小于 1 µm，0.365 m 骨段长度误差小于 2 µm。默认输入的布料纵边伸长不超过 6.1%。

| 物理步 | 默认输入下的观测 |
| ---: | --- |
| 0 | 两脚并拢，球静止，挡板完整 |
| 170 | 球与 `foot:1` 首次记录冲击，法向冲量 4.5806 N·s |
| 179 | 球撞击 `block:1`，接触点约 (0.5690, 0.1168, 0.2662) m，法向 +X，冲量 4.6201 N·s。移除板体，生成 6 个动态盒 |
| 196 | 根位置约 (0.3289, 0.7547, −0.0171) m，速度约 (1.579, 0.336, −0.321) m/s，56 个粒子活跃 |
| 342 | 双脚收拢，累计行走 4 m |
| 539 | 球和碎块休眠，粒子清空，停止持续提交 |

额外用原生 CLI 回放至多 1,800 步。`/motion=null` 恢复原单球起跳和 23 个场景实例，第 173 步休眠。步时 36 tick、步距 0.60 m、迎风 16 m/s、粒子池 96 时，第 170 步破板，第 546 步休眠。步时 90 tick、步距 0.35 m、迎风和粒子池归零时，第 425 步破板，第 972 步休眠。粒子容量 97 在加载时被拒绝。

浏览器在 960 × 600 下验证 `seek(196) → seek(0) → seek(196)`、从头播放至休眠和关闭围巾粒子。浏览器与原生的首击、破板、休眠步相同，第 196 步球心各轴最大差 8.95 × 10⁻⁸ m 以内。另查看了 390 × 844 窄屏合成图。不能据此推断其他设备或所有物理输入逐位一致。

## 线性读回与关闭对照

原生 640 × 400，默认机位。比较第 0 与第 196 步，18,799 个像素的视深相差超过 0.1 m。在画面中下部，4,827 个像素视深变化小于 1 mm 且直接光红通道变化超过 0.06，表明静止接收面上出现移动投影。额外插入近处遮挡盒后骨盆对象编号对应的可见像素由 322 降为 0。移开相机和加入遮挡盒均不改变整步模拟结果。

| 第 196 步覆盖 | 绝对差超过 0.03 的线性 RGB 通道数 | 物理对照 |
| --- | ---: | --- |
| `/motion/particles=0` | 2,107 | 关节、球和接触序列不变 |
| `/motion/seed=9` | 3,687 | 只改变粒子轨迹 |
| `/motion/cloth=false` | 2,829 | 围巾固定，关节、球和接触序列不变 |
| `/motion/fracture_impulse=1000` | 8,358 | 仍记录撞板，碎块数为 0 |

从第 192 步分别输出 2、3、5 帧，到第 196 步。运动向量为当前像素位置减上次提交的投影位置。第一帧的运动为零。下表对照刚性骨盆中心的水平投影位移与骨盆可见表面的水平运动中位数。表面还随躯干转动，脚本容差 0.75 px。第 179 步刚创建的碎片与粒子使用新世代，此时全图运动分量最大绝对值为 3.588 px，未出现从隐藏槽位跨越桥面的假运动。

| 输出频率 | 比较区间 | 中心投影 px | 表面中位数 px |
| ---: | --- | ---: | ---: |
| 30 Hz | 192–196 | 5.744 | 6.164 |
| 60 Hz | 194–196 | 2.870 | 3.117 |
| 120 Hz | 195–196 | 1.434 | 1.566 |

## 成本与限制

原生 release，默认 960 × 600，固定机位、每显示帧推进 1/60 秒。两组各预热 300 帧，采 1,800 帧，交替顺序重复三轮。表内为各轮分位数的中位数。原始序列写到 `artifacts/crossing/bench-{full,reduced}-{0,1,2}.json`。指标 `host_frame_wait_ms` 包含 CPU 求解、编码、提交和等待 GPU 完成。未独立采集 GPU 时间戳或浏览器帧间隔。

| 选项 | P50 ms | P95 ms | P99 ms | 主视图实例 / 三角形 | 几何和实例缓冲 B |
| --- | ---: | ---: | ---: | ---: | ---: |
| 围巾与 56 个粒子槽 | 3.157 | 4.707 | 5.164 | 155 / 245,648 | 3,386,112 |
| 固定围巾、粒子池 0 | 3.162 | 4.696 | 5.837 | 99 / 244,976 | 3,375,360 |

两组均为 19 次主视图绘制。全开三轮 P95 分别为 4.707、4.744、3.930 ms，关闭后为 4.696、4.659、5.503 ms。差异小于轮间波动，没有据此判断加速收益。闭环只覆盖参数化步态、位置驱动的脚尖、预分块碎裂和单向视觉布料，不涵盖通用蒙皮、材料破坏力学、流体或手机实测。
