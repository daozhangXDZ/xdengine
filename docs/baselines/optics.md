# 晶潮标本 · 介质与贴花实测

[浏览器](http://127.0.0.1:8080/?scene=orbis) · [场景](../../web/scenes/orbis.json) · [嵌套介质](../features/nested_dielectric/design.md) · [投影贴花](../features/projected_decals/design.md) · [线性回归](../../scripts/check-optics.py)

2026-12-30，Apple M4 Pro，原生 Metal、Chromium 161.0.8219.4 WebGPU。下图为同机位原生 480 × 300、256 SPP。合成图开启显示平滑，诊断图直接显示。两者的 PFM 都在显示处理之前读取。

| 玻璃、蓝色液体、气泡与琥珀球 | 折射率全部匹配空气，保留 RGB 吸收 |
| --- | --- |
| ![完整光学](optics/glass.png) | ![关闭折射](optics/matched.png) |
| 关闭吸收，观察背景条纹的畸变 | 关闭贴花，观察高光与气泡 |
| ![关闭吸收](optics/clear.png) | ![关闭贴花](optics/unprinted.png) |
| 直透分支到首个不透明接收面的透过率 | 主射线首次命中的贴花覆盖率 |
| ![透过率](optics/transmittance.png) | ![覆盖率](optics/coverage.png) |

左侧球外径 0.848 m，玻璃厚 29.6 mm，折射率 1.52。内层折射率 1.333，含 12 个空气泡。右侧球是另一种单层染色玻璃。25 个图元中有 15 个介质，另有 25 层投影。颜色、吸收和光源均为演示取值，未用实物测量标定。半角 15° 的锥形主光模拟宽光源。

## 重放

```sh
cargo build --locked --release -p xd-lab --bin xd
XD_BIN=target/release/xd python3 scripts/check-optics.py --bench
./xd render orbis --set /render/samples=512 --out artifacts/orbis.png --linear artifacts/orbis.pfm
./xd render orbis --set /optics/refraction=false --out artifacts/matched.png
./xd render orbis --set /optics/absorption=false --out artifacts/clear.png
./xd render orbis --set /optics/decals_enabled=false --out artifacts/unprinted.png
./xd render orbis --set '/optics/probe="transmittance"' --out artifacts/through.png
./xd render orbis --set '/optics/probe="coverage"' --out artifacts/coverage.png
./xd render orbis --set /optics=null --out artifacts/opaque.png
```

复现表中尺寸时把每条渲染命令的采样数统一为 256，并加 `--set /render/width=480 --set /render/height=300`。脚本把 PFM、PNG、数值及可选的帧时间序列写入 `artifacts/optics-checks/`。

## 线性读回

试片 65 × 65，未特别标注时取 12 SPP 并关闭亮度截断与显示平滑。白炉取中心 13 × 13，同心球取中心像素，反射抽样取中心 21 × 21，其他项目取中心 3 × 3 均值。CPU 按双精度三角函数独立计算光程和反射率。

| 输入 | 线性结果 |
| --- | --- |
| 空气到折射率 1.5、正入射 | Fresnel 反射率 0.039999997 |
| 同一平板，白环境，限一次界面，128 SPP | 实际反射分支的平均亮度 0.039966，与 0.04 相差 0.000034 |
| 主光半角 2°、积分强度 1，白环境，4 SPP | 红通道 262.264，显式启用样本上限 16 后为 16 |
| 同一平板，48° 入射 | 反射率 0.0542480，编码后的透射方向为 (0.25230, 0.50002, 0.06567) |
| 相机在同一平板内，48° 入射到空气 | 全反射，反射率 1，方向的 Z 分量反号 |
| 无吸收玻璃、白环境、无主灯 | 外部相机均值 1.0000001，内部相机 2.25，后者含折射率平方的辐亮度因子 |
| 空气、玻璃、液体、玻璃、空气，法向 | RGB 透过率 (0.596064, 0.434914, 0.863980)，交换绑定顺序不改变结果 |
| 同上，改为 35° 斜射 | GPU (0.569547, 0.399475, 0.852943)，CPU (0.569543, 0.399469, 0.852941)，最大绝对差 0.000006 以内 |
| 同轴双球，法向 | (0.596065, 0.434930, 0.863983) |
| 等折射率、厚 0.4 m、45° 直线与焦散模式的直接光阴影 | 吸收系数 (0, 0.8, 2) m⁻¹，透过比 (1, 0.636014, 0.322602) |
| 底色 (0.1, 0.2, 0.3)，红、绿各半覆盖 | 累计覆盖 0.75。正序 (0.275, 0.550, 0.075)，逆序 (0.525, 0.300, 0.075) |
| 切向斜率 (0.35, −0.15) | 编码世界法线 (0.66354, 0.42991, 0.96727)，基础色不变 |

演示场景另测 192 × 120、16 SPP。逐项对照完整图，等折射率、无吸收、无贴花、直线阴影和原不透明路径的线性平均绝对差分别为 0.08582、0.08096、0.15975、0.00694、0.22895。只改曝光与显示平滑时差异小于 10⁻⁶。开关差异只能验证可观察性，不能当作物理误差。

## 成本和回退

原生 release，480 × 300、静态相机，预热 20 帧后记录 90 帧，三轮分位数取中位数。每帧提交一份新样本并等待设备完成。浏览器单独记录同尺寸页面 requestAnimationFrame 的间隔，跳过前 10 个间隔后观察 59 个。短实验受系统负载与浏览器调度影响，未申请 GPU 时间戳。

| 场景及选项 | 原生 P50 / P95，ms | Chromium 帧间隔 P50 / P95，ms |
| --- | ---: | ---: |
| `orbis` 不透明，`optics=null` | 3.060 / 3.096 | 16.1 / 23.7 |
| 保留光学，关闭全部贴花 | 3.077 / 3.110 | 16.7 / 22.8 |
| 贴花与直线透射阴影 | 4.603 / 4.682 | 未单测 |
| 贴花与焦散路径采样 | 3.089 / 4.615 | 16.3 / 23.2 |

另用改动前后的 release 可执行文件依次交错测量原 `studio` 参考路径，尺寸、采样、预热及测量帧数相同。原生 P50 / P95 由 3.087 / 3.128 ms 变为 3.077 / 3.113 ms。32 SPP 的旧展台同机 PNG 比较相同，跨设备回归仍采用带容差的线性读回。光学表仅在 `optics` 存在时分配 4128 B。960 × 600 双历史共 18,432,000 B。原生读回临时缓冲按行对齐，未计入常驻历史。

Chromium 桌面 1360 × 850 验证 128 SPP 停帧。在 480 × 300、24 SPP 下关闭折射、吸收、贴花，画布截屏缩至 80 × 50 后的 RGBA 码值平均绝对差分别为 11.24、11.75、25.95。逐项重新开启后差值小于 1。四种诊断均改变画布，回到合成后差值为 0。窄屏宽 390 px 无横溢。禁用 WebGPU 后看到离线状态，场景按钮禁用。

尚未实测手机、Windows 和 Linux。有限路径长度、低采样焦散噪声、程序环境和理想光滑界面限制精度。移动或变更几何需重载。无硬件光追要求，GLB 的[蒙版及叠色](../features/alpha_layers/design.md)属于独立的 Forward 路径。
