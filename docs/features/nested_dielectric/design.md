# 闭合玻璃与嵌套介质 · 技术设计

[需求与验收](requirements.md) · [输入校验](../../../crates/xd-scene/src/optics.rs) · [GPU 布局](../../../crates/xd-render/src/lib.rs) · [着色器](../../../crates/xd-render/src/studio.wgsl) · [投影贴花](../projected_decals/design.md)

## 接口与实现

`SceneFile.optics` 可省略或置空。非空时要求 `render.path=reference`、静态解析几何、空材质扩展表。CLI、Wasm 和脚本统一通过 [Session](../../../crates/xd-lab/src/lib.rs) 重载。沿用版本 1 场景的相机、主光方向和强度。每一行介质只对应一个闭合体。

| 键 | 解释 |
| --- | --- |
| `media[].target` | `{"sphere":0}` 或 `{"block":0}`，各自从零编号。图元数不超过 32 |
| `media[].ior` | 相对空气的实数折射率，1–2.5。内层也按空气定义 |
| `media[].absorption_per_m` | 每米 RGB 吸收系数，各 0–1000 m⁻¹ |
| `refraction`、`absorption`、`decals_enabled` | 各自控制等折射率对照、零吸收对照和全部油墨。关闭折射令所有 n 为 1，同时消除菲涅尔反射 |
| `interface_limit` | 1–32 次镜面反射或透射。另有至多 4 次不透明表面命中 |
| `shadow_mode` | 缺省 `caustics`，可选 `straight` 直线透射阴影近似 |
| `constant_environment` | 可选线性 RGB，各 0–1。置空采用原有天光和两块棚灯，白炉需同时关闭主光 |
| `sun_radius_degrees` | 0.1–30° 主光锥半角，改变半角时保持锥内积分强度 |
| `radiance_clamp` | 每个样本的 RGB 上限，0 关闭，最大 10000。只在合成和直接光通道使用 |
| `probe` | 缺省 `none`，其余模式只接管 `beauty`。诊断图不做曝光、显示平滑和曲线映射 |

### 闭合边界和传输

CPU 对球和轴对齐盒的任意组合检查分离或严格包含。按最远点判断包含，按最近距离判断分离。两介质的边界至少留出 0.1 mm，重复、相交或相切都会报错。每个图元记录包含深度和直接外层，与声明顺序无关。相机起点选择包含它的最深介质。当前介质取球的远根或盒的出射面，其他图元取近根。射线在离开凸体后跳过该体的一次近根测试，穿过界面后直接从命中点出发，避免沿法线偏移缩短光程。界面求交的最小正距离为 10 µm。相机恰在边界上、极小或远离原点的几何不作为精度对照。沿用每段 1000 m 的求交上限。

给定入射方向 D、朝向入射侧的几何法线 N、入射与透射折射率 nᵢ、nₜ。依 [Snell 定律与菲涅尔公式](https://www.pbr-book.org/4ed/Reflection_Models/Specular_Reflection_and_Transmission) 计算 η = nᵢ/nₜ，cᵢ = −D·N，sₜ² = η²(1−cᵢ²)。若 sₜ² ≥ 1 就全反射并保持当前介质。否则 cₜ = √(1−sₜ²)。

```text
Dₜ = ηD + (ηcᵢ − cₜ)N
R  = 0.5 × [((ηcᵢ − cₜ)/(ηcᵢ + cₜ))² + ((cᵢ − ηcₜ)/(cᵢ + ηcₜ))²]
```

按 R 和 1−R 选择[理想光滑介质的反射或透射](https://www.pbr-book.org/4ed/Reflection_Models/Dielectric_BSDF)。抽样概率与对应权重抵消，透射的辐亮度权重保留 η²。折射进入子体或恢复直接外层。每段用真实长度 d 乘 [exp(−σd)](https://www.pbr-book.org/4ed/Volume_Scattering/Transmittance)。空气 n = 1，吸收为零。镜面界面忽略底材的粗糙度、金属度和底色，底材用于不透明回退、油墨缺省值和 `albedo` 对照。

光学合成允许相机直接看见锥形主光，并在不透明表面向主光采样。等折射率时阴影射线保持直线，累积真实光程的吸收。`caustics` 在直接光遇到不同折射率的界面时，通过后续镜面链的出射方向命中主光来估计间接焦散。未经过镜面链的路径不重复计灯。直线阴影模式沿光源方向累积每层的吸收、油墨和透射，并省掉不透明反弹后镜面链对主灯的贡献。这样可以检查有色影子，无法准确聚焦。两种模式均保留观察射线折射。`direct` 在首个不透明表面停止，不能验证完整焦散。

`fresnel` 报告第一界面的 R。`direction` 报告 0.5Dₜ + 0.5，全反射时改为反射方向。这两个模式只查介质边界。没有介质的首个命中为黑。`transmittance` 只跟踪每次透射的连续分支，累积功率透过率 (1−R)、未印刷比例和 RGB 指数衰减，到首个不透明接收面或环境停止。没有经过介质、全反射或耗尽界面次数时返回零。它不含内部反射和辐亮度的 η² 因子。`coverage` 只记录首次命中的贴花覆盖。

[纯水选项与光程读回](../../baselines/imaging.md)补充 1、5、10 m 的等折射率吸收基准，运行 `python3 scripts/check-imaging.py` 可复核。

## 成本与回退

`Renderer::for_scene` 仅在光学场景另建一个静态 uniform 和追踪入口。原有每帧 2128 B 的结构不变。第二组绑定共 4128 B，其中控制和环境 32 B，32 个边界各 32 B，32 个 [投影盒](../projected_decals/design.md)各 96 B。图元逐个求交，增加界面上限和贴花可能抬高成本。使用原有两张 RGBA32Float 历史，各自加入 COPY_SRC，仍为 32 B/像素。

调整介质、几何、贴花或诊断时重载，旧绑定与历史一并释放。原生直接向静态光学渲染器传入变更后的几何会报错。分辨率、相机、灯光和通道变化清历史。曝光、显示平滑保持样本数。`Session::linear` 读取最后写入的一张历史纹理，PFM 只保存平均 RGB，A 中图元号不输出。仅显式请求时读回，无每帧同步。移除 `optics` 完整回到原不透明路径，保留该路径已有的单样本亮度上限 16 和四次命中限制。

有限路径会丢弃过长反弹。窄光源的焦散方差大，低采样可能出现亮点。折射率和吸收均为场景值，未标定特定玻璃或溶液。未实现偏振、色散、波动光学、体内散射、任意网格或任意重叠介质。

## 验证与交接

- AC-1 [check_interfaces](../../../scripts/check-optics.py) 从平板内外检查法向、48° 斜射和全反射。CPU 用三角形式求解，与着色器的余弦公式交叉验证。另限一次界面，只让反射分支看见白环境，验证采样频率。
- AC-2 [check_media 与 check_shadows](../../../scripts/check-optics.py) 用总厚 1 m、内层 0.64 m 的平板，以法向和 35° 读回，再换同心球、交换介质顺序、缩小界面上限和置相机于液体内。另测等折射率彩色阴影。
- AC-3 [check_demo](../../../scripts/check-optics.py) 对照三组开关、直线阴影、原不透明路径、曝光和平滑。白炉分别以外部和内部相机核对 1 和 2.25。用主灯已知立体角比较无截断读回和主动截断。[浏览器回归](../../../scripts/smoke.mjs) 检查静态路径、折射开关、诊断及窄屏。
- AC-4 [场景测试](../../../crates/xd-scene/src/optics.rs) 检查混合嵌套、位置冲突和非法输入。[布局与历史测试](../../../crates/xd-render/src/lib.rs) 核对两个 uniform、父级编码及历史条件。[实测](../../baselines/optics.md) 含 M0 对照、三轮原生与浏览器记录。

已验证 Apple M4 Pro 的 Metal 和 Chromium WebGPU。复现用 `python3 scripts/check-optics.py --bench`。其他设备和不受支持的路径见实测。后续可用同一组平板和同心球验证粗糙透射。
