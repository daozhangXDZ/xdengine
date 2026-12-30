# 薄片背光透射 · 技术设计

[需求与验收](requirements.md) · [薄板研究与对照](../../subsurface-research.md) · [场景校验](../../../crates/xd-scene/src/finish.rs) · [材质编码](../../../crates/xd-render/src/forward/finish.rs) · [主绘制](../../../crates/xd-render/src/forward.wgsl)

## 接口与实现

`Finish.thin_transmission` 可省略或设为 null。对象需要 `weight`（0–1）、`thickness_mm`（0–1000 mm）和 `extinction_per_mm`（RGB 各 0–100 mm⁻¹）。`diffusion_mm` 仍只控制可见面扩散。CPU 将光学厚度 τ = σₜ d 和权重编码为一个 vec4。零厚度消除介质衰减，零权重关闭整个背光项。

以朝向相机的未扰动单位法线 N 和指向灯的单位向量 L 计算 μ = clamp(−N·L, 0, 1)。当 μ > 0 且启用透射时，向直接漫射增加以下线性 RGB 分量，保留原有镜面与环境项。

```text
F₀ = ((ior − 1) / (ior + 1))²
T  = exp(−τ / max(μ, 0.001))
ΔL = 灯光 RGB × 基础色 × T × 可见性 × weight × μ/π × (1 − F₀)² × (1 − (1 − μ)⁵)
```

法向入射采用 [Beer–Lambert 衰减](https://www.pbr-book.org/4ed/Volume_Scattering/Transmittance)。斜射以外部方向的余弦估计路程。入射界面取 Schlick 近似，出射取法向透过率。着色把透过的光近似为均匀漫射，未求介质内折射、散射相函数或双半球联合能量。

[演示模型](../../../scripts/build-amber.py)使用单个平面作为每块蜡片，两面可见。GLB 按同名 primitive 逐一检查非金属、受光、无贴图法线、顶点共面和法线同向。局部坐标的共面容差为包围盒最长边的 10⁻⁵，法线与首个法线的点积须大于 0.99999。GLB 的可见性从着色点沿 −N 作阴影偏移。对于有唯一最短轴的轴对齐盒，实例法线矩阵填充位携带这条轴的全长 h（米），只对宽面在 P − hN 处沿 −N 查询可见性。窄边仍不透明。这样不用以光学厚度估算几何背面。

## 成本与回退

复用方向灯深度图和四次比较采样。背光项仅在普通正面直射不采阴影时查询。材质行从 240 B 增至 256 B，偏移 128 B 放光学厚度和权重。已有实例缓冲大小不变。没有新增绘制、屏幕附件或历史。数值通过 [Session::edit_finish 与 preset](../../../crates/xd-lab/src/lib.rs) 更新表行，复用阴影。移动挡板会用当前配置重建会话和阴影。窄缝、掠射、超出阴影覆盖范围或小于偏移量的间隔仍可能漏光。

缺省、零权重或关闭材质层时无背光增量。权重为正时拒绝金属、球、非平面 GLB，以及同一行的清漆、varnish、闪片、虹彩、各向异性、经纬、绒光、扩散和镜面反射层。参数即使关闭也要在范围内。会话保留每行 GLB 是否支持薄片的检查结果，热更新失败保留原值。解析参考路径仍拒绝非空扩展表。

## 验证与交接

- AC-1 [check_sheets](../../../scripts/check-materials.py) 在 480 × 300 线性图上对 0.5、1、2 mm 试片取样。以入射强度 π、白基色、IOR 1 对照 CPU 指数函数，逐通道核对绝对值和比值。另测零厚度、斜射、部分权重和正面不变性。
- AC-2 三片几何全厚 30 mm，分别在 PFM 自底向上坐标 x = 105、240、375，y = 90 和 210 附近取 12 × 12 像素。将后方挡板的 x 从 0 移到 6 m 后复测。另测真实 GLB 上下两处的开关差分。
- AC-3 `wax` 的直接光比较字段省略和权重为零两组，并与本次改动前保存的 PFM 对照。[CLI 契约](../../../crates/xd-lab/tests/commands.rs)检查数值边界、材质冲突、绑定、stdin 和无效预设。[布局测试](../../../crates/xd-render/src/forward.rs)检查 Naga 和 Rust 行大小及新字段偏移。
- AC-4 [浏览器回归](../../../scripts/smoke.mjs)检查同机位预设、挡板、厚度、失败回滚、阴影复用和 JSON 导出后重载。用 [原生基准](../../../scripts/bench-materials.py)交错测量三个轮次，浏览器另记调度间隔。重放命令与数据见[实测记录](../../baselines/amber.md)。

已验证 Apple M4 Pro 的 Metal 和 Chromium WebGPU。未测真机移动端、Windows 和 Linux。后续若研究曲面厚度或皮肤多层散射，保留本实验作为已知厚度对照。
