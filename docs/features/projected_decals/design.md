# 分层投影贴花 · 技术设计

[需求与验收](requirements.md) · [介质表](../nested_dielectric/design.md) · [数据与校验](../../../crates/xd-scene/src/optics.rs) · [GPU 编码](../../../crates/xd-render/src/lib.rs) · [投影与光线追踪](../../../crates/xd-render/src/studio.wgsl)

## 接口与实现

`optics.decals` 由底到顶声明，场景最多 32 行。每行的 `target` 用 `{"sphere":0}` 或 `{"block":0}` 指定唯一接收图元。CPU 按接收图元稳定分组，组内次序不变。在光线命中处直接计算投影，所以上述图案也能通过镜面和玻璃看到。

| 键 | 单位和语义 |
| --- | --- |
| `center`、`half_size` | 投影盒中心相对接收体中心的偏移，和沿右、上、法线方向的半尺寸，均以米计。各半尺寸 0.0001–1000 |
| `normal`、`up` | 接收面的外向方向和上方向。两者需要非零且不共线 |
| `mask.shape` | `rectangle` 矩形、`disc` 椭圆、`ring` 环、`stripes` 条纹或 `ticks` 环形刻度 |
| `mask.width` | 环宽占半径比例或条纹、刻度占一个周期的比例，0.001–1。矩形和椭圆不填 |
| `mask.count` | 条纹或刻度的周期数，整数 1–256。每五个刻度加长一次 |
| `opacity` | 覆盖 0–1。0 跳过该行 |
| `base_color`、`roughness`、`metallic`、`normal_slope` | 至少给出一个通道。前三项用线性 RGB 或标量，各分量 0–1。斜率为沿投影右、上方向的两个切向分量，各 −1 至 1 |

归一化法线 Z 后，X = normalize(up × Z)，Y = Z × X。将命中点相对于投影中心的位移投到右、上、法线三个方向，各自除以半尺寸。任何坐标超出 [−1,1] 或几何外法线与 Z 点积不为正时跳过。遮罩基于局部二维坐标，只有投影片元参与覆盖。对其他物体没有体积投影，重叠的图案通过独立接收绑定隔离。深度范围内若同一物体有多个同向片面，这套规则没有额外遮挡测试，目前限凸体。

普通底材按每行实际覆盖 a 更新已给出的通道。使用 [source-over 的覆盖规则](https://www.w3.org/TR/compositing-1/#simplealphacompositing)，累计覆盖 A ← a + (1−a)A。对玻璃只在受油墨覆盖的部分计算有色底材，混合比例改为 a/A。再以 A 为概率选择不透明油墨，未覆盖部分继续按真实界面折射或反射。缺省油墨通道从图元底材继承。法线扰动先按右、上斜率合成，再投影到几何切面，按层叠加后逐次归一化。着色法线与介质几何法线分离，几何决定进出、裁剪和半球。

`beauty` 的 `probe=coverage` 返回首次命中的累计覆盖，`albedo` 输出油墨与底色混合后的调试色，`normal` 将归一化法线映射到 0–1。原生 PFM 可直接核对这些数值。几何边缘和细线依靠每样本抖动过滤，低采样会出现锯齿。

## 成本与回退

每层 96 B，和介质共用 4128 B 静态光学表。没有新增绘制、纹理或历史。每次命中只检查当前图元的投影，未勾选 `decals_enabled` 时各图元的索引范围为空，介质保持原样。重载时清空历史。移除 `optics` 后本表及所有介质设置同时释放。静态参考路径限定解析图元。当前没有纹理导入、动画、发光印刷或真实几何厚度。

## 验证与交接

- AC-1 [check_decals](../../../scripts/check-optics.py) 取双色交叠、逆序、逐行置零和整体关闭的线性基础色，覆盖率应为 0.75。
- AC-2 [check_decals 与 check_demo](../../../scripts/check-optics.py) 比较法线、粗糙度、反投影、深度外和相邻接收体，并验证错误朝向、尺寸、图案与绑定失败。
- AC-3 [线性检查](../../../scripts/check-optics.py) 在折射率 1.5 的平板前面放置实心、部分覆盖和环状油墨，中心透过率应分别为 0、0.4 × 0.96² 和 0.96²。[布局测试](../../../crates/xd-render/src/lib.rs) 检查分组次序和关闭后的索引范围。[实测](../../baselines/optics.md) 包括图像、独立开关差值和内存。

已验证 Apple M4 Pro 的 Metal 与 Chromium WebGPU。复现用 `python3 scripts/check-optics.py --bench`。移动端、Windows 和 Linux 未实测。
