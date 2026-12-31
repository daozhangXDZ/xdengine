# 从材质外观拆解渲染能力

M1 的材质接口只描述线性基础色、粗糙度、金属度。GLB 可带基础色、金属粗糙度和法线纹理，单方向光、程序光箱及少量球体代理负责照明。三引擎表中 [M03 与 M04](engine-inventory.md) 把材质模型、数据、几何和传输混在了两个功能族里。这里拆成能独立失败的测试。**一项通过只说明对应的输入、算法和路径有效。**

后续实现见[人物材质](baselines/gaze.md)、[嵌套介质与贴花](baselines/optics.md)、[GLB 透明](features/alpha_layers/design.md)、[薄片背光与遮挡](baselines/amber.md)、[双法线涂层与 EON](baselines/layers.md)、[白炉与多次散射](shading-models.md)和[插画模式](npr.md)。分层、混合与材质图的术语见 [Unreal 材质对照](unreal-materials.md)。下文保留最初九项实验的设计与局限。

## 缺口与顺序

表中 A 由本批验证，B 依赖下一批的材质纹理或间接光，C 需要几何、透明或体传输基础。未列为实测的项均为规划。

| 族 | 粒度 | 顺序与对照 |
| --- | --- | --- |
| M01 | 介质 IOR、镜面强度、彩色镜面、导体复数折射率、粗糙多次散射 | A 调 IOR。后续已测各向同性 GGX 白炉积分，B 给真实金属 η、κ 并按角度检查颜色误差 |
| M01 / L09 | 平面镜、粗糙反射、曲面反射、局部探针、HDR 环境预积分、SSR、离屏追踪 | A 用第二相机检查平面几何倒影。B 比较探针与屏幕查询缺失区域，C 追踪镜中镜 |
| M02 | 材质实例、变体、参数覆盖、厚度与切线方向贴图、双 UV、纹理变换 | A 场景参数绑定实例和具名 GLB 材质。B 用镜像 UV、法线接缝与实例共享测数据流 |
| M02 / M06 | 微法线、细节叠加、法线方差、高光抗锯齿、视差、自遮挡、置换、贴花 | B 看远景摩尔纹，C 测轮廓、阴影与真实几何一致性 |
| M03 | 独立清漆、双法线、涂层吸收、橘皮、划痕、水珠、分层 BSDF | A 单层独立宽度与底层衰减。B 已在 `patina` 加入独立法线、划痕遮罩与双程吸收，C 测多界面能量 |
| M03 | 车漆底色、金属片闪烁、珠光随角异色、实测 BTF、统计闪点 | A 有限尺度程序片，B 实测角度曲线与多尺度方差 |
| M03 | 单层薄膜、膜厚、折射率、干涉阶数、厚度纹理、多层膜、偏振 | A 不吸收的单膜。B 变厚度，C 对照波长积分和偏振 |
| M03 | 拉丝金属、各向异性高光、方向旋转、环形切线、磨砂 | A 旋转主轴与各向同性极限，B 用拉丝盘检查环境高光 |
| M03 / M04 | 天鹅绒、短绒、丝绸、平纹经纬、针织、捻线、毛边、飞散纤维 | A 绒光、平纹与切线响应。B 体绒光与多尺度过滤，C 独立纤维几何。布料模拟归物理 |
| M04 | 蜡、玉、皮肤、彩色扩散、厚度透光、双高光、表皮与皮下、随机游走 | A 分离漫反射的屏幕扩散。已用 `amber` 单测已知厚度的背光。B 薄耳逆光与双瓣，C 体内多次散射 |
| M04 | 眼球角膜、虹膜视差、泪线、牙釉质、毛发 R/TT/TRT、毛束与皮毛 | C 用近景眼球与逆光发束，检查折射和穿透 |
| M04 / M05 | 双面树叶、叶脉透光、薄纸、Alpha 覆盖、毛发卡片、随机裁剪 | B 逆光正反面、远景覆盖率与阴影一致性 |
| M05 | 玻璃薄壁、实体折射、Beer 吸收、色散、全反射、嵌套介质、焦散、透明排序 | C 厚薄阶梯和水杯，比较屏幕外、临界角与多层重叠 |
| M01 / M06 | 自发光纹理、亮度单位、荧光、灯罩、光照贴图、材质混合与遮罩 | B 发光和受照表面分开测，C 以间接光验证二次贡献 |

## 论文取舍

排序标准为能否解释目标外观、是否能在 WebGPU 默认能力下运行、是否有独立对照和可量化成本。每行给出实时选择和更高精度的替代路线。

| 现象 | 本批算法与出处 | 取舍 |
| --- | --- | --- |
| 漆面 | [Günther 等的车漆测量与闪片](https://www.johannes-guenther.net/carpaint/carpaint.pdf) 将宏观高光和局部闪点分开。[Khronos 清漆](https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0/Khronos/KHR_materials_clearcoat) 用介质 Fresnel 混合底层和顶层 | 保留独立 GGX 清漆与底层，取物体局部稳定的程序片方向并按像素足迹淡出。没有测量数据库。[实时统计闪点](https://arxiv.org/abs/2306.05051) 用于后续保留远距离闪点方差 |
| 虹彩 | [Belcour 与 Barla，SIGGRAPH 2017](https://belcour.github.io/blog/research/publication/2017/05/01/brdf-thin-film.html) 的傅里叶空间积分，按 [Khronos 简化式](https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0/Khronos/KHR_materials_iridescence) 截至二阶 | 把膜厚和入射角带入光程差，替换微表面 Fresnel。适合 RGB 实时计算。复数基底、偏振和完整光谱留给参照 |
| 各向异性 | [Heitz，JCGT 2014](https://jcgt.org/published/0003/02/03/) 的微表面遮蔽与 [Khronos 切线参数](https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0/Khronos/KHR_materials_anisotropy) | 相同 GGX 分布和可见性都使用方向粗糙度。光箱只有解析近似，不能作为各向异性 IBL 的验收 |
| 绒毛与布 | [Estevez / Kulla，2017](https://fpsunflower.github.io/ckulla/data/s2017_pbs_imageworks_sheen.pdf) 的 Charlie 分布。[Irawan / Marschner，2012](https://www.cs.cornell.edu/~srm/publications/TOG12-cloth.html) 区分经纬几何和宏观反射 | 实时只保留交错的纱线方向和微法线，绒光使用简化可见性。保留 [2022 体绒光](https://www.disneyanimation.com/publications/practical-volumetric-sheen/) 作为逆光和多次散射的对照候选 |
| 蜡质扩散 | [Jimenez 等，2015](https://www.iryoku.com/separable-sss/) 的两次一维扩散，分离漫反射、镜面和轮廓 | 两个全屏 pass，按材质和深度约束采样，不需要时域历史。屏幕外能量、背光透射、跨表面传输需独立验证 |
| 平面镜 | [平面反射的镜像视图与裁剪](https://dev.epicgames.com/documentation/unreal-engine/planar-reflections?application_version=4.27) | 镜面场景多画一次，可反射主视锥外物体。控制范围为一块水平镜、一跳。SSR 和球体近似都不能当作几何正确性的基准 |

## 哪些更高精度的方案值得替换当前近似

- **车漆与光照一起升级。** [Kneiphof 与 Klein，CGF 2025](https://bigs.cs.uni-bonn.de/publications/kneiphof-2025-real) 把离散微面闪点接到动态环境图过滤。文中依赖近似均匀的辐亮度分区，预过滤环境图存储约为光滑材质方案的两倍。基础材质已有 [HDR 预滤](baselines/ibl.md)，车漆仍用解析光箱。下一批先用带窄亮条的 HDR 灯箱，固定相机转灯，测涂层亮度、闪点数和跨帧方差，再决定替换 UV 单元模型。
- **布料正面和逆光分开测。** [Yu 等，SIGGRAPH Asia 2025](https://research.nvidia.com/labs/rtr/publication/yu2025realistic/) 用光线与波动模拟拟合纱束，并对缝隙衍射建模。当前数据只有切线方向和规则平纹。只有在物理纱宽、纱束光学参数及透射有校准样例时，才有条件比较。优先用同一块绸缎的正面、逆光和缩小图检查两条路线，禁止用表面绒光替代透射。
- **绒光层的能量。** [OpenPBR，SIGGRAPH 2025 课程](https://blog.selfshadow.com/publications/s2025-shading-course/openpbr/s2025_pbs_openpbr_notes_v1.3.pdf#page=51) 描述体散射的纤维状微片层。当前 Charlie 直接光使用简化 Neubelt 可见性，环境和底层衰减使用经验拟合。下一步先在恒定白环境下积分出各粗糙度的方向反照率，比较掠射角能量，再决定是否增加查找表。当前未通过完整白炉验证。
- **蜡、皮肤与薄板。** 屏幕方案和[基于介质的 BSSRDF](subsurface-research.md)共同保留，前者用于侧光下的可见面，后者用于离线反射、透射和厚度对照。把像素上的扩散长度与物理平均自由程混用会导致错误的尺度。

## 本批可以怎样检查

[含首批九项的可执行清单](../web/features.json)由 `./xd features` 和 `await window.xd.features()` 读取。所有绑定走 [SceneFile](../crates/xd-scene/src/config.rs)。材质表与程序球、盒以及 GLB 的关系见[调用示例](agent-api.md)。`make demos` 将同一机位的开启图、关闭图和开启图的 PFM 写到 `artifacts/demos/`。

| 演示 | 改动与观察 | 限制 |
| --- | --- | --- |
| [流线车漆](http://127.0.0.1:8080/?scene=lacquer) | 在 `candy` 上把 `coat` 和 `flakes` 分别调为 0。检查长条高光和小面积闪片各自消失。减小分辨率后闪点强度应下降 | 介质清漆使用几何法线。闪点靠 UV 网格和像素导数生成，UV 接缝处可能不连续，未校准真实漆片粒径 |
| [虹彩钛结](http://127.0.0.1:8080/?scene=film) | `film_nm` 取 420、285、0。干涉影响反射，转动相机时曲面颜色改变。基础色通道保持静态 | 环境只取视线夹角。基底从 RGB 法向反射估算等效折射率，无吸收、偏振、空间膜厚图 |
| [镜中相机](http://127.0.0.1:8080/?scene=mirror) | 关闭材质层，比较下半幅镜中机身、镜筒与球。查看 `mirror_draws` 从 13 变为 0 | 单一水平盒顶，仅合成通道显示。镜中不递归、不执行二次扩散。没有粗糙平面过滤或曲面射线 |
| [绒面与织锦](http://127.0.0.1:8080/?scene=velvet) | 将 wine 绒光调到 0，旋转 marigold 切线，降低 lagoon 经纬起伏。比较轮廓亮度、方向高光与法线通道 | 只有着色。没有纱线几何、透光和布料物理。环境高光用三方向近似 |
| [彩蜡浮雕](http://127.0.0.1:8080/?scene=wax) | 比较 `rose` 的 `diffusion_mm` 为 `[59,14,6]` 和 `[5,5,5]` 时凹槽阴影的颜色。比较 `ior` 为 1.42 和 1.5 时的高光 | 扩散只作用于漫反射。没有背光透射、隐藏表面或随机游走。近处同材质接触面仍可能互染 |

### 实现与成本

[介质界面](https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0/Khronos/KHR_materials_ior)由 `F0 = ((ior−1)/(ior+1))²` 得到。车漆底层闪片、绒光、外层清漆依序混合，薄膜修改底层 Fresnel。参数按 [GPU 表布局](../crates/xd-render/src/forward/finish.rs)上传，球与盒不为每行新增绘制。材质层数值更新复用管线。镜面和扩散边界改变时重新加载配置。

[扩散核](../crates/xd-render/src/diffusion.wgsl)的 13 个采样点每轴对称排布。CPU 按 [Burley 2015 的双指数分布](https://blog.selfshadow.com/publications/s2015-shading-course/burley/s2015_pbs_disney_bsdf_notes.pdf#page=7)取环带概率，重新分配给一维区间并归一化。两轴乘积是近似核，方向上有偏差。支撑半径为最大通道尺度的 8 倍，投影上限 80 px。深度差大时用中心样本代替邻居，四个 MSAA 样本的材质编号不一致也旁路。折叠表面、屏幕边缘与放大至半径上限处应单独评估。

- 水平镜复用深度和 MSAA 目标，额外单采样颜色图为每像素 8 B。960 × 600 约增加 4.39 MiB，镜像再提交一次场景。
- 扩散增加一张四重采样 RGBA16Float 和两张单采样 RGBA16Float，每像素共 48 B。960 × 600 约增加 26.37 MiB，1920 × 1080 约增加 94.92 MiB。主颜色多采样附件也需保留到过滤结束。逻辑附件预算未计驱动分配、对齐、纹理、带宽与压缩。
- 关闭 `render.finishes` 让扩展路径的额外绘制归零。仍有默认参数行和 1×1 占位纹理。未引入时间历史、每帧 CPU 读回或附加设备特性。更多细节见[跨端架构](architecture.md)。

[生成脚本](../scripts/build-materials.py)使用 Python 标准库构造四个原创 GLB 和五份场景 JSON。镜中相机复用[已有相机生成器](../scripts/build-camera.py)的输出。重新生成会覆盖对应数据。预览来自原生引擎，例 `./xd render film --set /render/width=320 --set /render/height=200 --out web/preview/film.png`。资产、数据与论文图示分离。实际通过的断言和平台见[验证记录](baselines/materials.md)。
