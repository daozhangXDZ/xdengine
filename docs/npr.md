# 非真实感渲染的对象、光照、笔触和时间

[穿越潮闸](features/stroke_history/requirements.md)扩展了下文的单帧插画，按物体与深度重投影笔触。见[设计](features/stroke_history/design.md)和[画面漂移实测](baselines/imaging.md)。

[深海小艇](http://127.0.0.1:8080/?scene=ink)和[冷暖制图](http://127.0.0.1:8080/?scene=draft)是首批可运行的实验，关联 M01、P04。关闭「插画模式」会恢复普通 Forward，保留当前相机。只想比较色调时，在「分阶色块」与「冷暖制图」之间切换。把轮廓半径和排线浓度分别归零，可以分辨轮廓与明暗的作用。

| 分阶色块与排线 | 冷暖、排线与结构线 |
| --- | --- |
| ![深海小艇](baselines/shading/ink.png) | ![冷暖制图](baselines/shading/draft.png) |

```sh
./xd render ink --set /render/shading/bands=5 --out artifacts/steps.png
./xd render ink --set /render/shading/hatch=0 --out artifacts/paint.png
./xd render draft --set /render/shading/ink_width=0 --out artifacts/no-line.png
./xd render draft --set '/render/shading/tone="cel"' --out artifacts/toon.png
./xd render draft --set '/render/shading={"model":"standard"}' --out artifacts/lit.png
```

## 当前像素怎样形成

[前向着色器](../crates/xd-render/src/forward.wgsl)在法线贴图、双面修正、材质采样和阴影之后分支。[插画代码](../crates/xd-render/src/illustration.wgsl)直接拿光照方向和遮挡率。仅合成通道切换插画，直接光和其他通道保留物理诊断意义。无光照 GLB 图元输出基础色，不写插画引导数据。与 [UE 后处理及光向量接口的限制](unreal-materials.md)对照时，需区分逐光着色、屏幕邻域和模型输入。

### 冷暖与色阶

[Gooch 等，SIGGRAPH 1998](https://users.cs.northwestern.edu/~ago820/SIG98/abstract.html)把可读的中间调留给形状，把极亮和极暗部分留给高光和轮廓。经典起点是 $t=(1+n\cdot l)/2$，让背光面也有梯度。设 $x=n\cdot l$，$V$ 为 PCF 后的阴影可见性，$d=V\max(x,0)$。XD 在原始思想上做了以下艺术化选择，数字均为本仓参数。

$$
\begin{aligned}
t&=\operatorname{sat}\left(\tfrac12+\tfrac12[\min(x,0)+d]-0.24\max(x-d,0)\right)\\
C_c&=k_c+0.26C_b,\qquad C_w=k_w+0.72C_b\\
C_{gooch}&=\operatorname{mix}(C_c,C_w,\operatorname{smoothstep}(0.13,0.82,t))
\end{aligned}
$$

$C_b$ 是线性基础色。$k_c,k_w$ 分别对应 `cool` 和 `warm`。色彩权重使用光向和可见性，固定色板不随灯强改变。曝光仍在合成后生效。金属度与粗糙度只调制形状化高光。此处不对颜料色做白炉断言。

[Lake 等，NPAR 2000](https://markmark.net/npar/npar2000_lake_et_al.pdf)用可控的色调响应产生卡通外观。XD 用解析函数替代渐变图。设 $m=\text{bands}-1$，$q=m\,\operatorname{sat}(0.22+0.83d+0.22\min(x,0))$。

$$
u=\frac{\lfloor q\rfloor+\operatorname{smoothstep}(0.474,0.526,\operatorname{fract}(q))}{m}
$$

$u$ 在冷暗和暖亮端点之间插值。阈值附近留一个窄过渡，参数以色调域为单位。它没有按像素导数调整，远处高频法线仍可能引起跳变。着色条带之后再加图形高光。档数控制明暗分区，材质纹理、排线、高光、MSAA 和色调映射都会增加最终颜色种数。

### 排线怎样跟着物体走

[Praun 等，SIGGRAPH 2001](https://gfx.cs.princeton.edu/pubs/Praun_2001_RH/index.php)的 tonal art maps 在色阶和尺度之间组织笔触。当前选择成本更低的解析交叉线，不需要 UV。

- 两套相位 $p_j=s\,a_j\cdot P_{local}$，$s$ 为 `hatch_scale`。相机移动和刚体变换不会重置相位。它使用网格自身单位，非均匀缩放会拉伸间距，独立网格之间相位也可能断开。
- 令 $w=\max(0.006,\operatorname{fwidth}(p)/2)$，距线中心为 $b=|\operatorname{fract}(p)-0.5|$。线的覆盖为 $1-\operatorname{smoothstep}(0.096-w,0.096+w,b)$。像素足迹从 0.32 到 0.86 个周期时逐渐转为平均覆盖 0.192。
- 两层分别随中暗部和最暗部出现，覆盖率按 $a+b-ab$ 合并后乘 `hatch`。最后向墨色混合。当前方向固定，不随主曲率场转向。大曲率处会聚集或拉长。

### 结构线与边缘覆盖

按 [Saito 与 Takahashi，1990](https://www.sci.utah.edu/~kpotter/Library/Papers/saito%3A1990%3ACRDS/)将几何信号交给后处理。MRT 第一张写线性颜色与插画覆盖，第二张写世界空间着色法线与正向观察深度。4× MSAA 解析后，按覆盖除回法线与深度。在水平、垂直四邻域比较

$$
e_z=\frac{|z_p-z_q|}{\max(z_p,z_q,10^{-3})},\qquad e_n=1-n_p\cdot n_q.
$$

深度项在 0.015–0.055 之间过渡，法线项在 0.12–0.48 之间过渡。取强者后乘两者最小覆盖，再与覆盖差、中心像素的混合覆盖 $4a(1-a)$ 取最大值。线宽用相邻整数采样半径插值，最后合成在 HDR 中。零半径仍保留一次全屏拷贝以允许无重建热调。整体关闭才释放附件。半径单位是渲染像素，改变画布尺寸会改变线宽相对物体的比例。

**失败样例。** 同一像素里两个已完全覆盖的表面可能给出混合深度。相邻同平面、同法线的物体可能没有边界。反过来，密集法线贴图和掠射处也可能出现意外线条。单帧结构线没有语义 ID、隐藏线或矢量路径。可选笔触历史另按实例编号、深度与覆盖过滤，镜头跳转、尺寸或风格改变后重新开始。

## 非真实感方向的下一批实验

按输入依赖排序，均为提案。每个阶段保留可关闭的对照，先用程序资产验证，对照资料只作技术参考。

| 问题与依据 | 需要的数据或新算法 | 验证片段与回退 |
| --- | --- | --- |
| 角色脸、头发、衣褶的阴影控制。[GDC 2015 美术与技术讲义](https://media.gdcvault.com/gdc2015/presentations/Motomura_Junya_GuiltyGearXrd.pdf)、[Pixar 的标量场](https://graphics.pixar.com/library/ToonRendering/paper.pdf) | 阈值偏移、定制法线、独立灯向、分区渐变和头部局部坐标。先验证 $u=H(n\cdot l-\tau(P))$，再做左右脸阴影距离场 | 同一原创头模扫光一周，检查眼窝、鼻影、左右镜像及头发高光。无控制图时回到全局色阶 |
| 工业线稿的遗漏和过密。[Suggestive Contours](https://gfx.cs.princeton.edu/pubs/DeCarlo_2003_SCF/DeCarlo2003.pdf) | 外轮廓 $n\cdot v=0$，内侧提示线检查视向切平面投影 $w$ 的径向曲率 $\kappa_r=0$ 及 $D_w\kappa_r>0$。需要稳定邻接、曲率估计、可见性和阈值 | 旋转倒角、凹槽和圆柱，区分轮廓、折痕与纹理。非流形输入退回屏幕线 |
| 墨线粗细、断笔、笔锋与遮挡。[Active Strokes](https://research.adobe.com/publication/active-strokes-coherent-line-stylization-for-animated-3d-models/) | 建立跨帧的笔画对应、端点、分裂与合并，按弧长控制宽度。屏幕图像也可试[流场引导线稿](https://profiles.umsl.edu/en/publications/coherent-line-drawing/) | 小艇穿过前景栅栏，统计断点数和重新出现时的线宽跳变。缺运动信息时只画当帧 |
| 版画、网点、素描、铅笔 | TAM 尺度与亮度二维层次、UV 方向场、曲率导向笔触。网点按面积而非半径线性映射，孤立圆点在单位方格中的覆盖 $A=\pi r^2$ 仅适用于 $r\le 1/2$ | 灰阶卡、变焦和旋转下检查均值、摩尔纹与方向接缝，超出覆盖范围切为负形或显式积分。低档保留双向排线 |
| 水彩、粉彩、油画与纸张颗粒。[RenderMan 分层风格化](https://renderman.pixar.com/stylizing-the-pixar-ball)、[Fluidymation](https://dcgi.fel.cvut.cz/publications/2021/platkevic-cgf-fluidymation/) | 分开纸纹、物体颜料、图像笔触和湿度。用对象蒙版限制扩散，按顺序复合边缘积色、纸张和干刷 | 接触边界不串色，纸张坐标独立于镜头旋转。低档使用单帧滤镜，不声称物理颜料模拟 |
| 速度线、拖形和多重姿势。[SMEAR，SIGGRAPH 2024](https://mostyle.github.io/blog/sig2024/) | 取前后姿态、顶点速度、运动偏移与艺术家遮罩，独立控制拉长、重复姿势和速度线 | 用 `kinetic` 回放固定 tick，检查运动停止后归零、摄像机运动不误触发、形变不反写碰撞体 |
| 学习式风格迁移和遮挡泛化。[Neural Strokes](https://arxiv.org/abs/2110.03900)、[Yoon 等 2025 预印本](https://arxiv.org/abs/2508.00398) | 需要授权示例、显式轮廓、深度和姿态覆盖样本。单独核算模型体积与推理延迟 | 保留未见姿态和遮挡序列，比较闪烁、轮廓漂移与细节丢失。基础包不依赖权重或联网 |

## 验收如何往前推进

已有 [PFM 检查](../scripts/check-materials.py)验证背光卡片的公式值、共同平移时排线相位、线宽覆盖、开关对照和通道隔离。[浏览器测试](../scripts/smoke.mjs)验证切换、交互、非法参数回滚、重设尺寸和恢复。完整时序指标还没测。计划在冻结光照、只移动相机时输出物体 ID、运动向量与独立笔触覆盖。用通过前后深度和 ID 检查的像素集合 $S$ 计算

$$
D_t=\frac1{|S|}\sum_{p\in S}|A_t(p)-A_{t-1}(p-u_t(p))|.
$$

$u_t$ 是当前像素位置减去前一帧投影位置。遮挡重现单独计数，$S$ 为空则报告样本不足。镜头平移、变焦、姿态改变和纯灯光变化分别取样，避免把有意变化的轮廓当作噪声。记录每帧覆盖率，防止全关笔触也得到低漂移分。
