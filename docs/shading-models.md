# 从反射方程到材质验收

[UE 5.7 对照](unreal-materials.md)解释域、材质图和 Substrate 的分工。本页追踪一条可运行的公式链，另列尚未实现的材质实验。与[插画着色](npr.md)共用线性基础色、金属度、粗糙度、几何、法线、相机和可见性。材质参数的语义决定了哪些公式可以组合。

## 快速核对 M01

打开[白炉棋局](http://127.0.0.1:8080/?scene=alloy)，勾选白炉，切换多次散射。后排是理想白色导体，前排是铜色参数。两排感知粗糙度均从左到右取 0.16、0.4、0.6、0.8、1。先确认最右后方棋子恢复白色，再看前排是否仍然有色。棋盘和背景用来定位物体，白炉只替换各受光表面的入射辐亮度，不能用背景显示值代替测量。

| 一次反射 | 加上多次反射近似 |
| --- | --- |
| ![白炉关闭补偿](baselines/shading/furnace-off.png) | ![白炉开启补偿](baselines/shading/furnace.png) |

```sh
./xd render alloy --set /render/shading/furnace=true --out artifacts/on.png --linear artifacts/on.pfm
./xd render alloy --set /render/shading/furnace=true --set /render/shading/multiple_scattering=false --out artifacts/off.png --linear artifacts/off.pfm
./xd render alloy --set '/render/channel="direct"' --out artifacts/direct.png
make gpu-test
```

[数值与耗时记录](baselines/shading.md)给出对照的设备、输入、阈值与误差。实现分为[构建时积分](../crates/xd-render/build.rs)、[着色器](../crates/xd-render/src/energy.wgsl)和[合成](../crates/xd-render/src/forward.wgsl)。`standard` 保留原有九个材质实验。`ggx` 是显式选择的各向同性实验，关闭多次散射仍保留同一张积分表。

## 一、光从哪里丢了

所有方向都从交点向外。$n$ 为着色法线，$l,v,h$ 分别为光、观察和半程单位方向，$h=(l+v)/\|l+v\|$，$\mu_i=n\cdot l$，$\mu_o=n\cdot v$。下列反射式限上半球，余弦为负的直射贡献为零。BRDF 单位为 $\mathrm{sr}^{-1}$。对理想不吸收的白色反射体，单位辐亮度照满半球应当得到 1。

$$
L_o(v)=L_e(v)+\int_{\Omega^+} L_i(l)V(l) f_r(l,v)\,\mu_i\,d\omega_i
$$

[PBRT 第四版的微表面章节](https://pbr-book.org/4ed/Reflection_Models/Roughness_Using_Microfacet_Theory)给出法线分布与遮蔽项。XD 自行约定 $r=\operatorname{clamp}(r_{factor} r_{map},0.06,1)$，$\alpha=r^2$。不同引擎的感知粗糙度映射需要先换算。这里的 $V$ 是场景可见性，下面的 $G_2$ 只处理微表面。

$$
\begin{aligned}
D(h)&=\frac{\alpha^2}{\pi[1+(\alpha^2-1)(n\cdot h)^2]^2}\\
\Lambda(\mu)&=\tfrac12\left(\sqrt{1+\alpha^2(1-\mu^2)/\mu^2}-1\right)\\
G_1(v)&=\frac1{1+\Lambda(\mu_o)},\qquad G_2(l,v)=\frac1{1+\Lambda(\mu_i)+\Lambda(\mu_o)}\\
F(x)&=F_0+(1-F_0)(1-x)^5,\qquad f_{ss}=\frac{D G_2 F(v\cdot h)}{4\mu_i\mu_o}
\end{aligned}
$$

$F_0$ 由介质的法向反射率与基础色按金属度插值，默认介质取 0.04。粗糙表面一次反射之后，部分出射方向被邻近微面挡住。这部分能量可能继续反射，也可能被材料吸收。[Heitz 等，2016](https://publikationen.bibliothek.kit.edu/en/1000058892)的 Smith 多重散射适合离线参照。这里选择 [Kulla 与 Conty，SIGGRAPH 2017](https://fpsunflower.github.io/ckulla/data/s2017_pbs_imageworks_slides_v2.pdf) 的互易补偿瓣，以固定成本覆盖方向光和常量环境。

## 二、从几何响应分离颜色

固定 $\alpha$，积分时分别取 $F=1$ 与 $F=(1-v\cdot h)^5$。将三个无量纲量存到同一张表里。

$$
\begin{aligned}
E(\mu_o)&=\int f_{ss}|_{F=1}\,\mu_i d\omega_i,\qquad
B(\mu_o)=\int f_{ss}|_{F=(1-v\cdot h)^5}\,\mu_i d\omega_i\\
\bar E&=2\int_0^1 E(\mu)\mu\,d\mu,\qquad
R_{ss}=F_0(E_o-B_o)+B_o
\end{aligned}
$$

- 表坐标为 $(\sqrt{\mu},r)$，49 × 49，每格 2048 个 Hammersley 样本。视余弦下限 0.001。GPU 双线性插值，第四分量留作对齐，合计 38,416 B。Wasm 构建也在宿主上计算，载入场景时上传，帧循环内不积分。
- [Heitz 的可见法线分布](https://jcgt.org/published/0007/04/01/)把观察方向的遮蔽纳入 PDF。按 [Dupuy 与 Benyoub 的球冠法](https://arxiv.org/abs/2306.05044)拉伸观察向量，均匀采球冠，获得半程法线，变换回原空间。反射落到下半球的样本计零，其余的权重简化为 $G_2/G_1(v)$。不能只对有效样本取平均。
- 为让平均反照率匹配运行时的插值，令 $x=\sqrt{\mu}$，对每段的 $4x^3E(x^2)$ 做 Simpson 求积。着色器对近光滑情况的 $1-\bar E$ 设分母保护。

## 三、如何补偿且保留金属颜色

Schlick 的余弦平均为 $\bar F=2\int_0^1 F(x)x\,dx=F_0+(1-F_0)/21$。按 [Hill 2018 第二部分](https://blog.selfshadow.com/2018/06/04/multi-faceted-part-2/)的修正，从两次碰撞起算颜色衰减。下式逐通道计算。

$$
\begin{aligned}
C&=\frac{\bar F^2\bar E}{1-\bar F(1-\bar E)}\\
f_{ms}(l,v)&=C\frac{(1-E_i)(1-E_o)}{\pi(1-\bar E)}\\
R_{ms}(v)&=\int f_{ms}(l,v)\mu_i\,d\omega_i=C(1-E_o)
\end{aligned}
$$

交换 $l,v$ 后 $f_{ms}$ 不变。白导体 $F_0=1$ 时 $C=1$，所以 $R_{ss}+R_{ms}=1$。对粗糙度 1，$D=1/\pi$，一次反射有闭式解 $E(\mu)=1-\mu\ln(1+1/\mu)$，$\bar E=4(1-\ln 2)/3$。法向取 $1-\ln 2\approx0.306853$。这给出了独立于代码的检查点。

**避免自证。** 白导体回到 1 只能检查合成恒等式。即使查错表也可能通过。[测试](../scripts/check-materials.py)还在入射立体角上用 192 × 192 中点积分独立计算一次反射，检查有色反射增量，并在两组对换的方向上用线性读回差除以入射余弦恢复 $f_{ms}$。避免把色调映射后的 PNG 用作能量基准。

**生产路径的边界。** 直接光按 $(f_{ss}+f_{ms})\mu_i V L$ 计算。棚灯分别用反射方向模糊采样和半球天空近似乘 $R_{ss},R_{ms}$，依然有简化遮蔽和距离衰减。白炉跳过这些近似。非金属环境漫反射按剩余能量分配，直射沿用旧的漫反射项。白炉实验只证明指定导体响应，尚未证明完整介质、颜料和分层模型的能量守恒。白炉不改变直接光或调试通道。

## 四、已接入 Forward 的粗糙漫反射与单层涂层

[实现](../crates/xd-render/src/surface.wgsl)和[数值验收](baselines/layers.md)对应标准着色路径上的 `finishes`。二者能独立关闭。前文 GGX 查表管线仍要求空扩展表。

### 粉笔、陶土、粉底的粗糙漫反射 · M01

[EON，JCGT 2025](https://jcgt.org/published/0014/01/06/paper.pdf)把粗糙漫反射的单次与多次散射拆开。令 $r_d$ 为独立的漫反射粗糙度，$s=l\cdot v-\mu_i\mu_o$，$t=\max(\mu_i,\mu_o)$ 当 $s>0$，否则 $t=1$。

$$
A=\frac1{1+(1/2-2/(3\pi))r_d},\quad
f_1=\frac{\rho A}{\pi}(1+r_d s/t),\quad
\bar E_d=A[1+(2/3-28/(15\pi))r_d]
$$

令 $S=\sqrt{1-\mu^2}$。为避免掠射角出现 $0/0$，把 $(1-S^3)/\mu$ 化为 $\mu(1+S^2/(1+S))$。按论文式 19 和 Listing 1 求单次反照率与补偿项。

$$
G(\mu)=S\left[\arccos\mu-S\mu+\tfrac23\left(\mu(1+S^2/(1+S))-1\right)\right],\quad
E_d(\mu)=A(1+r_dG/\pi)
$$

$$
C=\frac{\rho^2\bar E_d}{1-\rho(1-\bar E_d)},\quad
f_d=f_1+\frac{C}{\pi}\frac{(1-E_d(\mu_i))(1-E_d(\mu_o))}{1-\bar E_d}
$$

在 WGSL 中先消掉分子与分母公共的 $A r_d$，避免小粗糙度时两次相减。$r_d=0$ 直接返回 Lambert。均匀照明时方向反照率为 $\rho E_d(\mu_o)+C(1-E_d(\mu_o))$。程序天空以该值近似，主光直接求 $f_d$。`diffuse_furnace` 用于检查漫射分量。标准着色合成时另乘金属度和 Fresnel 权重，完整材质的能量平衡仍需独立验证。

`clay` 的 `lambert` 和 `eon` 预设只改 `diffuse_roughness`。[读回脚本](../scripts/check-materials.py)以入射余弦、方位角和出射余弦做独立数值积分，不调用上面的 $G$ 或平均反照率闭式。用有色片减去同粗糙度黑片消除镜面，再除灯色、入射余弦和漫射 Fresnel 权重。

### 清漆、吸收、金属基底和横向覆盖 · M02、M03

[Belcour 2018](https://belcour.github.io/blog/research/publication/2018/05/05/brdf-realtime-layered.html)用统计量近似分层传输。[Epic 的 Substrate 讲义](https://advances.realtimerendering.com/s2023/2023%20Siggraph%20-%20Substrate.pdf)解释如何组织和简化操作树。`patina` 采用无散射平行层，单程透射 $T(\mu_t)=\exp(-\sigma_a d/|\mu_t|)$，$\mu_t$ 由 Snell 定律求得。忽略相干性、界面折射立体角变化和层间回弹时，穿往底层再返回的权重大致为

$$
W=(1-F_i)(1-F_o)T(\mu_{t,i})T(\mu_{t,o}).
$$

`varnish` 固定 $\eta=1.5$，顶层 GGX 沿自己的扰动法线求值。双程 [Beer–Lambert 衰减](https://www.pbr-book.org/4ed/Volume_Scattering/Transmittance)只施加到底层，入射与出射界面用 Schlick，入射光、观察方向与漆面法线求夹角。光箱近似取入射余弦 $2/3$。底层角度仍用外部方向，未重算折射后的半程向量。与[UE 双法线](https://dev.epicgames.com/documentation/en-us/unreal-engine/using-dual-normals-with-clear-coat-in-unreal-engine)一样，表面与基底能分开控制。XD 的遮罩打包由[场景约定](agent-api.md)定义。

令 $c$ 为遮罩后的覆盖率。每个直接光或光箱分量按 $(1-c+cW)L_{base}+cL_{top}$ 合成。覆盖率归零应去掉整个涂层。仅令厚度为零仍可见界面反射。薄膜干涉则要保留相位 $\delta=4\pi\eta d\cos\theta_t/\lambda$ 与界面相位翻转，[当前模型](materials.md)只有单膜二阶近似。按 [OpenPBR 规范](https://academysoftwarefoundation.github.io/OpenPBR/index.html)转换时，`thin_film_thickness` 的微米要乘 1000 转成 XD 的纳米，独立于场景米制。尚未实现 OpenPBR 导入、多界面回弹或将两层折叠为单瓣的自动降级。

## 五、待验证的复杂材质

| 材质和依据 | 缺的输入或算法 | 可判定的验收与低档策略 |
| --- | --- | --- |
| 车漆、亮片、雪地 M03。[面光源闪片 2024](https://cg.cs.uni-bonn.de/publications/kneiphof-2024-real)、[动态环境闪片 2025](https://cg.cs.uni-bonn.de/publications/kneiphof-2025-real) | 把闪片个数与像素足迹、光源张角、微面朝向关联。环境可分区估计反射到各区域的概率 | 在 `lacquer` 缩放及旋灯时测平均亮度、方差与连续帧闪烁。远景应收敛到连续分布。当前仅淡出 |
| 绒毛、桃皮、天鹅绒 M04。[Disney 多次散射绒光](https://www.disneyanimation.com/publications/practical-volumetric-sheen/) | LTC 拟合体积绒光和基底衰减，比较法线方向纤维与现有 Charlie | 固定半角扫描背向与掠射，检查基底不会重复增能。低档保留现有近似 |
| 丝绸、斜纹与透明织物 M03、M04。[Yu 等 2025](https://research.nvidia.com/labs/rtr/publication/yu2025realistic/) | 需要纱股捻度、孔隙和反透射。论文用光线模拟拟合平均散射，波动模型校准变化和衍射 | 同一裁片测经纬互换、背光孔隙和远景统计，缺数据退回各向异性表面。另用物理解算器处理形变 |
| 毛发、毛皮、羽毛 M04。[SIGGRAPH 2025 Strand 课程](https://blog.selfshadow.com/publications/s2025-shading-course/) | 独立曲线切线、截面、吸收和纵向粗糙度。分开评估表面反射、穿透、内反射与发束间散射 | 单束逆光、双峰随切向旋转、发片覆盖稳定性。低档用带方向的发片，单独检查排序 |
| 皮肤、玉、蜡、叶片 M04。[扩散与透射研究](subsurface-research.md) | 区分表面间 BSSRDF 和薄片背光，半径、厚度、吸收各有单位 | 检查厚薄阶梯、不同肤色交界和耳廓逆光，低档保留局部光照。[琥珀光屏](baselines/amber.md)已测平片透光，[蜡器](features/subsurface/requirements.md)只测屏幕扩散 |
| 玻璃、水与有色介质 M05。[PBRT 介质界面](https://pbr-book.org/4ed/Reflection_Models/Dielectric_BSDF) | 区分薄片和封闭体，维护介质出入、折射、全反射和透射路径长度 | 临界角两侧、嵌套杯壁与水面、屏幕外背景分别测。缺后表面或追踪能力时显式报告近似 |
| 眼球、虹膜 M04。[UE 模型与几何要求](unreal-materials.md) | 分开角膜反射和折射、虹膜平面、巩膜散射与湿润边缘 | 侧视虹膜视差与眼球运动中高光分离。缺眼球标定数据时保留普通材质 |
| 实测材料和神经压缩 M02。[PBRT 实测 BSDF](https://pbr-book.org/4ed/Reflection_Models/Measured_BSDFs)、[SIGGRAPH 2025 课程](https://blog.selfshadow.com/publications/s2025-shading-course/) | 保存测量坐标系、角域、采样 PDF、授权和训练分布 | 用保留角度检查互易、非负、能量上界、角度误差与解码成本。退回拟合参数而非随包分发原始数据库 |
