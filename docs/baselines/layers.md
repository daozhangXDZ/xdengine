# M2 首批实测 · 分层车漆与粗糙漫反射

2026-12-29 在 Apple M4 Pro、macOS 27.2.1 上测试。原生使用 Rust 1.91.0 release、wgpu 26.0.1 与 Metal。浏览器为 Chromium 161.0.8219.4，WebGPU 适配器报告 Apple Metal 3，非回退设备。图像来自 XD Forward，使用 4× MSAA 和一盏方向灯。未测独显、手机、Windows 或 Linux。

## 两个可操作的对照

先 `make serve`。打开[釉蓝银翼](http://127.0.0.1:8080/?scene=patina)，先在裸金属和无色界面之间切换，观察引擎盖的高光。再选择 35、136 和 260 µm，留意开头两条白色车身饰带不受染色，轮拱附近划痕能看见下层金属。数值表示最大厚度，贴图在车身不同位置衰减它。打开[素陶与白垩](http://127.0.0.1:8080/?scene=clay)，在 Lambert 与 EON 间切换，观察陶瓶纵向棱线、白环内缘和深色碗底。可拖动镜头，预设不重设视角。

| 同一相机的对照 | 改变指定参数后 |
| --- | --- |
| ![裸金属](layers/patina-bare.png) | ![仅界面](layers/patina-clear.png) |
| ![薄漆](layers/patina-thin.png) | ![厚漆](layers/patina-thick.png) |
| ![Lambert](layers/clay-lambert.png) | ![EON](layers/clay.png) |

[136 µm 原图](layers/patina.png)使用底层法线旋转 1.2 rad。切换 `normal`、`coat_normal` 验证两组扰动。单独改一个旋转，另一幅图应保持稳定。`coverage` 与 `thickness` 确认哪些位置有漆和漆有多厚。两张灰度图的 PNG 都经过 sRGB 编码，读数使用线性 PFM。

| 底层法线 | 漆面法线 | 覆盖率 | 厚度 |
| --- | --- | --- | --- |
| ![底层](layers/layer-normal.png) | ![漆面](layers/layer-coat_normal.png) | ![覆盖](layers/layer-coverage.png) | ![厚度](layers/layer-thickness.png) |

[生成器](../../scripts/build-layers.py)仅依赖 Python 标准库和已有的 [lacquer.glb](../../web/scenes/lacquer.glb)。重复运行覆盖这两个 Demo 的 GLB 与 JSON。原始参数、CLI 与脚本接口见[场景契约](../agent-api.md)。车身有两幅 512² RGBA8 线性贴图，含 mip 的理论大小合计约 2.67 MiB。控制表每行 240 B，包含默认行后，车漆 480 B，陶器 960 B。两个场景都不需要新增屏幕附件或绘制通道。

## 线性输出

[读回脚本](../../scripts/check-materials.py)通过公开 CLI 输入固定场景和白色试片。结果见[逐项记录](layers/checks.json)，算法及出处见[反射方程](../shading-models.md)。检测时取 101 × 101 平板中心的曝光前线性 RGB。所有 PFM 都检查有限性和非负性。

| 检查 | 实测与判据 |
| --- | --- |
| 覆盖率与厚度 | 正视黑基底，零厚界面红通道 0.055206，零覆盖小于 0.0001。两个角度分别检查 0.5 覆盖等于裸面与全覆盖的算术平均，最大容差 0.001 |
| 双程吸收 | 125 µm，吸收系数为 [6, 3, 1] mm⁻¹。由彩色与黑色试片的读回差消除界面高光。正入射透过比为 [0.22327, 0.47236, 0.77879]，理论值 [0.22313, 0.47237, 0.77880]。加上观察余弦 0.35、入射余弦 0.7 的斜角组，最大绝对误差低于 0.00032，容差 0.004 |
| 双法线和遮罩 | 480 × 300。独立旋转基底与顶层至 2.5 rad，所改通道全图平均绝对差分别为 0.001080 与 0.000683，另一法线通道均为 0。厚度归零不改覆盖率，顶层旋转不改厚度 |
| EON 漫反射 | 7 组角度和粗糙度，试片 RGB 为 [1, 0.45, 0.11]。CPU 以每维 96 个样本积分单次散射及平均反照率，GPU 通过扣黑片恢复 π 乘 BRDF。最大相对误差 0.0741%，绝对误差 0.00296。门槛为相对 0.15% 或绝对 0.001。白炉最大绝对误差 0.000489 以内，容差 0.001。对调入射与观察方向后的红通道差小于 0.0001 |
| 同参照重放 | 480 × 300。Lambert 与 EON 保留相同的 IOR 1.12，全图平均绝对差 0.01436。用 `blue`、`eon` 预设分别重放初始参数，读回平均绝对差均为 0 |
| 旧场景回归 | 用改动前后的 release 对同一组 9 个原有场景渲染默认机位，比较线性 PFM。全图平均绝对差最大 3.99 × 10⁻⁹ 以内，峰值 0.000977 以内。[逐场景差值](layers/legacy.json) |

## 原生耗时

用 [bench-materials.py](../../scripts/bench-materials.py) 交错测试三轮，每轮预热 300 帧，再转动相机记录 1800 帧，取各轮分位数的中位数。单位为 ms。原生 `host_frame_wait_ms` 统计一次宿主帧含提交和等待设备完成，不含逐帧读回。这里没有独立的 GPU 时间戳，不能按该表直接推算 Web 帧率。

| 尺寸 | 场景和对照 | P50 对照 → 实验 | P95 对照 → 实验 | 实验 P99 |
| --- | --- | ---: | ---: | ---: |
| 960 × 600 | 展台，改动前 → 当前 | 1.590 → 1.561 | 3.173 → 3.078 | 4.285 |
| 960 × 600 | 车漆，全部扩展关 → 开 | 1.677 → 2.829 | 3.363 → 4.286 | 5.855 |
| 960 × 600 | 陶器，全部扩展关 → 开 | 1.651 → 1.642 | 3.369 → 3.521 | 5.169 |
| 1920 × 1080 | 展台，当前 | 1.719 | 3.529 | 5.033 |
| 1920 × 1080 | 车漆，`bare` → `blue` | 3.056 → 2.978 | 4.680 → 4.365 | 5.397 |
| 1920 × 1080 | 陶器，`lambert` → `eon` | 2.914 → 2.917 | 4.288 → 4.441 | 5.861 |

[960 × 600 原始帧序列](layers/native.json)及[汇总](layers/summary.json)中，关闭全部扩展会移除材质行和额外涂层图。开启后车漆 P95 增加约 0.92 ms，原始展台差异小于轮间波动。[1080p 序列](layers/hd.json)只比较预设。`bare` 仍保留法线、纹理和着色分支，两组分布重叠，不能据此认定增加涂层会提速。车漆 157,932 三角形、9 次主绘制，陶器 93,612 三角形、4 次主绘制。两者都只验证单灯小场景，距离 [W1 内容负载](../performance.md)仍有差距。

## 浏览器与回退

[Playwright](../../scripts/smoke.mjs) 在 1360 × 850 验证预设、无效修改回滚、相机、阴影缓存、材质开关及四种新通道。在 390 × 844 视口验证控件和画面都在可视范围。浏览器合成图采用通道平均绝对误差小于 1.5 个 8 位码值的回放判据，同时精确比较材质配置。无 WebGPU 时页面显示离线静态图。

[帧间隔与提交记录](layers/web.json)使用 960 × 600 内部分辨率。两组 Demo 静置 90 次回调均无新绘制提交。预热 20 次旋转后记录 120 次 requestAnimationFrame 间隔，车漆和陶器的 P95 为 16.8 和 16.7 ms。刷新节奏会限制读数，窄屏测试使用桌面 GPU。

本批范围为一层固定折射率、无内部散射的吸收涂层和独立的粗糙漫反射。光箱使用代表方向近似，不含折射背景、层间多次反射或完整材质的能量守恒证明。解析路径追踪仍拒绝含扩展材质表的场景。

## 复现

```sh
make schema roadmap check
make gpu-test capture demos
XD_BENCH=1 make smoke
./xd render patina --preset blue --set /finishes/0/varnish/base_rotation=0 --out artifacts/base.png
./xd render clay --preset eon --set '/render/channel="diffuse_furnace"' --out artifacts/diffuse.png
python3 scripts/bench-materials.py --scenes patina clay --out artifacts/layers/current
python3 scripts/bench-materials.py --scenes patina clay --compare patina=bare --compare clay=lambert --size 1920 1080 --out artifacts/layers/hd
```

若保留修改前的同平台 release，可给第一条基准命令加 `--baseline-bin 路径`。测试数据在 `artifacts/material-checks/checks.json`、`artifacts/materials-web.json` 和两个基准输出目录中。历史二进制只保留在本机。
