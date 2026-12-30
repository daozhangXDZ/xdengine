# 次表面散射选型与验收

**建议从侧光下的蜡球和逆光下的薄板开始。** 前者检查光从亮面向暗面扩散多远、镜面高光是否保留。后者检查光能否穿过背面，以及厚度、外部遮挡是否起作用。两项可以独立失败。皮肤近景还需检验毛孔和鼻翼边界，布料薄片的背光与表面绒毛高光另测。

本文细化[能力清单](engine-inventory.md) M04，涉及 M01、M03、M05、L03、L10、R06、P01。**本批已验证的次表面散射（SSS）路径为屏幕空间两次一维扩散**，覆盖范围和实测以[材质说明](materials.md)为准。另有[已知厚度薄片的背光实测](baselines/amber.md)，使用独立的直接光项。其余算法与下列验收目标为研究建议。

## 1. 先确定材料参数的物理含义

[Jensen 等，SIGGRAPH 2001](https://graphics.stanford.edu/papers/bssrdf/) 将单次散射和多次散射的偶极扩散近似结合。双向次表面散射反射分布函数（BSSRDF）允许光的入射点和出射点不同。局部近似平坦、厚度远大于散射距离时，可用随两点距离衰减的径向分布。耳廓、蜡片或分层皮肤要考虑第二个边界，可对照 [Donner 与 Jensen，SIGGRAPH 2005](https://graphics.ucsd.edu/~henrik/papers/layered/) 的有限厚度、多层反射和透射模型。

| 输入约定 | 依据与转换 |
| --- | --- |
| 创作参数 | [Burley，SIGGRAPH 2015 课程 §2.4，式 5–6](https://blog.selfshadow.com/publications/s2015-shading-course/burley/s2015_pbs_disney_bsdf_notes.pdf#page=7) 把表观漫反射色与 RGB 扩散尺度 `d` 分开。可用权重在局部漫反射和扩散结果间插值，保留独立镜面项，避免在照明扩散前后重复乘以底色。 |
| 介质参数 | [OpenPBR 的 Subsurface](https://academysoftwarefoundation.github.io/OpenPBR/index.html) 用 `subsurface_radius × subsurface_radius_scale` 表示各通道平均自由程，未标单位时默认厘米。换算到米后，正的平均自由程 `ℓ = 1/(σa + σs)`。表观颜色与单次散射反照率 `σs/(σa + σs)` 也有区别。按 [Christensen 与 Burley，Pixar 技术备忘录 15-04](https://www.seanet.com/~myandper/abstract/memo1504.htm) 选择匹配入射条件的拟合或用平板标定，避免直接令 `d = ℓ`。 |
| 薄片与实体 | [glTF 漫透射](https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Khronos/KHR_materials_diffuse_transmission/README.md) 可近似薄布、纸张的背光，不能给出沿表面的扩散宽度。[KHR_materials_volume](https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Khronos/KHR_materials_volume/README.md) 单独定义体积边界和吸收，散射部分跟踪 [KHR_materials_scatter 提案 #2579](https://github.com/KhronosGroup/glTF/pull/2579)。本次核对时提案尚未合并。 |

**先做一个能独立检查的归一化扩散核。** 按 Burley 式 5，单通道面积密度为 `R(r) = [exp(−r/d) + exp(−r/(3d))] / (8πdr)`。乘以环带面积因子 `2πr` 再积分，半径内的能量为 `F(r) = 1 − ¼ exp(−r/d) − ¾ exp(−r/(3d))`。用 `F(r外) − F(r内)` 分配环带权重，中心像素积分覆盖面积，避免在 `r = 0` 直接除零。半径 `3d` 只覆盖约 71.2%，`12d` 约 98.6%。这些数值可用作 CPU 核测试，截断半径、丢失能量和离散归一化分别记录。

## 2. 按可见问题选择算法

| 观察目标与一手资料 | XD 的候选实现 | 何时切换或降级 |
| --- | --- | --- |
| 侧光下的明暗交界。读 [Penner，Pre-Integrated Skin Shading，2011](https://advances.realtimerendering.com/s2011/) 与 [NVIDIA FaceWorks 实现说明](https://github.com/NVIDIAGameWorks/FaceWorks/blob/master/README.md) | **Web 低成本试验**。用曲率和 `N·L` 查预积分表，阴影另查表。先用球的已知曲率，再测顶点曲率插值、模型缩放和低频法线。可在 Forward 内完成。 | 局部查表无法感知任意邻近的光照图案。窄投影、强色边或近景需要真实邻域时改用扩散核。缺曲率或远处投影极小时退回原漫反射。 |
| 近景上柔化投影，保留清晰油脂高光。读 [Jimenez 等，Separable Subsurface Scattering，CGF 2015](https://www.iryoku.com/separable-sss/downloads/Separable-Subsurface-Scattering.pdf) | **Web 近景优先**。仅滤线性漫反射照明，横纵各一遍一维卷积。用深度、连通表面标识和扩散配置拒绝跨边界采样，剩余权重归一化。与二维径向积分比较。 | 细亮点出现十字形、斜向边比竖边更宽时，加测下行的二维采样。边缘无有效邻居时保留中心。屏外入射与背面透光另算。 |
| 保持径向分布。对照 [Unity HDRP 6000.0 的计算着色器](https://github.com/Unity-Technologies/Graphics/blob/6000.0/staging/Packages/com.unity.render-pipelines.high-definition/Runtime/Material/SubsurfaceScattering/SubsurfaceScattering.compute) | 按 Burley 分布对半径做重要性采样，按投影尺度选择二维样本位置，以线性深度差限制权重。先用固定样本序列，单列噪声和读取成本。 | 两遍可分离卷积近似和二维归一化扩散有不同误差。若改善不足以抵消读带宽和运动闪烁，保留两遍方案。 |
| 薄耳、蜡边逆光。读 [Jimenez 等，Real-Time Realistic Skin Translucency，2010](https://www.iryoku.com/translucency/downloads/Real-Time-Realistic-Skin-Translucency.pdf) | **独立的背光试验**。先用已知板厚，再用灯光空间的入射点和出射点估计路径长度，按厚度和光向查询 RGB 透射响应。用外部遮挡限制入射光，与同侧漫反射共用能量预算。 | 常规阴影图只给首个深度。不同对象重叠、凹面多次进出或阴影偏移过大时会误判厚度。缺可靠配对时改用标定厚度贴图，仍无效则关背光，保留同侧扩散。 |
| 特写跨越轮廓或视角变化大。读 [d’Eon 等，EGSR 2007](https://research.nvidia.com/publication/2007-06_efficient-rendering-human-skin) 和 [GPU Gems 3 第 14 章](https://developer.nvidia.com/gpugems/gpugems3/part-iii-rendering/chapter-14-advanced-techniques-realistic-real-time-skin) | 在物体 UV 空间用多尺度高斯和拟合分层皮肤，卷积辐照度，校正 U、V 方向拉伸。保留视图不可见但仍受光的表面。 | 需要可独立写入、无重叠的图集和接缝处理。镜像 UV、重复平铺或大量小物体不宜直接投入此路径，退到屏幕空间。 |

**参考器分两步。** 用 [Habel 等的 Photon Beam Diffusion，2013](https://cs.dartmouth.edu/~wjarosz/publications/habel13pbd.html)、[PBRT 第三版 §15.5](https://pbr-book.org/3ed-2018/Light_Transport_II_Volume_Rendering/Subsurface_Scattering_Using_the_Diffusion_Equation) 和 [v4 的 BSSRDF 源码](https://github.com/mmp/pbrt-v4/blob/master/src/pbrt/bssrdf.cpp) 核对单次与多次散射表、径向采样和 PDF。再按 [Chiang、Kutz、Burley，SIGGRAPH 2016](https://media.disneyanimation.com/uploads/production/publication_asset/153/asset/siggraph2016SSS.pdf) 在闭合几何中逐段采样自由程和方向，跟踪光穿过真实边界的位置。先用均匀各向同性介质，对齐界面模型、单位、相函数和吸收系数，保存不同种子的线性均值和置信区间。用随机游走检查薄区和强曲率处的扩散偏差，参考噪声过大时暂不判优。

## 3. 在 XD 中怎样复现

**M1 原始基线**只有基础色、粗糙度、金属度三个程序材质参数。[Forward 着色器](../crates/xd-render/src/forward.wgsl)的普通不透明路径合并漫反射和镜面项，[主绘制](../crates/xd-render/src/forward.rs)将 4× MSAA 颜色解析到单张 RGBA16Float，反向 Z 主深度随即丢弃。`direct` 也含镜面，`depth` 是观察通道。[M0 参考路径](architecture.md)仅处理解析几何外表面，无法作 SSS 真值。

**Forward 扩展**通过[材质配置](../crates/xd-scene/src/finish.rs)的 `/finishes/<index>/subsurface` 控制扩散权重，0 关闭，1 完全采用扩散的漫反射。`/finishes/<index>/diffusion_mm` 为三个通道的长度，每项 0.001–1000 mm，默认 `[1, 0.5, 0.25]`，与米制几何比较前乘以 0.001。该参数不能直接作为平均自由程。与 Burley 的 `d` 比较时先匹配径向能量或阶跃宽度。

下面用 `studio` 构造**关闭散射的基线**。半径 40 mm 的单球使用侧光和正视相机。将 `render` 换成 `validate` 并去掉输出参数即可无 GPU 校验。

~~~sh
./xd render studio --set /physics=false --set '/geometry/blocks=[]' \
  --set '/geometry/spheres=[{"center":[0,0,0],"radius":0.04,"material":{"base_color":[0.6,0.45,0.3],"roughness":0.3,"metallic":0}}]' \
  --set '/camera/target=[0,0,0]' --set /camera/distance=0.24 --set /camera/yaw=0 --set /camera/pitch=0 \
  --set '/lighting/sun=[1,0,0]' --set /lighting/shadow_extent=0.2 --set '/render/channel="direct"' \
  --out artifacts/sss-off.png --linear artifacts/sss-off.pfm
~~~

制作开关对照时，把上述命令改为 `inspect` 并去掉输出参数。取返回的 `data.scene`，在根节点设置 `"finishes":[{"name":"wax","subsurface":1,"diffusion_mm":[1,0.5,0.25]}]`，给球的 `material` 增加 `"finish":0`。将完整场景分别送入 `./xd validate - --set /finishes/0/subsurface=0` 和权重为 1 的同一命令。两组配置都应合法。渲染时改用 `render -` 并给两组指定不同的 PNG 和 PFM 路径。

**当前结果。** [线性测试](../scripts/check-materials.py)覆盖单球扩散、全金属对照和混合边缘。4× MSAA 逐样本核对材质索引，混合边缘保留原值。[扩散实测](baselines/materials.md)之外的二维径向误差、曲面背光和随机游走仍待评估。 4× MSAA 边缘要测两种散射材质各占两个样本的情况。若直接平均离散材质编号，1 和 3 会得到无关的 2。应按样本分开处理或保守旁路。按 [W1 预算](performance.md)，1920 × 1080 下两张单采样 RGBA16Float 中间图逻辑大小约 31.6 MiB，另计深度、标识、MSAA 峰值。无 SSS 材质时应跳过额外通道。

| 拟议 Demo `sss-lab` 的固定输入 | 待实现的检查与失败条件 |
| --- | --- |
| 单球权重 0、1，`diffusion_mm = [1, 0.5, 0.25]`，960 × 600 与 1920 × 1200，同视角 | 权重 0 应复现基线。分离后的镜面分量保持不变。分辨率翻倍后，以毫米换算的扩散宽度应稳定。权重为零仍有染色、出现非有限值或高光展宽均失败。 |
| 同一平板上投射水平、45° 的明暗阶跃，再换均匀白光和单个亮点。旁边紧贴一块禁用 SSS 的黑板 | 在各通道归一化的漫反射图上测 10%–90% 过渡宽度，预期红大于绿、绿大于蓝。对照 CPU 径向核记录方向误差。均匀输入中心漂移超过 1% 或黑板边缘串色即排查。 |
| 正对背光的同材质板厚 2、4、8 mm，灯向 `[0,0,-1]`，再在光源侧放入独立不透明挡板 | 取中央区域的透射分量，与已知厚度及随机游走结果对照。使用吸收大于零的均匀介质，随厚度增加透射应衰减。挡板完全遮光仍发亮或将空气间距计入厚度即失败。 |

以上距离和阈值是测试输入与建议判据。按[接口手册](agent-api.md)保留场景、分量 PFM、开关差图、平台与整帧成本。分别关闭厚度估算、邻域读取和整个 SSS，检查各级回退。
