# 渲染能力清单与验收场景

特殊材质的实现粒度见[材质缺口与论文取舍](materials.md)。[机器清单](../web/features.json)对每个已接入的行为列出功能族、Demo 和关闭参数。

先确定每种画面需要哪些输入、在哪条路径能成立，再决定 XD Engine 要实现什么。主表按用户能观察到的结果排在一起。例如静态灯光贴图、体素全局光照、屏幕空间补光都能照亮背光面，但移动遮挡物时的结果不同。验收要保留这种差别。

## 范围与读法

| 固定文档基线 | 需要分别评估的路径 | 浏览器与移动边界 |
|---|---|---|
| [Unreal Engine 5.7][ED]（UE） | 默认桌面延迟、[桌面前向][E36]、[移动前向与延迟、关闭 HDR 的移动 XR][E]、独立的[路径追踪器][E6] | UE 列默认指桌面。移动表不含 Nanite、虚拟阴影图、硬件光追、Lumen、TSR、体积云和体积雾。部分高端 Android 可用[实验性桌面路径运行 Lumen][El]。这里没有 UE 浏览器原生运行的证明。 |
| [Unity 6.0 / 6000.0 功能对照][U]（[中文][Uc]） | **B** 为 Built-in，**U** 为 URP，**H** 为 HDRP。**三者**指这三条管线。以 6000.0 为准，不能外推至所有 Unity 6 小版本 | 官方表中 B、U 支持 WebGL、iOS、Android，H 不支持这三项。B 列后处理按 Post-Processing v2 包评估，U、H 有集成后处理。支持某平台不保证该管线所有功能可用。 |
| [Godot 4.6 路径对照][G]和[功能目录][Gf] | **F** 为 Forward+，**M** 为 Mobile，**C** 为 Compatibility。F、M 基于 RenderingDevice，C 基于 OpenGL | [此版 Web 导出][Gw]使用 C 和 WebGL 2.0。M 面向移动硬件，不能据此推断 M 可用于网页。切换到 C 可能改变环境、材质与灯光表现。 |

**证据约定**　每张表中 Unity 和 Godot 的列标题链接到该列各行共用的官方逐项清单，专页链接补充路径、例外或工作流。UE 的专题链接按行给出。“未核实”表示所查资料不足以认定有等价内置方案。没有路径标记的条目只表示引擎提供相关能力。相邻列的相似效果也可能采用不同算法。

**范围限制**　这里按功能族整理实时、离线、工具链和物理交互，不逐个列编辑器属性、控制台变量、历史版本、商城插件和厂商 SDK。名称与成熟度按上述版本。右列及末尾场景是项目建议，不代表已实现、已实测或已确定预算。

**移动 Lumen 的文档分歧**　[技术概述][E2]提到 Android Vulkan 的移动渲染器可用 Lumen，但[移动功能矩阵][E]对前向和延迟都标为不支持，[专项配置指南][El]又要求高端设备运行 Vulkan SM5 桌面路径。本表依照具体配置指南划定实验范围，常规移动路径不把它列为基线。

## 1. 绘制路径、相机与资源

| ID 与能力 | Unreal Engine 5.7 | [Unity B / U / H][U] | [Godot F / M / C][G] · [通用能力][Gf] | XD Engine 要求与降级建议 |
|---|---|---|---|---|
| R01 前向与延迟 | [桌面前向][E36]按视锥网格分配灯与反射，支持 MSAA，不能直接采样 G-buffer，也缺 SSR、SSAO 和接触阴影 | [B][Ud] 有前向、延迟和旧顶点光照。[U][Ua] 有前向、Forward+、延迟，延迟不兼容的着色器转前向。H 有前向和延迟 | F 为分簇前向，有深度预绘制。M、C 为前向 | 先让不透明、裁剪、透明和 UI 各有确定顺序。保留同场景前向基准，比较多灯收益和附件带宽 |
| R02 帧图与资源生命周期 | [RDG][E8] 推导依赖、屏障、瞬态资源复用、无用通道裁剪、异步计算栅栏 | U、H 有 Render Graph 和查看器，B 无。[U 的通道与纹理声明][Um] | [RenderingServer][Gn] 与 F、M 的 [RenderingDevice][Gaf] 提供不同层次的接口，未核实同等的公开帧图接口 | 记录读写、子资源、首次写入与最终输出。禁用资源复用后应得到一致结果。无异步能力可串行执行 |
| R03 扩展接口 | [Mesh Pass][E56]、[后处理材质和中间纹理][Ebb] | B 用 CommandBuffer 和相机回调，U 用 Renderer Feature / ScriptableRenderPass，H 用 Custom Pass 与自定义后处理 | 所有路径可用全屏四边形。[CompositorEffect][Gc] 限 F、M | 为扩展指定输入、注入顺序、尺寸、色域和失效规则。不可用时旁路，不能读未初始化附件 |
| R04 相机与投影 | [正交相机][E37]、[电影相机的传感器、焦距与焦点][Eaz] | [B 相机][Uas]支持透视、正交。B、U 物理相机主要影响视场，H 还可联动曝光、辉光与景深 | [Camera3D][Gaj] 支持透视、正交、偏移视锥和可见层 | 检验横竖屏、分屏、近远裁切、世界坐标往返、拾取射线。降低分辨率后保持同一视锥 |
| R05 多视图与离屏 | [Scene Capture 2D、Cube][E]、[平面反射的第二视图][E25] | [Render Texture][Ui]。B 可多相机，U 用[相机栈][Uz]，H 用 Compositor。U 延迟基础相机叠加前向相机 | [SubViewport 与 ViewportTexture][Gv] 可把 2D 和 3D 嵌套显示 | 小地图、镜子和画中画独立维护裁剪范围及历史帧。限更新频率，切断递归采样 |
| R06 屏幕数据 | [SceneTexture、Custom Depth / Stencil][Ebb] 支持后处理取样和对象遮罩 | 三者有深度、深度法线、运动向量。U、H 有颜色纹理，H 有可选厚度通道 | [颜色与深度][Gs] 三者可读，法线粗糙度缓冲仅 F | 对象 ID、深度重建、描边和调试视图共用空间约定。缺少法线缓冲时可由深度近似或禁用效果 |
| R07 着色器与预热 | [着色器开发][E60]、[PSO 缓存][Eac] | 三者有 ShaderLab、Shader Graph 和[变体][Uv]。B 有 Surface Shader、GrabPass。[GraphicsStateCollection 预热][Uau]为实验 API | 文本与可视化着色器。[通用着色器及预编译][Gp]限 F、M。C 另需预热策略 | 按材质、附件和混合状态统计管线数，分冷启动、热启动、首次出现计时。编译中可用同深度语义的简化材质 |
| R08 纹理、采样与驻留 | [通道打包、Cubemap、EXR][E9]、[纹理流送][E46]、[流式及运行时虚拟纹理][E42] | [纹理格式][Uaq]与 [Mip 流送][Ut]。U、H 支持 Mip 偏置。[2D 图集][Uat]独立管理 | [导入压缩与 Mip][Gat]，可选 Basis Universal。按用途选最近、双线性、三线性或各向异性过滤 | 分清 sRGB 颜色和线性数据。检查压缩格式、过滤和渲染目标支持。先驻留最低 Mip，缺页回退父级并限制上传量 |

## 2. 几何、可见性与世界尺度

| ID 与能力 | Unreal Engine 5.7 | [Unity B / U / H][U] | [Godot F / M / C][G] · [通用能力][Gf] | XD Engine 要求与降级建议 |
|---|---|---|---|---|
| G01 网格与资产 | [静态网格及 LOD、UV 工具和光照 UV][ED] | [网格数据][Uam]、[网格渲染器与材质槽][Uax] | glTF 2.0 导入、运行时加载及导出，MikkTSpace 切线，[程序几何][Gz]、CSG、GridMap | glTF/GLB 作为首选互操作样本。验证拓扑、索引位宽、切线手性、镜像变换、多 UV、顶点色、子网格和保守包围盒 |
| G02 批处理与实例 | [ISM、HISM 与实例自定义数据][Ei]，有[绘制命令缓存][E56] | 三者有实例化，U、H 有 SRP Batcher。U 的 [GPU Resident Drawer][Ug] 依赖 Forward+ 和计算能力 | [MultiMesh][Gg] 合并绘制，单个实例不可独立剔除 | 先按空间单元分组，再按管线和材质合批。批次变少时同时检查不可见实例数、上传和透明排序 |
| G03 遮挡与提交 | [距离、视锥、预计算可见性、GPU 遮挡查询][E43] | [烘焙遮挡][Uo]，U、H 另有 GPU 遮挡路径 | [OccluderInstance3D][Go] 配合 CPU 低分辨率遮挡缓冲 | 用关闭遮挡的同帧图像做对照。快速转向、瞬移和动态门开启时先保守可见，避免等待 GPU 查询 |
| G04 LOD、HLOD 与远景 | [HLOD 代理][Eao]、[抖动过渡][E] | [LOD Group][Uan] 按屏幕比例换级、淡入淡出 | [导入网格 LOD][Gx] 与[可见距离及父子 HLOD][Gl] 可组合 | 分别评估单体减面与整组替换。加迟滞，测切换跳变、过渡双绘、阴影与碰撞连续性 |
| G05 虚拟几何与位移 | [Nanite][E3] 层级三角簇、按需流送、位移与代理网格。主体材质限不透明或遮罩，不支持普通前向、MSAA、Morph Target | H 有 Lit Tessellation、顶点位移。三者可用像素高度偏移。未核实等价的虚拟几何系统 | 网格 LOD、MultiMesh、材质视差可分别处理不同问题，未核实等价的虚拟几何系统 | 高阶研究按屏幕误差选簇、无裂缝替换与缺页策略。普通索引网格和离散 LOD 必须能独立加载 |
| G06 大坐标 | [LWC 与 DoubleFloat、相机相对空间][E64] | H 提供相机相对渲染 | [大世界坐标][Gd]可用双精度构建，3D 着色器仍有精度限制 | 保持物理、相机和上一帧原点可换算。跨分区移动时检查阴影抖动、射线偏移和错误运动向量 |
| G07 地形与植被 | [Landscape 层混合][E30]、[植被实例][Eax]、[PCG][Ebf]。5.7 的 [Nanite 植被与蒙皮][Er]为实验功能 | 三者有 Terrain、孔洞、草木、SpeedTree、Wind Zone。U 高度混合限 4 层，H 限 8 层 | [MultiMesh 植被][Gag]、程序几何与着色器可组合。未核实等价地形编辑套件 | 高度场分块、接缝处理、分层权重、风和草木实例分开验证。远景改用合成底色和低模，保留碰撞高度 |
| G08 角色与形变 | [GPU 蒙皮、Skin Cache、Deformer Graph][E28]，按平台拆分骨骼段 | [Skinned Mesh Renderer][Uk] 的骨骼、混合形状、包围盒与运动 | [MeshInstance3D][Gk] 的 Skin、Blend Shape 及变形网格烘焙 | 同时验证深度、主视图、阴影和上一帧姿态。高负载减少权重、骨骼或更新频率，保留保守运动边界 |

## 3. 材质与表面

| ID 与能力 | Unreal Engine 5.7 | [Unity B / U / H][U] | [Godot F / M / C][G] · [标准材质][Gm] | XD Engine 要求与降级建议 |
|---|---|---|---|---|
| M01 基础着色 | [物理材质][E11]、[无光照及默认光照][Ea] | 三者有金属度和镜面工作流、光滑度、法线、AO、自发光与细节层 | 金属粗糙度与 ORM。可选 Burley、Lambert、Wrap、Toon、Schlick-GGX 等[着色方式][Gf] | 先对齐线性空间的基础色、金属度、粗糙度和能量分配。做粗糙度球阵、白炉测试和无光照参照 |
| M02 参数与表面细节 | [材质函数、实例、曲线图集、逐图元参数、弯曲法线][E10] | 三者支持变体、视差和细节法线。H 支持弯曲法线、镜面遮蔽、三平面映射和几何镜面抗锯齿 | 双 UV、三平面、细节和高度。弯曲法线限 F、M | 常改参数不应触发着色器重编译。远距离淡出视差和细节层，保持远景高光稳定 |
| M03 多层与特殊材质 | [Substrate][E5] 用基于 BSDF 的组合。成熟度以 [5.7 发布说明][Er]的生产可用、默认启用为准，专题页仍有 Beta 提示 | U、H 有清漆。H 另有各向异性、虹彩、织物、带色透射及 AxF 相关支持 | 清漆、各向异性、边缘光。未核实通用多层 BSDF 图 | 为涂层、基底的能量和法线定义独立样本。超出采样预算时烘焙为单层近似，标明丢失的角度依赖 |
| M04 皮肤、眼睛与毛发 | [皮肤、次表面、眼球、布料、毛发、双面植物][Ea]。[Groom][Eab] 发丝受平台限制，可改发片和网格 | H 有扩散配置、眼球、皮肤、近似和物理毛发着色 | 次表面散射限 F。各向异性和 Alpha Hash 可用于发片 | 分开处理毛发几何、散射与物理。薄片透光可用厚度近似，远景降到发片并检验轮廓闪烁 |
| M05 透明、裁剪与折射 | [受光透明、折射、像素法线偏移][E10]。[Nanite][E3] 另有限制 | 三者支持裁剪与透明。U、H 有材质排序优先级，H 提供屏幕空间折射、厚度通道 | 混合、剪裁、哈希、深度预绘制、折射。[屏幕拷贝][Gs]有时序限制 | 先测覆盖、预乘与混合、背面排序、阴影和离屏折射。无可采样背景时切回环境反射和染色透射 |
| M06 贴花与表面叠加 | [DBuffer、GBuffer、材质响应][Edecals] | B 可用 Projector。U 贴花作用于不透明表面，H 还有网格、透明表面和自发光贴花 | [Decal][Gae] 限 F、M，可影响底色、ORM、法线和发光。M 单网格最多 8 个 | 用相交贴花检查通道覆盖、法线混合及投影穿透。低档改局部网格或合入纹理 |

## 4. 直接光、阴影与间接光

| ID 与能力 | Unreal Engine 5.7 | [Unity B / U / H][U] | [Godot F / M / C][G] · [灯光详情][Gf] | XD Engine 要求与降级建议 |
|---|---|---|---|---|
| L01 光源、形状与单位 | [方向、点、聚光、矩形、天光及三种移动性][E22]，[IES、光函数、照明通道][E21] | 三者有方向、点和聚光。B 的 Cookie 为单通道，U、H 可彩色。H 有物理单位、IES、实时矩形和管灯。U 面光限烘焙 | 方向、点和聚光。光源尺寸模拟软化，F、M 可投影纹理 | 定义强度单位、光衰减、锥角、光层与曝光。面灯回退为烘焙或多点近似并测近场误差 |
| L02 多灯预算 | [MegaLights][Eaa] 以重要性采样和有限射线估计直接光，[5.7 为 Beta][Er] | [U 前向][Ua] 每对象最多主灯加 8 灯，Forward+ 改受相机预算约束。H 按瓦片和簇分配 | F 分簇。M 每网格至多 8 点光与 8 聚光，C 对应默认各 8，可调 | 超限排序按贡献和稳定性，不按创建顺序。记录每簇峰值、溢出、灯光突然消失和降噪拖影 |
| L03 阴影投影 | [静态与动态阴影、偏差、接触及距离场阴影][E26] | 三者有方向级联、聚光及点光阴影。U、H 同时仅一盏方向灯投影。H 有级联混合、接触与微阴影 | 方向光正交或 2/4 分割 PSSM，可混合。点光双抛物面或立方体。聚光单图 | 先做主光稳定级联和局部图集。检查自阴影、悬浮、级联接缝、低角度和薄片裁剪。低档只保主光 |
| L04 软阴影、分页及缓存 | [虚拟阴影图][E4] 按页分配并缓存，方向光用 Clipmap，SMRT 估计半影。还有[胶囊阴影][E] | U 有 PCF。H 有 PCSS、矩形面光的 EVSM、按需更新、分灯预算与缓存 | F 支持三类灯的 PCSS，M 仅点光及聚光，C 无 PCSS | 显示失效原因、页命中率和最坏更新量。资源不足回退固定分辨率 PCF，再退静态贴图或简化接地影 |
| L05 烘焙与混合 | [CPU/GPU Lightmass、体积光照贴图与间接光缓存][E14] | 三者有渐进式 CPU/GPU 烘焙、方向贴图、Baked Indirect 和 Shadowmask，B、U 另有 Subtractive | LightmapGI 支持动态对象探针。C 能显示预烘焙数据，烘焙需 RenderingDevice 硬件 | 资产清单记 UV、图集边缘、曝光、空间和光源归属。检查穿门的动态物体与静态墙同色，防止重复直射 |
| L06 探针与流送 | [Volumetric Lightmaps][E14] 给动态物体提供预计算光 | 三者有 Light Probes。U、H 的 APV 有场景混合、局部修正、天空遮挡、磁盘流送，H 有反射探针归一化 | LightmapGI 可自动与手工放探针，并利用球谐表示方向信息 | 门内外放光照反差样本，检查薄墙漏光、跨块插值与缺页。缺探针时使用区域平均或天空 |
| L07 动态 GI | [Lumen][E2] 先查屏幕，再用网格或全局距离场、硬件三角形追踪，配合 Surface Cache。开启 [Lumen GI][E1] 会隐藏静态光照贴图，桌面前向不支持 | H 提供 SSGI 与光追 GI。三者有预计算的 Enlighten 实时 GI，官方注明 Unity 6 后停止支持 | 仅 F 有 VoxelGI、SDFGI、SSIL。VoxelGI 需烘焙，可响应动态遮挡。SDFGI 可动灯，不能据此推断动态遮挡 | 分别测动态灯、动态遮挡、发光体离屏、薄墙与相机瞬移。强制切换时明确替换哪一项，降到探针或静态烘焙 |
| L08 环境遮蔽 | [SSAO 与光追 AO][E34]、[距离场 AO][E24] | B 有多尺度 AO，U 有 SSAO，H 有 GTAO 和光追 AO | F 有 SSAO，[C 自 4.6 有简化 SSAO][Gb]，M 无 | 检查接触处、画面边缘和移动细杆。无深度时用材质 AO，避免乘暗直射和自发光 |
| L09 反射层次 | [球与盒捕获、SSR、平面反射、Lumen][E25] | 三者有烘焙、实时、分帧、盒投影探针。B 后处理与 H 有 SSR。H 有平面及光追反射 | 三者有反射探针，C 每网格 2 个、M 8 个、F 无此逐网格上限。SSR 限 F | 漫反射环境与镜面预滤波分开验证。屏幕失配过渡到局部探针，再退天空。平面反射单列第二视图预算 |
| L10 光追和离线参照 | [硬件光追][E20]与[逐样本累积、降噪和影片采样][E6]分开。[独立光追反射][E34]已弃用 | H 有 AO、阴影、GI、反射、递归光追及路径追踪。路径追踪有降噪和录制，但表中不含眼球着色、局部体积雾和 VFX Graph 粒子 | 4.6 对照表未列等价的硬件光追与内置路径追踪管线 | 离线参照先覆盖相同材质与光源的子集，存采样数、种子、未降噪图。实时路径单独验证屏幕与烘焙替代 |

## 5. 天气、水、特效与物理交互

| ID 与能力 | Unreal Engine 5.7 | [Unity B / U / H][U] | [Godot F / M / C][G] · [通用能力][Gf] | XD Engine 要求与降级建议 |
|---|---|---|---|---|
| V01 日照、大气与天空 | [Sky Atmosphere、天空光与云][E23]、[地理日照工具][ED] | 三者可用立方体天空。B、U 有程序天空盒，H 有物理天空、云层、大气散射及天空扭曲 | 全景、程序、物理及自定义天空，辐射贴图可更新 | 太阳方向同时驱动天空、主光和环境反射。逐帧更新太贵时降低探针更新频率或使用预烘焙昼夜贴图 |
| V02 雾与云 | [指数高度雾、局部雾、体积雾、体积云][E23]。按[移动表][E]检查裁剪 | B、U 有线性、指数及平方指数雾。H 有体积云、局部体积、3D 纹理与体积材质 | 三者有深度和高度雾。F 有受光、阴影及间接光影响的体积雾和自定义 FogVolume | 检验逆光、透明层和云边缘。降低体积网格分辨率、采样数后退到解析雾和云层贴图 |
| V03 海洋与水下 | [Water 插件][Ew] 有地形样条河湖海、波浪和浮力。[单层水][Eay]用独立通道处理散射、吸收、反射与折射 | H 提供波浪计算、局部水流、泡沫、变形、排水区域、水线、水下焦散及体积，并有 CPU 模拟或 GPU 回读供玩法使用 | 可组合[材质折射][Gm]、天空与探针，未核实同等集成水系统 | 确定波相、坐标、采样时间和水高查询误差。无实时反射时保留法线和吸收。浮力不能依赖同步读回 |
| V04 粒子与轨迹 | [Niagara][E35] 的[精灵、网格、飘带、光、贴花和组件输出][Eam] | 三者有 Shuriken、线和轨迹。U、H 的 VFX Graph 需计算能力，可采样蒙皮网格、做深度碰撞、用六向光照。H 另有半分辨率和体积雾输出 | CPU/GPU 粒子、子发射、吸引器、向量场、粒子着色器。F、M 有拖尾及 SDF 碰撞 | 固定种子，检查排序、软边、序列帧、过绘和包围盒。计算不可用时保留受限 CPU 发射和精灵图集 |
| V05 流体与体数据 | [Niagara Fluids][Eat]、[稀疏体纹理][Eap]和实验性[非均匀体积][Eaq]涵盖模拟、缓存及显示不同环节 | H 有局部体积材质和 VFX Graph 体积雾输出。不能据此认定有同等稀疏体缓存 | F 可用 3D 密度纹理驱动雾体积，未核实同等流体求解器 | 实时模拟、离线缓存和采样着色分开计费。低档用预计算切片或定向序列帧 |
| V06 刚体、布料与软体 | [Chaos][Eaw] 含异步物理、刚体、物理动画、布料、软组织、布娃娃及可视化调试 | [Rigidbody 插值][Uy]、[Cloth 与蒙皮网格][Uar] | 刚体、关节、软体、布娃娃和[物理插值][Gt] | 用相邻两次物理步的快照插值显示姿态。瞬移清空历史，睡眠停止上传。渲染 LOD 不得改变玩法碰撞体 |
| V07 破坏与碰撞特效 | [Chaos 缓存、破碎和碰撞事件可供 Niagara 读取][Eaw]。[网格距离场][E24]也可用于 GPU 粒子碰撞 | VFX Graph 可读相机深度碰撞。与可复现的刚体接触应分开验收 | 3D 粒子有高度图、SDF 及基础形状碰撞，2D 可基于 LightOccluder2D 的 SDF | 事件含稳定对象 ID、接触点、法线、冲量和步号。测试暂停、回放与对象销毁。离屏仍须结算玩法碰撞 |

## 6. 抗锯齿、后处理与颜色

| ID 与能力 | Unreal Engine 5.7 | [Unity B / U / H][U] | [Godot F / M / C][G] · [环境效果][Gb] | XD Engine 要求与降级建议 |
|---|---|---|---|---|
| P01 空间抗锯齿 | [FXAA、前向 MSAA][E40]。[移动延迟不支持 MSAA][E] | 三者有 FXAA、SMAA。MSAA 走前向，[U 的 Forward+ 也可用][Ua] | 三者有 3D MSAA 和超采样。2D MSAA、FXAA、SMAA、屏幕粗糙度限制器限 F、M | 边缘覆盖、细栅栏和镜面闪烁分开测。采样数受限时切换空间后处理，并明确深度解析方式 |
| P02 时间重建与升频 | [TAAU、TSR][E40]与[动态分辨率][Ear] | 三者有 TAA。6000.0 的 U TAA 与动态分辨率、MSAA、相机栈不兼容。U、H 有 FSR1 和 STP，H 另有 FSR2、DLSS 和 TAAU | TAA、[FSR1 与 FSR2][Gr]限 F。三者可用双线性缩放，2D 可保持原分辨率 | 定义抖动、速度、重投影和历史拒绝。急转、遮挡解除、换相机与改尺寸必须有规则。无历史时走空间缩放 |
| P03 曝光与调色 | [曝光、局部曝光、色彩分级、胶片曲线][E34] | B 有固定和自动曝光，U 为固定，H 有直方图、眼适应和物理相机。三者有色调映射、曲线和颜色调整 | [CameraAttributes][Gub] 管曝光与景深。[线性、Reinhard、Filmic、ACES、AgX 与 LUT][Gf] | 先固定曝光对齐灰卡、色卡、灯箱和暗部，再加入时间适应。调试图标明色调映射前后 |
| P04 镜头与后处理 | [景深、辉光、镜头光晕、污迹、色差、暗角、运动模糊与颗粒][E34]，移动端效果另表 | 三者有景深、Bloom、畸变、色差、暗角、颗粒、相机与对象运动模糊。U、H 有 Panini 和屏幕光晕 | 三者有 Glow、亮度、饱和度和对比度。景深限 F、M | 逐项输出增量成本。先缩小模糊半径和中间尺寸，再关掉非必要通道。UI 默认在镜头效果之后绘制 |
| P05 HDR 与输出 | [HDR 显示输出][Eae]、[OpenColorIO][Ead] 管理跨工具颜色 | 三者有 HDR 渲染。U、H 可在受支持设备上输出 HDR。H 只用线性工作空间 | [功能表][Gf]列 HDR 渲染，2D HDR 视口限 F、M。未据此认定显示器 HDR 输出 | 分别记录场景线性、附件编码、交换链、显示色域和截图编码。SDR 输出应用映射，避免两次伽马变换 |

## 7. 二维、专业输出与诊断

| ID 与能力 | Unreal Engine 5.7 | [Unity B / U / H][U] | [Godot F / M / C][G] · [通用能力][Gf] | XD Engine 要求与降级建议 |
|---|---|---|---|---|
| X01 2D 绘制与光照 | [Paper 2D][Ep] 的精灵、翻页动画与瓦片地图 | B、U 有精灵、Tilemap、Sprite Shape 和像素对齐包。U 的 2D Renderer 还有 2D 灯和阴影 | 精灵、线、多边形、视差、TileMap。[2D 灯光][Gal]有法线、高光、软硬影和遮挡体 | 图集边缘、像素格、排序层、裁切和视差用专用样例测试。无 2D 光照时仍保留颜色与叠放顺序 |
| X02 UI 与文字 | [UMG、Slate][Ean] | 三者有覆盖、相机与世界空间 UI 和 TextMesh Pro | [字体][Gak]有位图、动态栅格、MSDF、回退及 OpenType。可用[视口][Gv]组合二维与三维 | 验证中文、组合字符、双向文本、缺字回退、缩放、嵌套剪裁及透明边缘。字形图集可回收 |
| X03 视频输入 | [Media Framework][Eag] 面向 UI 与场景内播放 | [Video Player][Ue] 可送到相机、渲染纹理或材质 | [视频播放与纹理][Gy] | 对解码、上传、色彩范围、时间同步与暂停逐项验证。格式不可用时用海报帧占位 |
| X04 XR 与可变速率着色 | [实例化立体、VRS 与固定注视点][Ex]。关闭 HDR 的移动头显有[独立矩阵][E] | 三者有多通道，B、U 有 Multiview、AR Foundation。U 的注视点渲染依赖设备 | [OpenXR 和立体相机][Gq]。[VRS][Gai] 限有硬件支持的 F、M | 双眼独立历史和裁剪。先双次绘制验证，再比较多视图。无 VRS 用均匀采样，避免静默降低中心分辨率 |
| X05 影片和多显示 | [Movie Render Graph / Queue][Es]、[nDisplay][En] 多屏显示、[路径追踪采样][E6] | 三者有多显示器。H 有 AOV、Recording API、路径追踪录制与降噪 | [Movie Maker][Gac] 支持离线逐帧录制，[SubViewport][Gv] 可输出多视图 | 固定时间线，分离颜色、深度、法线、对象 ID 和速度。多屏还需检验帧同步和拼接，不用单机多窗口替代测试 |
| X06 性能与画面诊断 | [GPU Dump、RenderDoc、Render Resource Viewer 和移动预览][ED]、[RDG Insights][E8] | [Frame Debugger][Uf]。U、H 有渲染调试器、帧图查看器及探针调试。H 有示波器和矢量示波器 | 可视分析器有 CPU/GPU 阶段时间，另有自定义监视器和[编译卡顿排查][Gp] | 提供每通道耗时、绘制数、显存估计、资源归属、编译停顿与过绘视图。无法取 GPU 时间时标记缺失，保留 CPU 指标 |

## 8. 从清单到验收

以下场景可以复用同一份资产、相机轨迹和回放输入。先让 Web 路径在没有高级效果时独立成立，再逐项启用升级路径。用相同的场景内容、视角、有效分辨率和预热条件比较。对照引擎的截图只能帮助定位差异，不能单独证明物理正确性。

| 场景 | 覆盖编号 | 主要观察与可保存证据 |
|---|---|---|
| 材质灯箱 | R06–08、M01–06、L01、P03–05 | 固定曝光下旋转光源，保存线性亮度、球阵和玻璃叠层截图。单独测法线翻转、铝材高光和透明边缘 |
| 穿门与关灯 | R01–03、L02–10 | 动态门、相邻强弱光室、镜面和离屏发光体。依次关掉遮挡、探针、动态 GI 与反射，保存每层对照、阴影缓存失效及灯簇峰值 |
| 森林进城 | G01–07、V01–02、P01–02 | 冷启动飞越分区、急转和原路返回。保存缺页、驻留峰值、可见实例、首次编译停顿、LOD 切换与重投影错误帧 |
| 角色过桥入水 | G08、M04–05、V03–07 | 固定物理步，以多种刷新率回放碰撞、破碎、布料和水花。对比物理事件序列、插值姿态、阴影轮廓、运动向量和水线 |
| 二维与多视图 | R04–06、X01–05 | 同屏地图、视频材质、中文 UI 和分屏。复现设备像素比变化、画布缩放及视图销毁。立体与 HDR 无目标设备时保留未测状态 |
| 故障与性能回归 | R02、R07–08、X06 | 注入低预算、缺失可选能力、资源延迟和设备重建。保存降级原因、帧时间分布、内存变化和恢复前后差异 |

每项记录至少带上编号、实现提交、资产版本、浏览器或原生后端、设备和驱动、启用能力、分辨率、样本数、基准图、误差容限、帧时间分位数和资源峰值。预先约定目标机和阈值。功能状态分别记录为待验证、仅参照、可用、已降级或失败。回归测试同时覆盖首选路径和强制降级路径。版本升级时重新查对应行的源文档，尤其是实验标记、灯光上限及组合限制。

[ED]: https://dev.epicgames.com/documentation/en-us/unreal-engine/designing-visuals-rendering-and-graphics-with-unreal-engine?application_version=5.7
[E36]: https://dev.epicgames.com/documentation/en-us/unreal-engine/forward-shading-renderer-in-unreal-engine?application_version=5.7
[E]: https://dev.epicgames.com/documentation/en-us/unreal-engine/rendering-features-reference?application_version=5.7
[E6]: https://dev.epicgames.com/documentation/en-us/unreal-engine/path-tracer-in-unreal-engine?application_version=5.7
[El]: https://dev.epicgames.com/documentation/en-us/unreal-engine/using-lumen-global-illumination-on-mobile-in-unreal-engine?application_version=5.7
[U]: https://docs.unity3d.com/6000.0/Documentation/Manual/render-pipelines-feature-comparison.html
[Uc]: https://docs.unity3d.com/cn/6000.0/Manual/render-pipelines-feature-comparison.html
[G]: https://docs.godotengine.org/en/4.6/tutorials/rendering/renderers.html
[Gf]: https://docs.godotengine.org/en/4.6/about/list_of_features.html
[Gw]: https://docs.godotengine.org/en/4.6/tutorials/export/exporting_for_web.html
[Ud]: https://docs.unity3d.com/6000.0/Documentation/Manual/RenderingPaths.html
[Ua]: https://docs.unity3d.com/6000.0/Documentation/Manual/urp/rendering-paths-comparison.html
[E8]: https://dev.epicgames.com/documentation/en-us/unreal-engine/render-dependency-graph-in-unreal-engine?application_version=5.7
[Um]: https://docs.unity3d.com/6000.0/Documentation/Manual/urp/render-graph.html
[Gn]: https://docs.godotengine.org/en/4.6/classes/class_renderingserver.html
[Gaf]: https://docs.godotengine.org/en/4.6/classes/class_renderingdevice.html
[E56]: https://dev.epicgames.com/documentation/en-us/unreal-engine/mesh-drawing-pipeline-in-unreal-engine?application_version=5.7
[Ebb]: https://dev.epicgames.com/documentation/en-us/unreal-engine/post-process-materials-in-unreal-engine?application_version=5.7
[Gc]: https://docs.godotengine.org/en/4.6/tutorials/rendering/compositor.html
[E37]: https://dev.epicgames.com/documentation/en-us/unreal-engine/orthographic-camera-in-unreal-engine?application_version=5.7
[Eaz]: https://dev.epicgames.com/documentation/en-us/unreal-engine/cinematic-cameras-in-unreal-engine?application_version=5.7
[Uas]: https://docs.unity3d.com/6000.0/Documentation/Manual/class-Camera.html
[Gaj]: https://docs.godotengine.org/en/4.6/classes/class_camera3d.html
[E25]: https://dev.epicgames.com/documentation/en-us/unreal-engine/reflections-environment-in-unreal-engine?application_version=5.7
[Ui]: https://docs.unity3d.com/6000.0/Documentation/Manual/class-RenderTexture.html
[Uz]: https://docs.unity3d.com/6000.0/Documentation/Manual/urp/cameras/camera-stacking-concepts.html
[Gv]: https://docs.godotengine.org/en/4.6/tutorials/rendering/viewports.html
[Gs]: https://docs.godotengine.org/en/4.6/tutorials/shaders/screen-reading_shaders.html
[E60]: https://dev.epicgames.com/documentation/en-us/unreal-engine/shader-development-in-unreal-engine?application_version=5.7
[Eac]: https://dev.epicgames.com/documentation/en-us/unreal-engine/optimizing-rendering-with-pso-caches-in-unreal-engine?application_version=5.7
[Uv]: https://docs.unity3d.com/6000.0/Documentation/Manual/shader-variants.html
[Uau]: https://docs.unity3d.com/6000.0/Documentation/Manual/shader-prewarm.html
[Gp]: https://docs.godotengine.org/en/4.6/tutorials/performance/pipeline_compilations.html
[E9]: https://dev.epicgames.com/documentation/en-us/unreal-engine/textures-in-unreal-engine?application_version=5.7
[E46]: https://dev.epicgames.com/documentation/en-us/unreal-engine/texture-streaming-in-unreal-engine?application_version=5.7
[E42]: https://dev.epicgames.com/documentation/en-us/unreal-engine/virtual-texturing-in-unreal-engine?application_version=5.7
[Uaq]: https://docs.unity3d.com/6000.0/Documentation/Manual/texture-compression-formats.html
[Ut]: https://docs.unity3d.com/6000.0/Documentation/Manual/TextureStreaming.html
[Uat]: https://docs.unity3d.com/6000.0/Documentation/Manual/sprite/atlas/atlas-landing.html
[Gat]: https://docs.godotengine.org/en/4.6/tutorials/assets_pipeline/importing_images.html
[Uam]: https://docs.unity3d.com/6000.0/Documentation/Manual/AnatomyofaMesh.html
[Uax]: https://docs.unity3d.com/6000.0/Documentation/Manual/class-MeshRenderer.html
[Gz]: https://docs.godotengine.org/en/4.6/tutorials/3d/procedural_geometry/index.html
[Ei]: https://dev.epicgames.com/documentation/en-us/unreal-engine/instanced-static-mesh-component-in-unreal-engine?application_version=5.7
[Ug]: https://docs.unity3d.com/6000.0/Documentation/Manual/urp/gpu-resident-drawer.html
[Gg]: https://docs.godotengine.org/en/4.6/tutorials/performance/using_multimesh.html
[E43]: https://dev.epicgames.com/documentation/en-us/unreal-engine/visibility-and-occlusion-culling-in-unreal-engine?application_version=5.7
[Uo]: https://docs.unity3d.com/6000.0/Documentation/Manual/OcclusionCulling.html
[Go]: https://docs.godotengine.org/en/4.6/tutorials/3d/occlusion_culling.html
[Eao]: https://dev.epicgames.com/documentation/en-us/unreal-engine/hierarchical-level-of-detail-in-unreal-engine?application_version=5.7
[Uan]: https://docs.unity3d.com/6000.0/Documentation/Manual/class-LODGroup.html
[Gx]: https://docs.godotengine.org/en/4.6/tutorials/3d/mesh_lod.html
[Gl]: https://docs.godotengine.org/en/4.6/tutorials/3d/visibility_ranges.html
[E3]: https://dev.epicgames.com/documentation/en-us/unreal-engine/nanite-virtualized-geometry-in-unreal-engine?application_version=5.7
[E64]: https://dev.epicgames.com/documentation/en-us/unreal-engine/large-world-coordinates-rendering-in-unreal-engine-5?application_version=5.7
[Gd]: https://docs.godotengine.org/en/4.6/tutorials/physics/large_world_coordinates.html
[E30]: https://dev.epicgames.com/documentation/en-us/unreal-engine/landscape-materials-in-unreal-engine?application_version=5.7
[Eax]: https://dev.epicgames.com/documentation/en-us/unreal-engine/foliage-mode-in-unreal-engine?application_version=5.7
[Ebf]: https://dev.epicgames.com/documentation/en-us/unreal-engine/procedural-content-generation-overview?application_version=5.7
[Er]: https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-engine-5-7-release-notes?application_version=5.7
[Gag]: https://docs.godotengine.org/en/4.6/tutorials/3d/using_multi_mesh_instance.html
[E28]: https://dev.epicgames.com/documentation/en-us/unreal-engine/skeletal-mesh-rendering-paths-in-unreal-engine?application_version=5.7
[Uk]: https://docs.unity3d.com/6000.0/Documentation/Manual/class-SkinnedMeshRenderer.html
[Gk]: https://docs.godotengine.org/en/4.6/classes/class_meshinstance3d.html
[Gm]: https://docs.godotengine.org/en/4.6/tutorials/3d/standard_material_3d.html
[E11]: https://dev.epicgames.com/documentation/en-us/unreal-engine/physically-based-materials-in-unreal-engine?application_version=5.7
[Ea]: https://dev.epicgames.com/documentation/en-us/unreal-engine/shading-models-in-unreal-engine?application_version=5.7
[E10]: https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-engine-materials?application_version=5.7
[E5]: https://dev.epicgames.com/documentation/en-us/unreal-engine/substrate-materials-in-unreal-engine?application_version=5.7
[Eab]: https://dev.epicgames.com/documentation/en-us/unreal-engine/groom-platform-support-in-unreal-engine?application_version=5.7
[Edecals]: https://dev.epicgames.com/documentation/en-us/unreal-engine/decal-materials-in-unreal-engine?application_version=5.7
[Gae]: https://docs.godotengine.org/en/4.6/tutorials/3d/using_decals.html
[E22]: https://dev.epicgames.com/documentation/en-us/unreal-engine/light-types-and-their-mobility-in-unreal-engine?application_version=5.7
[E21]: https://dev.epicgames.com/documentation/en-us/unreal-engine/features-and-properties-of-lights-in-unreal-engine?application_version=5.7
[Eaa]: https://dev.epicgames.com/documentation/en-us/unreal-engine/megalights-in-unreal-engine?application_version=5.7
[E26]: https://dev.epicgames.com/documentation/en-us/unreal-engine/shadowing-in-unreal-engine?application_version=5.7
[E4]: https://dev.epicgames.com/documentation/en-us/unreal-engine/virtual-shadow-maps-in-unreal-engine?application_version=5.7
[E14]: https://dev.epicgames.com/documentation/en-us/unreal-engine/global-illumination-in-unreal-engine?application_version=5.7
[E2]: https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-technical-details-in-unreal-engine?application_version=5.7
[E1]: https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-global-illumination-and-reflections-in-unreal-engine?application_version=5.7
[E34]: https://dev.epicgames.com/documentation/en-us/unreal-engine/post-process-effects-in-unreal-engine?application_version=5.7
[E24]: https://dev.epicgames.com/documentation/en-us/unreal-engine/mesh-distance-fields-in-unreal-engine?application_version=5.7
[Gb]: https://docs.godotengine.org/en/4.6/tutorials/3d/environment_and_post_processing.html
[E20]: https://dev.epicgames.com/documentation/en-us/unreal-engine/ray-tracing-and-path-tracing-features-in-unreal-engine?application_version=5.7
[E23]: https://dev.epicgames.com/documentation/en-us/unreal-engine/environmental-light-with-fog-clouds-sky-and-atmosphere-in-unreal-engine?application_version=5.7
[Ew]: https://dev.epicgames.com/documentation/en-us/unreal-engine/water-system-in-unreal-engine?application_version=5.7
[Eay]: https://dev.epicgames.com/documentation/en-us/unreal-engine/single-layer-water-shading-model-in-unreal-engine?application_version=5.7
[E35]: https://dev.epicgames.com/documentation/en-us/unreal-engine/creating-visual-effects-in-niagara-for-unreal-engine?application_version=5.7
[Eam]: https://dev.epicgames.com/documentation/en-us/unreal-engine/render-module-reference-for-niagara-effects-in-unreal-engine?application_version=5.7
[Eat]: https://dev.epicgames.com/documentation/en-us/unreal-engine/niagara-fluids-in-unreal-engine?application_version=5.7
[Eap]: https://dev.epicgames.com/documentation/en-us/unreal-engine/sparse-volume-textures-in-unreal-engine?application_version=5.7
[Eaq]: https://dev.epicgames.com/documentation/en-us/unreal-engine/heterogeneous-volumes-in-unreal-engine?application_version=5.7
[Eaw]: https://dev.epicgames.com/documentation/en-us/unreal-engine/physics-in-unreal-engine?application_version=5.7
[Uy]: https://docs.unity3d.com/6000.0/Documentation/Manual/class-Rigidbody.html
[Uar]: https://docs.unity3d.com/6000.0/Documentation/Manual/class-Cloth.html
[Gt]: https://docs.godotengine.org/en/4.6/tutorials/physics/interpolation/physics_interpolation_introduction.html
[E40]: https://dev.epicgames.com/documentation/en-us/unreal-engine/anti-aliasing-and-upscaling-in-unreal-engine?application_version=5.7
[Ear]: https://dev.epicgames.com/documentation/en-us/unreal-engine/dynamic-resolution-in-unreal-engine?application_version=5.7
[Gr]: https://docs.godotengine.org/en/4.6/tutorials/3d/resolution_scaling.html
[Gub]: https://docs.godotengine.org/en/4.6/classes/class_cameraattributes.html
[Eae]: https://dev.epicgames.com/documentation/en-us/unreal-engine/high-dynamic-range-display-output-in-unreal-engine?application_version=5.7
[Ead]: https://dev.epicgames.com/documentation/en-us/unreal-engine/color-management-with-opencolorio-in-unreal-engine?application_version=5.7
[Ep]: https://dev.epicgames.com/documentation/en-us/unreal-engine/paper-2d-overview-in-unreal-engine?application_version=5.7
[Gal]: https://docs.godotengine.org/en/4.6/tutorials/2d/2d_lights_and_shadows.html
[Ean]: https://dev.epicgames.com/documentation/en-us/unreal-engine/creating-user-interfaces-with-umg-and-slate-in-unreal-engine?application_version=5.7
[Gak]: https://docs.godotengine.org/en/4.6/tutorials/ui/gui_using_fonts.html
[Eag]: https://dev.epicgames.com/documentation/en-us/unreal-engine/media-framework-in-unreal-engine?application_version=5.7
[Ue]: https://docs.unity3d.com/6000.0/Documentation/Manual/class-VideoPlayer.html
[Gy]: https://docs.godotengine.org/en/4.6/tutorials/animation/playing_videos.html
[Ex]: https://dev.epicgames.com/documentation/en-us/unreal-engine/xr-performance-features-in-unreal-engine?application_version=5.7
[Gq]: https://docs.godotengine.org/en/4.6/tutorials/xr/setting_up_xr.html
[Gai]: https://docs.godotengine.org/en/4.6/tutorials/3d/variable_rate_shading.html
[Es]: https://dev.epicgames.com/documentation/en-us/unreal-engine/movie-render-pipeline-in-unreal-engine?application_version=5.7
[En]: https://dev.epicgames.com/documentation/en-us/unreal-engine/rendering-to-multiple-displays-with-ndisplay-in-unreal-engine?application_version=5.7
[Gac]: https://docs.godotengine.org/en/4.6/tutorials/animation/creating_movies.html
[Uf]: https://docs.unity3d.com/6000.0/Documentation/Manual/FrameDebugger.html
