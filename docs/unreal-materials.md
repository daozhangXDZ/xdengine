# 从 Unreal Engine 5.7 材质系统看 XD 的 PBR 与风格化着色

**建议先让同一组表面参数分别驱动物理着色和风格化着色，再做可组合的材质图。** 用带划痕的车漆检查这个划分。划痕遮罩决定哪里有漆，漆厚决定底色如何衰减，灯光与视角决定能看到哪条高光，漫画轮廓还可能需要相邻像素的物体编号。四种数据的生命周期和降级方式不同。

本文固定对照 UE 5.7，XD 取 [M1 与最初九项材质实验](baselines/materials.md)为基线。功能号见[能力清单](engine-inventory.md)。UE 行为依据 Epic 文档和讲义，未搭建 UE 工程做跨引擎像素或速度对测。文中的建议和验收项均为研究方案。后续 XD 的实现与实测见[白炉与插画记录](baselines/shading.md)。

## 先确定走哪条路径

[5.7 发布说明][release]将 Substrate 列为生产可用。[迁移说明][sub]进一步区分了三件事。

- 新建项目默认启用 Substrate，通常用 Blendable GBuffer，部分汽车和建筑模板选 Adaptive。原先未启用的旧工程升级仍沿用原路径。
- 启用后，旧根节点可以保留，编译器负责转换。显式执行 Convert to Substrate 才会改写材质图并连接 `Front Material`。改写后再关项目开关可能渲染为黑色。比较前应保留原资产。
- 项目开关、图上的节点、设备实际使用的存储格式要分别记录。跨机复现还需保存渲染路径、质量档、静态参数和简化报告。

## 固定着色模型怎样解释输入

旧根节点用三个独立选择决定有效输入。[Material Domain][properties] 选求值位置，包括表面、延迟贴花、灯光函数、体积、后处理、UI 和虚拟纹理。[Blend Mode][blend] 决定如何写入背景。[Shading Model][models] 决定同名数据在光照中的含义。

| UE 5.7 模型 | 关键输入与行为 | XD 回归样例或缺口 |
| --- | --- | --- |
| Unlit、Default Lit | Unlit 用 Emissive 输出颜色。照亮邻物另依赖 GI 或烘焙。Default Lit 处理受光表面、镜面与间接光 | [GLB 导入][glb]的 unlit 输出基础色。用 `camera` 的有光照材质核对基础色、法线、金属度和粗糙度 |
| Clear Coat | 涂层强度、粗糙度和可选底层法线。Epic 示例中的闪片由材质图单独生成 | `lacquer` 分别关涂层和闪片。在 [patina](baselines/layers.md) 用两套法线与独立高光宽度检查[双法线](https://dev.epicgames.com/documentation/en-us/unreal-engine/using-dual-normals-with-clear-coat-in-unreal-engine)响应 |
| Subsurface、Preintegrated Skin、Subsurface Profile | 前两者用次表面颜色，预积分皮肤偏向低成本。[Profile][sss] 走屏幕空间，Opacity 控制扩散权重，Metallic 槽位让给配置数据 | `wax` 分离镜面与漫反射。侧光扩散、薄耳逆光、金属零漫反射要分开验证 |
| Two Sided Foliage、Cloth | 叶片以次表面颜色控制透光，布料以 Fuzz Color 和 Cloth 遮罩控制表面绒光 | `velvet` 可测绒光和经纬。翻转背面法线不足以还原叶脉透光 |
| Hair、Eye | 发丝有切向、散射和背光输入。眼睛的虹膜遮罩、深度与 UV 和眼球几何配套 | 先准备发束、眼球和匹配的几何输入，再谈着色误差 |
| Single Layer Water、Thin Translucent | 前者能在 Opaque 下表现水面。后者在同一通道保留白高光与染色背景。[薄片和实体玻璃][path]对折射方向的要求不同 | M05 用单面玻璃、厚度阶梯和离屏背景分测。原始 GLB 子集拒绝非 OPAQUE |
| [From Material Expression][expression] | 按像素从图中选择模型。示例在同一网格上按遮罩分配 Default Lit 和 Clear Coat | 适合材质分区。要在同一点看到两个独立高光，还须保留两份响应 |

**数值换算。** [物理材质指南][pbr]与[材质输入][inputs]中纯材质的金属度通常取 0 或 1，过渡区需说明遮罩语义。粗糙度控制反射分布，镜面强度影响法向反射率。对于空气中的无吸收介质，旧 Default Lit 的标量 `s = Specular` 可按 [Epic 换算示例][ior]及[玻璃说明][path]与 XD 对照。

```text
F0_dielectric = 0.08 s = ((η − 1) / (η + 1))²
η = (1 + √F0_dielectric) / (1 − √F0_dielectric)
F0_XD = mix(vec3(F0_dielectric), base_color_linear, metallic)
```

`s = 0.5` 对应 4% 和 `η = 1.5`。将 XD 测试里的 `η = 2.5` 反推得 `s ≈ 2.30`，超出旧标量范围，应报告损失或直接传 RGB F0。全金属端点由基础色决定，不能反推一个介质 IOR。[XD 编码][encode]中的 `ior` 只影响底层介质反射，单改它不会让相机看到玻璃后的物体。

**覆盖与几何。** 以下按[混合公式][blend]、[材质输入][inputs]和[贴花路径][decals]拆分。UE 默认长度单位为[厘米][units]，XD 几何用米。

- Opaque 覆盖背景，Masked 按阈值丢弃片元。Translucent 用 `αS + (1−α)D`，AlphaComposite 用预乘色 `S′ + (1−α)D`。Additive 相加，Modulate 相乘。AlphaHoldout 只能在支持的透明接收面上挖空。透明混合公式本身不提供受光、阴影或折射。
- World Position Offset 在世界空间移动顶点，原包围盒可能造成错误剔除或阴影。Pixel Depth Offset 改片元深度。建议用同一形变函数生成主视图和阴影顶点，并保留前帧形变供速度计算。单改像素深度无法补出新轮廓。
- DBuffer 先写底色、法线、粗糙度等属性，由基础通道读入。接收面的 Decal Response 决定写哪些属性。M06 先测两个贴花相交、法线叠加和投影穿墙，低档可烘入纹理或用局部网格。

## Substrate 里一块漆面怎样求值

[Slab BSDF][sub] 描述一个界面及其下的介质。界面有着色法线、切线、粗糙度、各向异性、法向反射色 F0 和掠射色 F90。F90 主要控制色相和饱和度，F0 低于 0.02 时会衰减。单个界面可以按权重混合两个不同粗糙度的镜面瓣，也能加绒光。第二个镜面瓣没有独立的层厚，模拟透明漆罩住底色还要表达光穿过上层的过程。

### 遮罩、厚度和混合顺序

按 [Epic 的 SIGGRAPH 2023 讲义第 35–42 页][ops]和 [5.7 的混合示例][mix]，可用同一辆车构造四种对照。下式中 `f` 表示相同光照和视角下的线性响应，暂忽略空间滤波。

| 操作 | 语义和可见结果 |
| --- | --- |
| Horizontal Blend | 两块并排材料，以 `(1−w) f(A) + w f(B)` 混合，如裸金属与底漆。若先混参数再照明，`f(mix(A,B,w))` 一般不同，尤以锐利高光与宽高光的过渡最明显 |
| Vertical Layer | 透明漆叠在底漆上。上层反射并调制抵达底层和返回眼睛的光。上层厚度归零时，仍可见界面高光 |
| Coverage Weight | 以 `c` 控制上层存在的面积。理想独立覆盖下，结果为 `c f(有漆) + (1−c) f(无漆)`。覆盖归零时上层高光也消失 |
| Add、Select | [Add][sub] 直接相加可能增能。Select 选择一支并强制参数合并，最后只求一个 closure。专用 Hair、Eye 等 BSDF 不能任意接入上述算子，5.7 文档列明支持 Slab 和 Simple Clear Coat |

**厚度的数值参照。** [平均自由程][mfp] `ℓ` 是光在介质中发生吸收或散射前行进的平均距离。均匀介质、法向单程、只计未经散射的直达光时，按 [Beer 定律][beer]逐通道计算，长度须同单位。

```text
σt = σa + σs           ℓ = 1 / σt
T(d) = exp(−d / ℓ)     ℓ = −d / ln T(d)   (d > 0, 0 < T < 1)
```

当 `d = ℓ`，直达光剩约 36.8%。若 1 mm 的目标透射率为 0.5，2 mm 应为 0.25。固定正厚度下，T 趋于 0 或 1 时 ℓ 分别趋于 0 或无穷。该对照排除了界面反射、光路折弯及散射入射线的贡献，不能把整块漆面的最终颜色套入公式。

[UE 5.7][sub] 的 SSS MFP 以 RGB 厘米输入，Transmittance-To-MeanFreePath 按给定厚度和法向透射色换算。Simple Volume 对透射用指数衰减，散射另用拟合。垂直叠层上部若有介质散射，采用 Simple Volume。底层还可选 Wrap、Two-Sided Wrap 或 Diffusion。后者受路径和平台限制，不支持时退到无散射漫反射。XD 的 [`diffusion_mm`][finish] 控制屏幕扩散核形状，换单位也不会变成 MFP。

### 着色器实际保留什么

[Epic 的树求值与简化示例][tree]中，先从子节点向上汇总覆盖、透射等统计量，再从各 Slab 沿祖先路径计算到视点的权重和上层透射影响。供后续光照求值的一份局部散射数据称为 closure。多个镜面瓣可以属于同一个 closure。预先合并参数能减少存储和逐灯求值，却可能抹掉两套法线或反射宽度。可先用正交拉丝的两块金属检查高光方向是否丢失。

- **Blendable** 使用固定存储，超出一个 closure 时合并。按[5.7 简化说明][sub]，Fuzz 与次表面同时启用时优先 Fuzz，各向异性可独立开启。独立 F90、逐像素 MFP 扩散、Glints 等会丢失。启用 Glints 还需 `r.Substrate.Glints=1`。
- **Adaptive** [逐像素编码可变格式][gbuffer]。5.7 列出的设备包括桌面 SM6、Xbox Series 及 PS5 系列，SM5 等回退到 Blendable。按项目与平台的 closure 上限及字节预算简化，常规策略取两个数量上限的较小值。调试时同时看 `r.Substrate.MaxClosureCount` 和 `r.Substrate.BytesPerPixel`，后者文档默认 80 B/像素。它是简化预算，不能据此断言每像素都实占 80 B。[Substrate 面板和可视化][sub]可查合并原因、实际数量及字节数。
- **XD Forward** 在片元内求值。[材质表][encode]加入[薄片背光](baselines/amber.md)后每条 256 B，由绑定该条目的图元共享。它与 UE 的每像素存储口径不同。[XD 额外附件][cost]中，四重采样下的扩散额外需要 48 B/像素，1920 × 1080 约 94.9 MiB，已接近 [W1 瞬态附件与历史 96 MiB 的设计预算](performance.md)。优先测附件生命周期和按需分配，再决定是否增加常驻缓冲。

**建议给 M03 的降级配一张误差图。** 固定相机、灯光和几何，分别保存两种材料单独渲染的线性图 A、B。关掉扩散、反射回读及色调映射，在同一表面以 `w = 0.5` 做水平混合。用 `0.5 A + 0.5 B` 检查完整求值，再与参数合并版比较峰值、半高宽和区域 RMSE。端点 0 和 1 应还原相应原图。这个参照只适用于独立面积混合，不能用它给垂直叠层打分。

## 材质图、实例和编译预算

| 变化频率 | UE 5.7 的入口 | XD 的设计选择 |
| --- | --- | --- |
| 资产结构 | [Material Functions][functions] 复用子图。[Material Layers][layers] 在实例编辑器里排序、替换层及混合资产，传递 Material Attributes | 编写工具可输出有类型和单位的参数。属性堆栈和多层散射要分开声明，避免把每行 `finishes` 误作一层 |
| 编译期 | [Static Switch][switch] 编译时剔除未选分支，用到的静态组合各需编译。[Custom HLSL][custom] 可能阻碍材质编译器做常量折叠 | 先按顶点布局、附件、混合和深度状态区分管线。常用值保留为数据。九个布尔开关若完全独立已有 512 种组合，增加静态分支前先统计真实使用集 |
| 资产或运行时 | [MIC 与 MID][instances] 分别提供预设与运行时可改实例。[参数集合][collection] 传全局标量和向量，[Custom Primitive Data][primitive] 传逐图元覆盖 | [Session::edit_finish][session] 校验后更新共享表的一行。改名或让镜像、扩散跨过零值边界须重载。建议让对象独有颜色、风格索引走实例数据，避免修改同名绑定的所有物件 |

用 [Material Analyzer][analyzer] 查静态覆盖重复的实例。XD 可记录运行中真正创建的管线数、首帧编译时间、每帧上传字节与绘制数，另记稳态 P95。减少变体是否划算，还要在同一 GPU 上检查片元分支、纹理采样和过绘。

## PBR 与 NPR 在哪里分开

**共享表面求值。** [M1 Forward][forward] 从 UV0 采样基础色、粗糙度 G、金属度 B 与法线，得到世界空间法线、切线和视向。可在此处输出调试值。随后分别处理物理反射或艺术化的明暗响应。把物体 ID 和风格索引独立于材质槽保存，才能让使用同一块布的两件衣服彼此描边。

**PBR 保留可积分的对照。** [Karis 的 UE4 讲义][karis]用 GGX、`α = roughness²`，并把环境镜面近似拆成预滤环境和二维 BRDF 积分表。预滤时令视向与法线一致会损失掠射长高光。该文描述 2013 年方案，不代表 UE 5.7 每条路径的实现。XD [原始 GGX][wgsl]用高度相关 Smith 可见性，基础粗糙度下限 0.06，清漆下限 0.065。原有光箱是解析亮条，验收 IBL 时要另用恒定白环境与窄亮条环境，比较线性方向反照率以及掠射高光宽度。

**NPR 分开控制光照与线条。** 下表为基于接口的实验建议。

| 目标 | UE 5.7 的可用数据和限制 | XD 最小输入与回退 |
| --- | --- | --- |
| 明暗分区、风格高光 | [Curve Atlas][curve] 把颜色曲线打包成查找纹理。[LightVector][vector] 仅供 Light Function 和 Deferred Decal 使用，普通 Surface 图不能依靠它取得逐灯方向 | 在 Forward 的灯光计算处用 `N·L` 查色带，阴影可见度另乘。高光用 `N·H` 或物理瓣单独控制。缺曲线时用显式阈值或恢复连续受光 |
| 边缘光 | [PixelNormalWS 和 CameraVectorWS][vector] 可构造视角响应 | 例 `(1−saturate(N·V))^p`。几何法线和细节法线各跑一遍，检查经纬细节引起的闪烁。边缘光不能识别遮挡边界 |
| 轮廓、遮挡与选中对象 | [后处理材质][post] 可读 PostProcessInput0 和 Custom Depth / Stencil。UE [Forward][ueforward] 不能采样延迟 GBuffer。Adaptive 下普通 [SceneTextureLookup][gbuffer] 只返回首个 closure，不能重建所有层或逐灯贡献 | 需要显式的线性深度、约定空间的法线及离散 ID。缺 ID 时只画深度轮廓，缺深度时关闭。按实际输入尺寸换算像素宽度，单测 MSAA 混合边缘。色调映射前后分别检查线色和曝光响应 |

## 用最初九项实验做回归

[参数与开关](../web/features.json)、[着色代码][forward]和[扩散代码][diffusion]可交叉核对。下列命令从仓库根目录运行。[检查脚本](../scripts/check-materials.py)将 PNG、线性 PFM 和 `checks.json` 写入 `artifacts/material-checks/`。最后一条故意选了不支持的路径，即使关闭开关，非空的 `finishes` 仍应让校验非零退出。

```sh
./xd inspect wax
./xd validate lacquer --set /finishes/0/coat=0
python3 scripts/check-materials.py
./xd validate wax --set /render/finishes=false --set '/render/path="reference"'
```

| 场景与功能号 | 现有行为 | 面向生产的追加验收 |
| --- | --- | --- |
| `patina` · M02、M03 | `coat` 乘 B 通道，漆厚乘 A 通道，RG 与底层法线分别旋转。用 0、0.5、1 的面积权重对照平板输出 | 加任意多层界面、多次回弹、带色介质和掠射能量验证 |
| `clay` · M01 | EON 的独立粗糙度、方向反照率和 Lambert 极限 | 联合镜面和粗糙漫反射的白炉与材质拟合 |
| `lacquer` · M03 | `coat` 沿未扰动的表面法线求独立 GGX，`flakes` 为 UV 单元微面并随像素足迹淡出 | 固定曝光，独立扫覆盖率和层厚。比较划痕内外的窄峰、宽峰及转动时闪点方差 |
| `film` · M03 | `iridescence` 使用纳米膜厚和二阶干涉近似。UE [Thin-Film][sub] 辅助节点输出 F0、F90 | 同时扫角度与膜厚，零厚恢复基底。对照波长积分，单列近掠射色差 |
| `velvet` · M03、M04 | `anisotropy` 用非负强度和弧度旋转，`sheen` 用 Charlie 绒光，`weave` 调整微法线和切向。[UE Slab][sub] 以正负表示主轴 | 关闭经纬和闪片，旋转 90° 检查方向互换，各向异性为零时旋转应无影响。用镜像 UV、逆光和远景区分接缝、透射和条纹混叠 |
| `wax` · M01、M04 | `ior` 调底层 F0。`subsurface` 控制两次 13 点扩散，限制在可见面，半径上限 80 px | 重跑黑介质法向比值、全金属和跨轮廓对照。改变相机距离，记录何时触及半径上限。关闭全部扩展应无扩散通道 |
| `mirror` · L09 | `mirror` 触发水平盒顶的一跳镜像视图，镜中不再扩散 | 固定地标测重投影误差，检查主视锥外物体和裁剪面。关闭后 `mirror_draws` 应归零 |

[已有读回记录](baselines/materials.md)验证了开关、若干解析边界及同机 M4 Pro 上的 Metal 和 Chromium WebGPU 行为。全图有差异只能证明功能生效。追加验收应保留区域误差、观察角、分辨率、降级原因及目标机数据，按[测量协议](performance.md)分开同步等待、GPU 时间和浏览器帧间隔。

[release]: https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-engine-5-7-release-notes?application_version=5.7
[sub]: https://dev.epicgames.com/documentation/en-us/unreal-engine/overview-of-substrate-materials-in-unreal-engine?application_version=5.7
[properties]: https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-engine-material-properties?application_version=5.7
[blend]: https://dev.epicgames.com/documentation/en-us/unreal-engine/material-blend-modes-in-unreal-engine?application_version=5.7
[models]: https://dev.epicgames.com/documentation/unreal-engine/shading-models-in-unreal-engine?application_version=5.7
[sss]: https://dev.epicgames.com/documentation/unreal-engine/subsurface-profile-shading-model-in-unreal-engine?application_version=5.7
[path]: https://dev.epicgames.com/documentation/unreal-engine/path-tracer-in-unreal-engine?application_version=5.7
[expression]: https://dev.epicgames.com/documentation/unreal-engine/from-material-expression-shading-model-in-unreal-engine?application_version=5.7
[pbr]: https://dev.epicgames.com/documentation/en-us/unreal-engine/physically-based-materials-in-unreal-engine?application_version=5.7
[inputs]: https://dev.epicgames.com/documentation/unreal-engine/material-inputs-in-unreal-engine?application_version=5.7
[ior]: https://dev.epicgames.com/community/learning/tutorials/yG4z/unreal-engine-how-to-convert-index-of-refraction-ior-values-into-an-unreal-material-s-specular-value
[decals]: https://dev.epicgames.com/documentation/unreal-engine/decal-materials-in-unreal-engine?application_version=5.7
[units]: https://dev.epicgames.com/documentation/unreal-engine/units-of-measurement-in-unreal-engine?application_version=5.7
[ops]: https://advances.realtimerendering.com/s2023/2023%20Siggraph%20-%20Substrate.pdf#page=35
[mix]: https://dev.epicgames.com/community/learning/tutorials/6vxD/unreal-engine-interlude-metallic-representation-and-interpolation
[mfp]: https://www.pbr-book.org/4ed/Volume_Scattering/Volume_Scattering_Processes
[beer]: https://www.pbr-book.org/4ed/Volume_Scattering/Transmittance
[tree]: https://advances.realtimerendering.com/s2023/2023%20Siggraph%20-%20Substrate.pdf#page=44
[gbuffer]: https://dev.epicgames.com/documentation/unreal-engine/programming-with-substrate-gbuffer-formats?application_version=5.7
[functions]: https://dev.epicgames.com/documentation/unreal-engine/material-functions-in-unreal-engine?application_version=5.7
[layers]: https://dev.epicgames.com/documentation/unreal-engine/using-material-layers-in-unreal-engine?application_version=5.7
[switch]: https://dev.epicgames.com/documentation/unreal-engine/material-parameter-expressions-in-unreal-engine?application_version=5.7
[custom]: https://dev.epicgames.com/documentation/unreal-engine/custom-material-expressions-in-unreal-engine?application_version=5.7
[instances]: https://dev.epicgames.com/documentation/unreal-engine/instanced-materials-in-unreal-engine?application_version=5.7
[collection]: https://dev.epicgames.com/documentation/unreal-engine/using-material-parameter-collections-in-unreal-engine?application_version=5.7
[primitive]: https://dev.epicgames.com/documentation/en-us/unreal-engine/python-api/class/MaterialExpressionScalarParameter?application_version=5.7
[analyzer]: https://dev.epicgames.com/documentation/unreal-engine/unreal-engine-material-analyzer-tool?application_version=5.7
[karis]: https://blog.selfshadow.com/publications/s2013-shading-course/karis/s2013_pbs_epic_notes_v2.pdf
[curve]: https://dev.epicgames.com/documentation/unreal-engine/curve-atlases-in-unreal-engine-materials?application_version=5.7
[vector]: https://dev.epicgames.com/documentation/unreal-engine/vector-material-expressions-in-unreal-engine?application_version=5.7
[post]: https://dev.epicgames.com/documentation/unreal-engine/post-process-materials-in-unreal-engine?application_version=5.7
[ueforward]: https://dev.epicgames.com/documentation/unreal-engine/forward-shading-renderer-in-unreal-engine?application_version=5.7
[glb]: ../crates/xd-scene/src/import.rs
[encode]: ../crates/xd-render/src/forward/finish.rs
[finish]: ../crates/xd-scene/src/finish.rs
[cost]: materials.md
[session]: ../crates/xd-lab/src/lib.rs
[forward]: ../crates/xd-render/src/forward.wgsl
[wgsl]: ../crates/xd-render/src/finish.wgsl
[diffusion]: ../crates/xd-render/src/diffusion.wgsl
