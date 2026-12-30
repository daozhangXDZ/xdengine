# 发束的反射与透射 · 技术设计

[需求与验收](requirements.md) · [PBRT 4e 毛发散射](https://www.pbr-book.org/4ed/Reflection_Models/Scattering_from_Hair) · [着色器](../../../crates/xd-render/src/finish.wgsl)

## 接口与实现

[场景](../../../crates/xd-scene/src/finish.rs)的 `Finish.hair` 设置时字段必填。`weight` 和 `r_tt_trt` 三项分别为 0–1 的整体混合权重与 R、TT、TRT 振幅。`diameter_um` 为 1–500 µm，`absorption_per_mm` 三个通道均为 0–1000 mm⁻¹，`tilt_degrees` 为 0–10°，`radial_roughness` 为 0.15–0.65。层的 `ior` 限 1.1–3。`rotation` 允许绕法线旋转根到梢的切线。普通材质粗糙度控制纵向分布，夹到 0.12–0.65，基础色用于关闭对照。

[模型脚本](../../../scripts/build-gaze.py)用三角截面沿曲线收尖，显式给出轴向切线。方向相对垂直于纤维的平面测量。记投影横坐标 h ∈ [−1,1]，折射纵向角 θₜ，折射方位角 γₜ，F 为视线入射的精确非偏振介质 Fresnel。圆柱内的衰减和三条光路的振幅为

```text
D = diameter_um / 1000
T = exp(−absorption_per_mm D cos(γₜ) / cos(θₜ))
R = F
TT = (1 − F)² T
TRT = TT F T
```

各项乘纵向分布和截断于 ±π 的归一化 Logistic 方位分布。纵向分布用缩放 Bessel 函数 I₀(x) exp(−x)，小于 8 的参数用级数，其余用渐近展开。三个出射角偏移为 −2α、α、4α。在 −π/2 到 π/2 之间的截面角 γ 上用 32 个等距中点积分。取 h = sin γ，以 cos γ / 2 为投影权重，使掠射区域有足够的采样点。方位宽度参数小于 0.1 时增加到 64 次。棚灯只用各路径的平均振幅和局部天空色。背光沿灯方向偏移查询阴影。

## 成本与回退

[编码](../../../crates/xd-render/src/forward/finish.rs)复用 256 B 行。`sheet.w = −2`，其余三个分量存 σD，`optics.xyz` 存权重、η、Logistic 尺度，`axes.x` 存倾角。毛发不能同时启用扩散，首个核系数存三条路径权重。没有新增屏幕附件或历史，主要代价是每个毛发片元的求积。关闭专用层恢复普通着色。没有专用层的管线剔除这段代码。

仅标准 Forward 非金属。GLB 需要 UV0、单位切线和正交法线，不接受法线贴图。程序球、盒使用自带切线，供方向校准。光学直径独立于网格实际的收尖宽度。投影覆盖、阴影仍不透明，不能还原纤维间多次散射和更高阶内部路径，视向估计与鳞片偏移也不保证严格互易。几何厚过阴影偏移时可能自遮挡。

## 验证与交接

- AC-1 [读回脚本](../../../scripts/check-gaze.py) 的 `hair` 用已知切线与垂直于发轴的方向照明。50、100 µm 两组在相同方向求比，纵向项抵消。CPU 在投影宽度上用 4096 个位置和双曲余弦写法积分 R、TT、TRT 的衰减。为核对绝对亮度，再将 1024 个采样点代入 I₀ 的定义积分，独立计算纵向分布。
- AC-2 单独输出三项和同时开启的直接光，逐像素比较线性和。旋转鳞片 6°，检查中心扫线峰值位置。切换 `blond` 和 `matte` 看真实眉睫模型。
- AC-3 `controls` 与[校验单测](../../../crates/xd-scene/src/finish.rs)覆盖非金属约束、方向缺失和超范围。三轮数据见[实测](../../baselines/gaze.md)。

运行 `python3 scripts/check-gaze.py`。下一步若改用随机覆盖，保留当前固定轮廓的单根纤维光学对照。
