# 功能开发与交接

从下面的表格按功能 ID 找资料。先从[M0–M4 实测](../baselines/imaging.md)或[M5 管线实测](../baselines/pipeline.md)找到场景，再按功能 ID 复现。看效果先读需求，准备改代码再读技术设计。表内的「实验」只覆盖对应场景、配置和实测平台。「基线」记录可重复的引擎行为。「草案」和「开发中」的场景只用作参照。

## 开始一项功能

1. 先查 `./xd docs` 与 `./xd roadmap`。已有功能用 `./xd docs eon` 找到原文，就地补充变更。多个算法共用一个 Demo 时，按能独立验收的行为拆分 ID。纯重构或无行为变化的修复可在现有设计下补充依据和回归测试。
2. 新功能选定[能力编号](../engine-inventory.md)、现有基准场景和可选的路线图任务。脚手架只新建本功能目录，重复 ID 会报错。下面的命令演示如何在开发分支起草另一项实验。

```sh
python3 scripts/feature_docs.py new hair_specular --title 发束高光 --family M04 --scene wax --task special_surfaces
```

3. 按[需求模板](templates/requirements.md)写第一份可重放的验收输入，给每项条件一个稳定的 `AC-数字` 编号。修改语义时说明旧场景的影响。删除条件时一起更新测试说明，保留仍有效的编号。例见[车漆吸收](coat_absorption/requirements.md)。
4. 按[技术模板](templates/design.md)说明方案和代价，逐条引用相同编号，指明谁能用哪个命令、哪些输入验证。算法来源和细节可链接专题文档。对尚无数据的性能数字标明目标。例见 [EON 设计](eon/design.md)。
5. 开工时把需求首行下方的状态从 `draft` 改为 `implementing`。协作时在设计的交接段记下正在改的接口、已验证的部分和下一步。交付时以实际 Demo 替换基准，写回结果、失败路径、运行平台及未测项。新材质实验在 [features.json](../../web/features.json) 登记同名条目，状态改为 `experiment`。引擎基础能力用 `baseline`。未完成的提案不写入可运行清单。
6. 在仓库根目录跑 `make docs` 更新目录，随后 `make check`。场景、渲染和浏览器按[协作约定](../../AGENTS.md)追加验证。评审时从 AC 编号出发复跑一条正常路径和一条关闭或失败路径。变更说明可引用[评审模板](../../.github/pull_request_template.md)。

需求和技术设计由开发者维护。下表和 [JSON 索引](index.json)自动生成，合并时先解决原稿冲突，再跑 `make docs`。每项的元数据写在需求标题下，字段格式见模板。草案可保留待填项，交付时必须替换。脚本核对结构、索引、编号对应和链接，画质及技术取舍仍需通过实测和评审判断。

<!-- features:start -->
| 功能 ID | 功能族 | 状态 | 需求 | 技术设计 | 基准场景 |
| --- | --- | --- | --- | --- | --- |
| `all_lights` | L01 | 基线 | [点光、聚光与局部投影](all_lights/requirements.md) | [设计](all_lights/design.md) | [arcade](../../web/scenes/arcade.json) |
| `alpha_layers` | M05 | 实验 | [GLB 覆盖裁剪和半透明叠色](alpha_layers/requirements.md) | [设计](alpha_layers/design.md) | [vitrail](../../web/scenes/vitrail.json) |
| `anisotropy` | M03 | 实验 | [切线方向与各向异性高光](anisotropy/requirements.md) | [设计](anisotropy/design.md) | [velvet](../../web/scenes/velvet.json) |
| `cel` | M01 | 实验 | [插画色阶](cel/requirements.md) | [设计](cel/design.md) | [ink](../../web/scenes/ink.json) |
| `coat` | M03 | 实验 | [单层清漆高光](coat/requirements.md) | [设计](coat/design.md) | [lacquer](../../web/scenes/lacquer.json) |
| `coat_absorption` | M03 | 实验 | [涂层厚度与有色吸收](coat_absorption/requirements.md) | [设计](coat_absorption/design.md) | [patina](../../web/scenes/patina.json) |
| `coat_coverage` | M03 | 实验 | [清漆覆盖与露底](coat_coverage/requirements.md) | [设计](coat_coverage/design.md) | [patina](../../web/scenes/patina.json) |
| `contact_break` | V07 | 基线 | [物理接触与挡板碎裂](contact_break/requirements.md) | [设计](contact_break/design.md) | [crossing](../../web/scenes/crossing.json) |
| `contours` | P04 | 实验 | [屏幕空间轮廓线](contours/requirements.md) | [设计](contours/design.md) | [draft](../../web/scenes/draft.json) |
| `cornea` | M04 | 实验 | [双界面角膜与虹膜视差](cornea/requirements.md) | [设计](cornea/design.md) | [gaze](../../web/scenes/gaze.json) |
| `dual_normals` | M03 | 实验 | [清漆与金属基底的独立法线](dual_normals/requirements.md) | [设计](dual_normals/design.md) | [patina](../../web/scenes/patina.json) |
| `eon` | M01 | 实验 | [粗糙漫反射与漫射白炉](eon/requirements.md) | [设计](eon/design.md) | [clay](../../web/scenes/clay.json) |
| `fixed_step` | G02 | 基线 | [刚体固定步与实例同步](fixed_step/requirements.md) | [设计](fixed_step/design.md) | [kinetic](../../web/scenes/kinetic.json) |
| `flakes` | M03 | 实验 | [程序金属闪片](flakes/requirements.md) | [设计](flakes/design.md) | [lacquer](../../web/scenes/lacquer.json) |
| `forward_plus` | L02 | 基线 | [瓦片与三维分簇照明](forward_plus/requirements.md) | [设计](forward_plus/design.md) | [arcade](../../web/scenes/arcade.json) |
| `frame_compositor` | X03 | 基线 | [分屏、字幕与视频回放](frame_compositor/requirements.md) | [设计](frame_compositor/design.md) | [crossing](../../web/scenes/crossing.json) |
| `ggx_multiple_scattering` | M01 | 实验 | [粗糙金属的多次散射补偿](ggx_multiple_scattering/requirements.md) | [设计](ggx_multiple_scattering/design.md) | [alloy](../../web/scenes/alloy.json) |
| `glb_import` | G01 | 基线 | [静态 GLB 与材质输入](glb_import/requirements.md) | [设计](glb_import/design.md) | [camera](../../web/scenes/camera.json) |
| `gooch` | M01 | 实验 | [Gooch 冷暖制图](gooch/requirements.md) | [设计](gooch/design.md) | [draft](../../web/scenes/draft.json) |
| `gpu_driven` | G02 | 基线 | [GPU 实例和间接提交](gpu_driven/requirements.md) | [设计](gpu_driven/design.md) | [sweep](../../web/scenes/sweep.json) |
| `gpu_driver` | X06 | 基线 | [设备协商、故障恢复与时间戳](gpu_driver/requirements.md) | [设计](gpu_driver/design.md) | [studio](../../web/scenes/studio.json) |
| `hair` | M04 | 实验 | [发束的反射与透射](hair/requirements.md) | [设计](hair/design.md) | [gaze](../../web/scenes/gaze.json) |
| `hatching` | M01 | 实验 | [物体空间交叉排线](hatching/requirements.md) | [设计](hatching/design.md) | [ink](../../web/scenes/ink.json) |
| `ibl` | L09 | 基线 | [HDR 环境照明与镜面预滤](ibl/requirements.md) | [设计](ibl/design.md) | [laguna](../../web/scenes/laguna.json) |
| `ibl_visibility` | L08 | 基线 | [近场球体遮挡与一次反射](ibl_visibility/requirements.md) | [设计](ibl_visibility/design.md) | [laguna](../../web/scenes/laguna.json) |
| `impact_particles` | V04 | 基线 | [碰撞粒子与定种子回放](impact_particles/requirements.md) | [设计](impact_particles/design.md) | [crossing](../../web/scenes/crossing.json) |
| `instancing` | G02 | 基线 | [网格实例与参数矩阵](instancing/requirements.md) | [设计](instancing/design.md) | [sweep](../../web/scenes/sweep.json) |
| `ior` | M01 | 实验 | [介质折射率与法向反射](ior/requirements.md) | [设计](ior/design.md) | [wax](../../web/scenes/wax.json) |
| `iridescence` | M03 | 实验 | [单膜虹彩干涉](iridescence/requirements.md) | [设计](iridescence/design.md) | [film](../../web/scenes/film.json) |
| `light_probe` | L06 | 基线 | [体积漫反射探针与隔墙可见性](light_probe/requirements.md) | [设计](light_probe/design.md) | [atrium](../../web/scenes/atrium.json) |
| `mirror` | L09 | 实验 | [水平单跳平面镜](mirror/requirements.md) | [设计](mirror/design.md) | [mirror](../../web/scenes/mirror.json) |
| `nested_dielectric` | M05 | 实验 | [闭合玻璃与嵌套介质](nested_dielectric/requirements.md) | [设计](nested_dielectric/design.md) | [orbis](../../web/scenes/orbis.json) |
| `projected_decals` | M06 | 实验 | [分层投影贴花](projected_decals/requirements.md) | [设计](projected_decals/design.md) | [orbis](../../web/scenes/orbis.json) |
| `reference_tracing` | L10 | 基线 | [解析场景的渐进参考图](reference_tracing/requirements.md) | [设计](reference_tracing/design.md) | [studio](../../web/scenes/studio.json) |
| `render_graph` | R02 | 基线 | [帧图调度与资源寿命](render_graph/requirements.md) | [设计](render_graph/design.md) | [wax](../../web/scenes/wax.json) |
| `scarf_cloth` | V06 | 基线 | [随步态摆动的围巾](scarf_cloth/requirements.md) | [设计](scarf_cloth/design.md) | [crossing](../../web/scenes/crossing.json) |
| `seascape` | V01 | 实验 | [日照、体积雾云与波面](seascape/requirements.md) | [设计](seascape/design.md) | [headland](../../web/scenes/headland.json) |
| `shadow_cache` | L04 | 基线 | [方向光阴影复用与按需绘制](shadow_cache/requirements.md) | [设计](shadow_cache/design.md) | [studio](../../web/scenes/studio.json) |
| `sheen` | M04 | 实验 | [绒光与边缘染色](sheen/requirements.md) | [设计](sheen/design.md) | [velvet](../../web/scenes/velvet.json) |
| `shot_sequence` | X05 | 基线 | [双视图、线性分层和影片输出](shot_sequence/requirements.md) | [设计](shot_sequence/design.md) | [crossing](../../web/scenes/crossing.json) |
| `skin` | M04 | 实验 | [表皮吸收与双瓣高光](skin/requirements.md) | [设计](skin/design.md) | [gaze](../../web/scenes/gaze.json) |
| `sky_bake` | L05 | 基线 | [静态天空光烘焙](sky_bake/requirements.md) | [设计](sky_bake/design.md) | [atrium](../../web/scenes/atrium.json) |
| `stride_pose` | G08 | 基线 | [机械信使步态与关节回放](stride_pose/requirements.md) | [设计](stride_pose/design.md) | [crossing](../../web/scenes/crossing.json) |
| `stroke_history` | R06 | 实验 | [笔触重投影与物体遮挡](stroke_history/requirements.md) | [设计](stroke_history/design.md) | [passage](../../web/scenes/passage.json) |
| `subsurface` | M04 | 实验 | [屏幕空间次表面扩散](subsurface/requirements.md) | [设计](subsurface/design.md) | [wax](../../web/scenes/wax.json) |
| `tbdr` | X06 | 基线 | [多重采样附件保存策略](tbdr/requirements.md) | [设计](tbdr/design.md) | [ink](../../web/scenes/ink.json) |
| `thin_transmission` | M04 | 实验 | [薄片背光透射](thin_transmission/requirements.md) | [设计](thin_transmission/design.md) | [amber](../../web/scenes/amber.json) |
| `weave` | M03 | 实验 | [平纹经纬与微法线](weave/requirements.md) | [设计](weave/design.md) | [velvet](../../web/scenes/velvet.json) |
<!-- features:end -->
