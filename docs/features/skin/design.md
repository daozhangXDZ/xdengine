# 表皮吸收与双瓣高光 · 技术设计

[需求与验收](requirements.md) · [Jacques 皮肤光学近似](https://www.omlc.org/news/jan98/skinoptics.html) · [扩散滤波](../subsurface/design.md)

## 接口与实现

[场景类型](../../../crates/xd-scene/src/finish.rs)的 `Finish.skin` 可省略。设置时五个字段必填。`melanin` 为黑素体体积分数 0–1，`epidermis_mm` 为单程表皮厚度 0–1 mm，`oil` 与 `weight` 各为 0–1，`oil_roughness` 为 0.1–1。黑素体积和膜厚可取极限值做数学对照，不表示真实个体的参数范围。

[CPU 编码](../../../crates/xd-render/src/forward/finish.rs)用文献基线 A 与黑素体吸收 B，在 610、550、460 nm 三个代表波段估计光学厚度。将 cm⁻¹ 换算成 mm⁻¹，再乘表皮厚度 d。设 m 为体积分数，η 为材料 `ior`，μ 为外部方向与法线夹角的非负余弦。

```text
A = 0.244 + 85.3 exp(−(λ − 154)/66.2)
B = 6.6 × 10¹¹ λ^(−3.33)
τ = ((1 − m)A + mB) d / 10
s(μ) = 1 / sqrt(max(10⁻⁶, 1 − (1 − μ²)/η²))
T = exp(−τ (s(μ_i) + s(μ_o)))
```

[主绘制](../../../crates/xd-render/src/forward.wgsl)以 `weight` 把漫射从原值插值到乘 T 的值，棚灯用 2/3 估计入射余弦。原 GGX 与第二瓣共享 IOR 和法线，按 `weight × oil` 混合，避免直接叠加两份镜面。真皮漫射可以再按 `subsurface`、`diffusion_mm` 过滤。颜色贴图近似真皮反照率，带局部着色。三点采样代替光谱积分，扩散在可见面上进行，不计算背面厚度、血氧与层间多次反射。

## 成本与回退

只支持标准 Forward 的非金属材质，可保留法线贴图、EON 与扩散。拒绝同一行的薄片、其他专用表面、清漆、织物、虹彩和镜面层等。权重归零恢复原 IOR 和扩散下的普通着色。沿用 256 B 行，`sheet.w = −1`，其余三个分量存 τ，`optics.xyz` 存权重、η、油脂比例，`axes.x` 存窄瓣粗糙度。没有专用层的管线用常量去掉分支。

数值热编辑复用阴影和绑定。增删 `skin`、切换专用层类型或跨过扩散零值需重载。没有新增历史或独立附件。启用已有扩散会增加约 48 B/像素，支持半径上限 80 像素。

## 验证与交接

- AC-1 [读回脚本](../../../scripts/check-gaze.py) 中的 `skin` 在 321 × 161 白试片中心，设 IOR 1 排除镜面。以独立 CPU 计算比较 0 与 7% 体积分数的三个通道。
- AC-2 改用黑试片和 IOR 1.4，对照中心与 x = 270 的直接光，打开扩散后核对高光。实际近景见 `controls` 的 `tan`、`plain` 和 `bare`。
- AC-3 `controls` 经 stdin 提交越界和冲突场景。[校验单测](../../../crates/xd-scene/src/finish.rs)另查非法浮点和热编辑边界，三轮数据见[实测](../../baselines/gaze.md)。

运行 `python3 scripts/check-gaze.py`。下一步若替换为多层体散射，保留平面消光比与镜面独立性检查。
