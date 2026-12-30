# M04 薄片背光实测 · 琥珀光屏

2026-12-30，Apple M4 Pro、macOS 27.2.1。原生使用 Rust 1.91.0 release、wgpu 26.0.1 和 Metal。Chromium 161.0.8219.4 的 WebGPU 适配器报告 Apple Metal 3，非回退。两端使用标准 Forward、一盏方向灯和 4× MSAA。未测手机真机、Windows 或 Linux。

[验收条件](../features/thin_transmission/requirements.md) · [实现与限制](../features/thin_transmission/design.md) · [场景数据](../../web/scenes/amber.json) · [GLB 生成器](../../scripts/build-amber.py)

## 同机位对照

运行 `make serve` 后打开[琥珀光屏](http://127.0.0.1:8080/?scene=amber)。默认有色消光系数为 [0.7, 1.8, 3.4] mm⁻¹，IOR 为 1.42。底座上的铆钉数对应左、中、右三片。屏后枝叶参与方向光阴影。关闭透射后看不到叶影，正面和底座仍保留光箱反射。

| 厚度阶梯，左至右 0.5、1、2 mm | 等厚 1 mm |
| --- | --- |
| ![阶梯](amber/steps.png) | ![等厚](amber/even.png) |
| 升起后方挡板 | 只关闭背光透射 |
| ![半幅遮挡](amber/blocked.png) | ![关透射](amber/opaque.png) |

## 线性读回

[检查脚本](../../scripts/check-materials.py)的 `check_sheets` 单独构造三个白色盒体，几何厚度均为 30 mm，消光系数均为 ln(2) mm⁻¹。入射光方向 [0, 0, −1]，强度 π，灯色 [1, 0.92, 0.83]，IOR 1。按 480 × 300 的 PFM 读数，对照同机位权重为零的结果，取 12 × 12 像素的逐通道平均绝对差。[实测数据](amber/checks.json)包含以下各项。

| 指定片厚 | 无遮挡的净透射 RGB | 完全遮挡 | 移开挡板后 |
| --- | --- | --- | --- |
| 0.5 mm | 0.70703 / 0.65039 / 0.58643 | 全零 | 恢复到同厚度读数 |
| 1 mm | 0.50000 / 0.45996 / 0.41479 | 全零 | 恢复到同厚度读数 |
| 2 mm | 0.25000 / 0.22998 / 0.20740 | 全零 | 恢复到同厚度读数 |

- AC-1 三通道的 2 mm 与 1 mm 之比均为 0.500，三档读数与解析值的最大绝对误差为 0.000473。零厚度恢复灯色，误差小于 0.001。另测入射余弦 0.5、IOR 1.5、权重 0.5、消光 [0, 0.4, 0.85] mm⁻¹，1 mm 线性读数为 [0.22314, 0.09222, 0.03381]。
- AC-2 试片下半区的透光量为零，移开挡板后与上半区一致。真实 GLB 另以正视机位对照，挡板不改变上部采样区，下部净透射小于 10⁻⁵。只检查远离阴影边界的区域。
- AC-3 顺光开启与关闭透射的平均绝对差为 0。原有 `wax` 960 × 600 直接光图，省略新字段和显式零权重两组与改动前 PFM 的平均绝对差均为 0。负厚度、消光越界、非法绑定和冲突材质由 [CLI 契约](../../crates/xd-lab/tests/commands.rs)覆盖。
- AC-4 浏览器在 1360 × 850 验证预设、错误回滚、挡板和导出。将中片调到 3 mm 后导出，重载后画布采样的平均绝对差为 0 个 8 位码值。用原生 CLI 分别渲染导出 JSON 与相同参数覆盖的场景，两张 960 × 600 线性图平均绝对差为 0。390 × 844 视口验证画面和控件可见，禁用 WebGPU 后显示离线预览。

## 资源与帧间隔

[原生帧序列](amber/native.json)和[分位数汇总](amber/summary.json)采用 960 × 600 相同轨道轨迹，交错三轮，每轮预热 300 帧再测 1800 帧，取各轮分位数中位数。单位为毫秒。原生 `host_frame_wait_ms` 包含宿主提交和等待设备完成，未启用独立 GPU 时间戳。

| 场景 | P50 | P95 | P99 |
| --- | ---: | ---: | ---: |
| 日光展台，改动前 | 1.773 | 2.052 | 3.007 |
| 日光展台，改动后 | 1.652 | 1.863 | 2.051 |
| 光屏，`opaque` | 3.332 | 3.526 | 3.700 |
| 光屏，`steps` 初始参数 | 3.333 | 3.542 | 3.803 |

光屏 P95 相差 0.016 ms，小于轮间波动。两组均为 40,386 个三角形、8 次主绘制、1,617,156 B 几何缓冲。首帧含阴影和显示共 17 次绘制，转动机位时共 9 次。每个材质行从 240 B 增至 256 B，含默认行共 1,024 B。整组关闭材质层只剩 256 B。无新增附件、绘制或历史。

[浏览器帧间隔](amber/web.json)在同一台桌面机的窄屏视口测量，内部仍为 960 × 600。每组静置 90 次回调，新增提交均为 0。预热 20 次旋转后记录 120 次 requestAnimationFrame 间隔，开关两组 P50、P95、P99 均为 16.7、16.7、16.8 ms。读数受屏幕刷新节奏限制，不能拆出 GPU 耗时。

## 复现

```sh
make schema roadmap docs check
make gpu-test capture demos
XD_BENCH=1 make smoke
python3 scripts/bench-materials.py --scenes amber --compare amber=opaque --out artifacts/surfaces/native
./xd render amber --preset even --out artifacts/amber-even.png
./xd render amber --set /finishes/1/thin_transmission/thickness_mm=3 --out artifacts/native.png --linear artifacts/native.pfm
(cd web/scenes && ../../xd render - --out ../../artifacts/replayed.png --linear ../../artifacts/replayed.pfm < ../../artifacts/amber-replay.json)
```

[浏览器测试](../../scripts/smoke.mjs)实际下载 `artifacts/amber-replay.json`，从模型目录喂给 CLI 可解析相邻的 GLB。试片与分项结果在 `artifacts/material-checks/`，预设图在 `artifacts/demos/`。历史对照需保留改动前的 release，给基准脚本追加 `--baseline-bin 路径`，并用旧版渲染 `wax` 的 `direct` 通道。历史可执行文件只保存在本机。

已知厚度实验只验证入射侧可见性和近似衰减。它不估算闭合网格光程，也不模拟背景折射、透射阴影或多层散射。皮肤、眼球、发束和嵌套介质仍由 `special_surfaces` 跟踪。
