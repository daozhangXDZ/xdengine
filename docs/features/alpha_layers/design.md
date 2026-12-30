# GLB 覆盖裁剪和半透明叠色 · 设计

[需求与验收](requirements.md)

## 接口与实现

从 GLB 获取 alphaMode、alphaCutoff、baseColorFactor 与纹理透明度。MASK 在颜色和光源深度通道对同一阈值裁剪。BLEND 的颜色在片元内预乘，实例包围盒中心按视空间深度稳定排序，保留深度测试，关闭深度写入。半透明实例不投影，物体编号和运动信号按 alpha 过半的最近表面取值。

[GLB 读取](../../../crates/xd-scene/src/import.rs)将阈值折算到贴图 alpha。零阈值保留全部；因子低于阈值时整面舍弃。负的实例深度槽编码遮罩阈值与混合系数。主视图和阴影均按贴图采样器裁剪。颜色与 alpha 使用 One、OneMinusSrcAlpha。相等深度按图元及实例索引排序。

## 成本与回退

标准 Forward 上按需建立混合管线，每个混合实例一次绘制。每帧只更新排序，共用网格。相交或自重叠面需要拆分。关闭时回到原不透明绘制。

颜色、法线等诊断允许观察混色，米制深度、物体 ID 和运动只接受 alpha ≥ 0.5 的片元。混合层没有透射阴影。背景折射请使用[解析介质路径](../nested_dielectric/design.md)。

## 验证与交接

- AC-1 反转观察方向及 GLB 图元列表，核对独立的预乘计算。
- AC-2 正投影检查灯光和相机都能穿过裁剪区，比较强制不透明。
- AC-3 在 CLI 比较绘制计数并拒绝插画组合。

[数值回归](../../../scripts/check-imaging.py) · [浏览器回归](../../../scripts/smoke.mjs) · [实测与设备限制](../../baselines/imaging.md)
