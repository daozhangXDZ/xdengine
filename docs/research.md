# XD Engine 渲染研究与实验指南

[材质专项](materials.md)和[次表面散射研究](subsurface-research.md)补充了各项算法、引擎近似、失败样例和[实测记录](baselines/materials.md)。

**先把光算对，再决定每帧能省掉哪些计算。** 建议让 Rust 离线参考器、浏览器实时管线和高端光追实验读取同一份场景快照。用可收敛的路径追踪给出参照，用 WebGPU 光栅管线建立可交付的画质下限，逐项测量动态全局光照（GI）、光线追踪（RT）与时域重建的收益。

多灯、Render Graph、TBDR、GPU 提交、IBL、探针和加速的论文与验收见[后期实验](pipeline.md)。阅读顺序与[实际研发阶段](roadmap.md)分开记录。

下文按依赖排序，记录截至 2026-12-28 核对的资料和建议实验。书籍用于推导，论文用于复现实验，SIGGRAPH **Advances** 课程和 GDC 演讲用于分析生产取舍，规范和锁定版本的源码决定接口边界。表中的设计、预算算例和验收办法均待验证，不代表引擎已经实现这些功能。

| 何时读 | 要回答的问题 | 进入下一步前要留下的证据 |
| --- | --- | --- |
| 开始定义场景与材质时 | 同一盏灯在两个后端是否同样亮 | 解析解、线性 HDR 图、相机与材质参数 |
| 第一条实时光栅管线能出图后 | 粗糙度、环境光、阴影和局部灯的误差分别多大 | 分量图、全灯对照、时间与内存分解 |
| 相机及对象能运动后 | 历史像素属于谁，哪些区域必须重采样 | 重投影误差图、遮挡显露掩码、物理回放 |
| 需要屏外信息时 | 烘焙探针、动态探针和逐像素追踪各解决什么 | 射线命中对照、薄墙漏光与灯光变化响应曲线 |
| 可见性查询和重建已稳定后 | 在相同帧时内，重采样能否减少误差 | 多种子比较、未经滤波的结果、时间序列和降级路径 |

材质研究可沿 [Unreal 的材质域与叠层](unreal-materials.md)、[写实反射与白炉公式](shading-models.md)、[非真实感的色调、笔触与时间](npr.md)三条线阅读。已实现部分附[输出与测量](baselines/shading.md)。

## 1. 从 PBRT 建立可检查的参照

以 Pharr、Jakob、Humphreys 的 [《Physically Based Rendering》第四版目录](https://pbr-book.org/4ed/contents) 为主线。第一轮只做不透明三角形、针孔相机、漫反射、面光源和环境光。参考器首版可用 CPU、线性 RGB 和高精度运算。与 PBRT 的光谱结果比较前，记录光源谱、RGB 色彩空间、白点、相机响应和重建滤波的差异。

| 章节与原始材料 | 最小实验和容易错的地方 |
| --- | --- |
| 第 4、5 章辐射度、色彩、相机与胶片 | 固定场景单位、视场角、像素中心和曝光。无阻挡、无自发光的朗伯面在均匀入射辐亮度 `L` 下，出射辐亮度应为 `ρL`。另测点灯距离加倍时正入射辐照度降为四分之一。两项都在色调映射前断言。 |
| [§2.2 降方差与多重重要性采样](https://pbr-book.org/4ed/Monte_Carlo_Integration/Improving_Efficiency)、[§12.6 光源抽样](https://pbr-book.org/4ed/Light_Sources/Light_Sampling)、[§13.4 路径追踪](https://pbr-book.org/4ed/Light_Transport_I_Surface_Reflection/A_Better_Path_Tracer) | 依次启用 BSDF 采样、显式直接光采样和 MIS。对面光源将选灯概率乘以条件概率密度，比较权重前统一到立体角测度。点光源单独处理。用微小亮灯和大面积暗灯检查漏乘选灯概率、重复累计发光命中、俄罗斯轮盘补偿错误。 |
| [§6.8 舍入误差](https://pbr-book.org/4ed/Shapes/Managing_Rounding_Error)、[§7.3 BVH](https://pbr-book.org/4ed/Primitives_and_Intersection_Acceleration/Bounding_Volume_Hierarchies)、[Woop 等，JCGT 2013](https://jcgt.org/published/0002/01/05/) | 先逐三角形求交，再做基于表面积启发式的包围盒层次结构（BVH）。覆盖共享边、细长三角形、掠射、非均匀缩放与大坐标。按误差界和几何法线偏移次生射线起点，检查固定偏移造成的自交和漏光。 |
| [§9.6 微表面模型](https://pbr-book.org/4ed/Reflection_Models/Roughness_Using_Microfacet_Theory)、[Heitz，JCGT 2018](https://jcgt.org/published/0007/04/01/) | 实现 GGX 可见法线采样。用直方图比较采样分布和 PDF，用独立数值积分核对半球反射率。法线密度变换为反射方向密度时要带雅可比，保留无效反射样本的概率质量。 |
| [§15.1 GPU 路径追踪](https://pbr-book.org/4ed/Wavefront_Rendering_on_GPUs/Mapping_Path_Tracing_to_the_GPU) | 先有单内核版本，再把求交、命中着色和阴影射线拆成队列。对比每跳活跃射线数、队列读写量、溢出与 GPU 耗时。按像素、样本、路径深度和维度索引随机数，让调度重排不改变样本。 |

**第一组对照**可用程序生成的开口盒。放置红绿侧墙、可移动白板、顶棚矩形灯和金属球。依次保存直射、仅一次间接反弹和多次反弹。移入白板应同时改变遮挡与染色。每张图保留参数、线性浮点输出、独立种子的均值与方差。用两批独立参考图之间的差异估算噪声底，避免把随机波动归因于着色器。

## 2. 用光栅管线分离材质、几何和照明误差

### 材质与环境光

- **输入约定**按 [glTF 2.0 材质规范](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#materials) 测试。基础色与自发光贴图的 RGB 先从 sRGB 解码，金属粗糙度图按线性数据读取，G 是粗糙度，B 是金属度。测试纹理采样与常量输入等价、法线切线基方向、镜像 UV、双面和透明裁剪。阴影与光追共用裁剪语义。
- **实时近似**先读 [Burley 的 Disney 着色课程讲义，2012](https://www.disneyanimation.com/publications/physically-based-shading-at-disney/)，再读 [Karis 的实时着色课程讲稿，2013](https://blog.selfshadow.com/publications/s2013-shading-course/karis/s2013_pbs_epic_slides.pdf)。明确感知粗糙度到 GGX 参数的转换，统一直接光、环境预滤波、BRDF 查找表和参考器。用旋转的高亮环境贴图与数值积分比较 split-sum 近似，重点观察掠射方向的高光形状。
- **能量与细节**读 [Heitz 等的多次散射微表面论文，SIGGRAPH 2016](https://eheitzresearch.wordpress.com/240-2/)。在均匀白环境中扫描粗糙度和视角，区分单次散射的能量损失与实现错误。仅对理想无吸收且计入全部散射的模型要求能量闭合。等时域重建可靠后，再按 [Pharr 等，I3D 2024](https://research.nvidia.com/labs/rtr/publication/pharr2024stochtex/) 对比先滤纹理与随机采样后再滤着色结果，记录高频法线造成的偏差和闪烁。

### 几何、灯光与阴影

| 资料 | 候选实现 | 比较方法 |
| --- | --- | --- |
| [SIGGRAPH Advances 2015，GPU-Driven Rendering Pipelines](https://advances.realtimerendering.com/s2015/index.html) 与 [2021，Nanite 讲稿](https://advances.realtimerendering.com/s2021/Karis_Nanite_SIGGRAPH_Advances_2021_final.pdf) | 从 CPU 视锥剔除、实例批次和离散 LOD 开始。随后独立评估 GPU 实例压缩、分层深度遮挡、几何簇与按需加载。 | 与关闭剔除的深度和实例 ID 图比较。快速转身、穿门、遮挡物移开时检查误剔。记录实际提交次数、上传字节、三角形数和峰值驻留量。 |
| [Olsson 等，Clustered Deferred and Forward Shading，HPG 2012](https://diglib.eg.org/items/6342d4d6-5220-4376-a5c6-a153058f4a3c) | 先用逐像素遍历全部局部灯作基准，再按屏幕块和深度分层建灯表。前向和延迟路径复用同一组灯光数据。 | 对稀疏室外、灯光密集走廊与透明物体比较。记录每簇灯数分位值与溢出次数，溢出簇回退全量计算，避免灯光无声消失。 |
| [GPU Gems 3 第 10 章，分区阴影贴图](https://developer.nvidia.com/gpugems/gpugems3/part-ii-light-and-shadows/chapter-10-parallel-split-shadow-maps-programmable-gpus) 与 [Heitz 等，LTC，SIGGRAPH 2016](https://eheitzresearch.wordpress.com/415-2/) | 方向光从级联阴影、稳定投影和 PCF 开始。矩形灯单独试验线性变换余弦分布（LTC）近似。 | 相机缓慢平移时观察级联接缝、阴影抖动、悬浮与自阴影。LTC 先和无遮挡面光源积分比较，有遮挡时另测可见性。 |
| [Zhang 等，Eurographics 2025](https://research.nvidia.com/labs/rtr/publication/zhang2025many-light/) 与 [SIGGRAPH Advances 2025，HypeHype 讲稿](https://advances.realtimerendering.com/s2025/content/s2025_stb_lighting_v1.1_notes.pdf) | 若主要开销来自多灯阴影，分别试验按贡献挑选高分辨率阴影图和大小屏幕块两级重采样。前者还要给剩余灯提供低成本阴影近似。 | 同样数量的阴影纹素和相同帧时下，对比按距离选灯。测移动聚光灯、突然转身、细栏杆投影和低概率亮灯的响应延迟。 |

## 3. 先确定光照信息从哪里来，再选择追踪方法

**GI 描述间接光传输，RT 提供沿射线查找几何的手段。** 对每个像素分别输出直接漫反射、直接镜面、间接漫反射和间接镜面。每个分量都要能显示来源、有效性和历史年龄。环境光、屏幕空间命中、世界空间缓存和路径追踪若覆盖了相同的光路，应在同一分量内替换或按置信度混合，避免重复加亮。

### 屏幕空间和世界空间如何互补

1. **先做有明确失效条件的基线。** 烘焙漫反射探针或光照贴图提供静态间接光，预滤环境与局部反射探针提供镜面后备。参考 [GTAO 技术报告，Activision 2016](https://research.activision.com/publications/archives/atvi-tr-16-01practical-realtime-strategies-for-accurate-indirect-occlusion) 和 [Stochastic Screen-Space Reflections，SIGGRAPH Advances 2015](https://advances.realtimerendering.com/s2015/index.html)。AO 只调节约定的间接遮蔽项，不能凭空产生彩色反弹光。屏幕空间反射遇到屏外、几何厚度不明或深度不连续时降低置信度。用镜中逐渐离屏的亮物体验证过渡。
2. **优先试验小范围的动态漫反射探针。** 读 [Majercik 等，DDGI，JCGT 2019](https://jcgt.org/published/0008/02/01/) 和[生产扩展，JCGT 2021](https://jcgt.org/published/0010/02/01/)。先做单层规则网格，按方向存辐照度和距离矩，以可见性权重跨探针插值。固定每帧更新配额，轮换探针，随后测试偏置、状态分类与多级网格。以 8 × 4 × 8 个探针、每帧更新四分之一、每次 32 条射线试算，每帧有 2,048 条探针射线，另计命中着色与阴影查询。开关灯记录亮度达到最终变化量 90% 所需帧数，薄墙两侧测暗室漏光。
3. **用实测瓶颈筛选缓存表示。** 若空区域消耗大部分探针预算，读 [Apers，Shipping Dynamic GI in Frostbite，SIGGRAPH Advances 2024](https://advances.realtimerendering.com/s2024/content/EA-GIBS2/Apers_Advances-s2024_Shipping-Dynamic-GI.pdf)，比较按表面分配的 surfel 缓存。若命中材质计算过贵，读 [Lumen，SIGGRAPH Advances 2022](https://advances.realtimerendering.com/s2022/index.html)，单测表面缓存和距离场查询。三者分别记录内存、更新流量、新显露表面的收敛时间和薄几何误差，避免一次切换多个变量。
4. **最后评估稀疏的逐像素追踪。** [GDC 2024，Raytracing in Snowdrop](https://www.gdcvault.com/play/1034763/) 讨论屏幕空间先行和后续降噪。[SIGGRAPH Advances 2025 的 Ray Tracing the World of Assassin’s Creed Shadows](https://advances.realtimerendering.com/s2025/) 给出小窗、植被、薄墙等压力场景。试验从低粗糙度反射和接触阴影切入，每帧分别记录屏幕命中率、进入世界空间的射线数和回退比例。窄镜面反射单独评估，漫反射辐照度探针无法保留其方向细节。

### Rust 与 WebGPU 的实际边界

| 边界及来源 | 工程推论 |
| --- | --- |
| [WebGPU 的 GPUFeatureName](https://www.w3.org/TR/webgpu/#enumdef-gpufeaturename)、[wgpu 26.0.1 的 Features](https://docs.rs/wgpu/26.0.1/wgpu/struct.Features.html)、[本仓设备申请](../crates/xd-rhi/src/lib.rs) | 浏览器主线使用光栅和计算着色器。该版 wgpu 将 `EXPERIMENTAL_RAY_TRACING_ACCELERATION_STRUCTURE` 与 `EXPERIMENTAL_RAY_QUERY` 分列为原生 Vulkan 实验特性。适配器报告可用、设备申请启用、实际查询通过三步分别记录。浏览器管线不依赖这两个特性。升级依赖时重新核对。 |
| [wgpu 26.0.1 的 Limits](https://docs.rs/wgpu/26.0.1/wgpu/struct.Limits.html) | 用默认值审查资源布局，例如每着色阶段 8 个存储缓冲区、单个存储缓冲区绑定 128 MiB、每工作组 256 个调用。实际按设备申请结果检查。假设每像素 32 字节的历史记录，1920 × 1080 双缓冲约 126.6 MiB，3840 × 2160 单缓冲约 253.1 MiB。后者超出默认单绑定上限。优先试半宽半高、分块或拆分字段，单独统计瞬时资源。 |
| [WGSL 一致性规则](https://www.w3.org/TR/WGSL/#uniformity) 和 [WebGPU 规范](https://www.w3.org/TR/webgpu/) | 含工作组屏障的内核让越界线程屏蔽读写并继续参加同步，跨工作组阶段通过独立 dispatch 排序。光追命中着色明确纹理 LOD，避免依赖片元隐式导数。先保留 f32 无子组版本，再按设备验证半精度、子组及时间戳查询。 |

建议让 **CPU 穷举、CPU BVH、WGSL 软件 BVH、可选原生硬件查询** 共用一套回放测试。定义最近命中与区间内是否被遮挡两种语义，统一射线区间、实例 ID、三角形 ID、重心坐标、正反面和透明裁剪。Web 端先上传 CPU 构建的静态网格 BVH，沿树迭代遍历，统计栈深、溢出、节点访问和三角形测试次数。溢出触发诊断和可靠回退，不得当作无遮挡。多实例后拆分网格与实例两级结构，刚体运动先更新实例层，变形网格再比较重拟合与重建。

[GDC 2026，All Rays Lead to Rome](https://gdcvault.com/play/1035731/All-Rays-Lead-to-Rome) 介绍按 GPU 命中反馈管理加速结构。可在数据规模超过预算后验证这一假设。先保留低精度代理覆盖冷门对象，再按反馈提升精度，测试突然转身与高速穿行时漏掉的遮挡物。

## 4. 把时域重建和物理回放放在同一条时间轴上

- **运动输入。** 参考 [Fiedler 的固定步长文章](https://gafferongames.com/post/fix_your_timestep/)。保留相邻物理步的位姿用于插值，另存上一帧实际提交渲染的相机、实例与骨骼姿态。用同一段固定步长输入分别以 30、60、变动帧率回放。在相同物理步比较状态，在相同显示时刻比较重投影。瞬移、镜头切换、实例 ID 回收时作废受影响的历史。
- **物理解算。** [Catto 的 GDC 2006 顺序冲量](https://box2d.org/files/ErinCatto_SequentialImpulses_GDC2006.pdf) 和 [GDC 2013 连续碰撞](https://box2d.org/files/ErinCatto_ContinuousCollision_GDC2013.pdf) 可用于设计堆叠、摩擦与高速穿墙测试。三维版本额外检查转动惯量、切向摩擦和关节漂移。有柔性约束需求后再按 [Macklin 等的 XPBD 论文](https://matthias-research.github.io/pages/publications/XPBD.pdf) 比较步长、顺应度和迭代次数。渲染端只消费快照，碰撞代理与视觉网格分别维护。
- **先验证重投影。** [Yang 等的 TAA 综述，2020](https://research.nvidia.com/labs/rtr/publication/yang2020survey/) 将问题拆成样本累积与历史验证。建议约定无抖动的 `motion = previous_uv - current_uv`，查历史纹理时另处理两帧抖动差。显示重投影后深度差、法线差、实例不匹配、历史权重与裁剪比例。单测移动物体、移动相机和两者抵消的情况。
- **再做降噪。** 依 [Schied 等的 SVGF 论文，2017](https://research.nvidia.com/labs/rtr/publication/schied2017spatiotemporal/) 逐项启用时间累积、亮度矩估计与多尺度边缘保持滤波。保留原始信号和每轮滤波结果。漫反射和镜面反射分开处理，参考 [NRD 的输入约定](https://github.com/NVIDIA-RTX/NRD/blob/master/README.md) 检查粗糙度、运动与命中距离。镜面物体静止而倒影移动时，表面速度不足以定位历史高光。
- **最后做超分。** 按 [AMD FSR 2 集成文档](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/super-resolution-temporal/) 检查输入分辨率、深度方向、曝光、抖动和透明粒子的响应掩码。先与原分辨率 TAA、低分辨率空间上采样比较，分别关闭降噪器与超分的历史混合，排查两次累积造成的拖尾。厂商输入约定可作对照，WGSL 实现需独立验证。

## 5. 极限画质实验按失败模式选题

**进入条件**是已经能在相同场景、曝光和帧时下比较普通路径追踪、光源重要性采样与候选算法。对重采样先看未降噪的期望与方差，再看最终成片。不同实验各用独立开关，每轮只改变一个因素。

| 触发条件 | 论文或课程 | 下一项可证伪的实验 |
| --- | --- | --- |
| 少量阴影射线经常错过亮灯 | [PBRT 附录 A.2](https://pbr-book.org/4ed/Sampling_Algorithms/Reservoir_Sampling) 与 [Bitterli 等，ReSTIR，SIGGRAPH 2020](https://research.nvidia.com/labs/rtr/publication/bitterli2020spatiotemporal/) | 先在单像素做加权蓄水池抽样，再开时间、空间复用。记录选中样本、累计权重、候选数、目标函数和可见性。逐步检查分布与全灯求和结果。分别报告有偏近似的能量损失和降噪收益。 |
| 路径集中穿过小窗，间接光方差高 | [ReSTIR GI，2021](https://research.nvidia.com/publication/2021-06_restir-gi-path-resampling-real-time-path-tracing) 与 [Lin 等，GRIS，2022](https://research.nvidia.com/labs/rtr/publication/lin2022generalized/index.html) | 首先复用短漫反射路径，重算连接处几何项、测度转换和可见性。复用会引入相关性。对照无复用版本，分别检查静态长时间均值、移动遮挡偏差和空间相关噪声。 |
| 景深边缘或亚像素几何仍有锯齿 | [Area ReSTIR，SIGGRAPH 2024](https://research.nvidia.com/publication/2024-07_area-restir-resampling-real-time-defocus-and-antialiasing) | 把像素面积与镜头采样加入实验，对比高采样薄透镜参照。检查焦外高亮、遮挡交界与细线的闪烁，记录额外样本状态占用。 |
| 候选路径质量限制复用收益 | [Zeng 等，ReSTIR PG，SIGGRAPH Asia 2025](https://research.nvidia.com/labs/rtr/publication/zeng2025restirpg/) | 用已复用路径引导下一帧候选，保留基础提议分布覆盖新出现的光路。切换主光源测恢复帧数，判断引导是否放大过时信息。 |
| 路径重采样带宽高、画面出现相关噪声 | [Lin 等，ReSTIR PT Enhanced，I3D 2026](https://research.nvidia.com/labs/rtr/publication/lin2026restirptenhanced/) | 将互选邻居、基于采样足迹的重连接与重复样本检测分开对照。记录邻域读取量、有效连接率、重复率和整帧成本，不能直接移用论文加速比。 |
| LOD 切换后历史样本失效 | [Wang 等，Real-Time Level-of-Detail Rendering with ReSTIR，SIGGRAPH 2026](https://research.nvidia.com/labs/rtr/publication/wang2026levelofdetail/) | 从切换时丢弃历史的安全基线开始，再引入跨拓扑表面点映射。让相机往返穿过同一阈值，比较错误复用、亮度跳变与映射内存。 |
| 快速运动时显露区域噪声集中 | [Variable Rate Ray Tracing，SIGGRAPH Advances 2026 课程](https://www.advances.realtimerendering.com/s2026/) | 固定每帧总射线数，按历史失效与时间梯度重分配。与均匀采样比较新显露区域误差和帧时尾部，同时确认静止暗区仍能获得新样本。 |

## 6. 怎样判断一项实验值得合并

1. **固定输入。** 保存场景版本、种子、时间步、相机轨迹、分辨率、曝光、输出变换、构建版本、浏览器与 GPU 后端。至少覆盖材质球阵列、薄墙小窗、移动强光、镜面屏外物体、植被和刚体堆叠。每段包含静止、匀速运动、突变和恢复。
2. **分开报告偏差、观感和稳定性。** 在线性 HDR 中计算逐分量均方根误差与区域平均亮度偏差。固定显示条件后以 [FLIP 作者实现](https://github.com/NVlabs/flip) 输出感知误差图。运动段按参考序列扣除真实亮度变化，再统计重投影残差。新显露区域单列首帧误差与恢复帧数，避免全图平均值掩盖鬼影。
3. **做等时与等质两次比较。** 先固定帧时比较误差，再固定可接受的误差比较耗时。预热和首次管线创建单列，报告 CPU 提交、GPU 分阶段耗时、帧间隔 P50/P95/P99、瞬时内存与持久历史。无时间戳特性时标明只能得到的端到端数据，不把 CPU 编码耗时写成 GPU 耗时。
4. **留下可复查的决策。** 记录假设、对照、原始结果、失败截图、退化条件、可关闭的开关和适用设备。若只在某一设备或某类场景获益，保留为可选路径。数值容差由解析测试和参考图的噪声底确定，性能门槛由目标设备实测确定。

**复用边界。** [PBRT 在线书](https://pbr-book.org/4ed/contents) 页脚链接到 [CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/)，[pbrt-v4 源码仓库](https://github.com/mmp/pbrt-v4) 标注 Apache-2.0。建议按原理自行实现并链接原文。引入源码、查找表、模型权重、场景、贴图或演讲插图前逐件记录来源版本、许可、署名和再分发条件。论文可阅读、示例可下载都不足以判断附属资源能否随引擎发布。
