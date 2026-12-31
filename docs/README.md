# XD Engine 文档

| 想了解什么 | 入口 |
| --- | --- |
| 怎样复现双室跨门、漫反射烘焙、薄墙与缺页 | [探针实测](baselines/probes.md) · [向光双室](http://127.0.0.1:8080/?scene=atrium&tick=120) · [读回脚本](../scripts/check-probes.py) |
| 怎样对照 M6 实拍光场、粗糙度与近场反射 | [数值与性能](baselines/ibl.md) · [泻湖余晖](http://127.0.0.1:8080/?scene=laguna) · [读回脚本](../scripts/check-ibl.py) |
| 怎样检查 M5 多光源、帧图、提交、设备恢复与性能 | [实测和对照](baselines/pipeline.md) · [星仪长廊](http://127.0.0.1:8080/?scene=arcade) · [灯表审计](../scripts/check-pipeline.py) |
| 怎样复现 M0–M4 的输入、读回、双眼回放与局限 | [成像与输出](baselines/imaging.md) · [虹膜微距](baselines/gaze.md) · [晶潮标本](baselines/optics.md) · [过桥信使](baselines/crossing.md) |
| 多人或 Agent 怎样拆分需求、设计和验收 | [功能索引与开发流程](features/README.md) · [需求模板](features/templates/requirements.md) · [技术设计模板](features/templates/design.md) |
| 怎样检查厚度阶梯、背光和挡板 | [薄片透射需求](features/thin_transmission/requirements.md) · [技术设计](features/thin_transmission/design.md) · [琥珀光屏实测](baselines/amber.md) |
| 怎样运行、贡献和验证 | [项目首页](../README.md) · [AGENTS.md](../AGENTS.md) |
| Agent 如何按数据操作 | [CLI、场景契约与 Web API](agent-api.md) · [JSON Schema](scene.schema.json) |
| Unreal、Unity、Godot 各条路径提供什么 | [50 个功能族与 6 个验收场景](engine-inventory.md) |
| Unreal 的材质域、实例和 Substrate 怎样对应引擎数据 | [UE 5.7 材质对照与限制](unreal-materials.md) |
| 怎样验证写实反射和非真实感插画 | [微表面公式与扩展实验](shading-models.md) · [NPR 公式与风格化研究](npr.md) · [线性读回与性能](baselines/shading.md) |
| 怎样单独比较覆盖、吸收、法线与漫反射 | [车漆与陶器的预设、读回和耗时](baselines/layers.md) |
| 特殊材质有哪些、怎么对照 | [材质缺口与选型](materials.md) · [SSS 研究](subsurface-research.md) · [本批实测](baselines/materials.md) · [机器清单](../web/features.json) |
| 先实现哪些，如何判定完成 | [阶段与验收](roadmap.md) · [任务数据](../web/roadmap.json) |
| 后期管线与加速怎么测 | [Render Graph、GPU-driven、Forward+、TBDR、IBL、探针和加速](pipeline.md) · [离线估算](../scripts/pipeline-budget.py) |
| Web、跨端 RHI、模型、材质、管线、物理怎么连接 | [架构与接口约定](architecture.md) |
| 预期帧率、内存、画质与当前实测 | [性能与质量预算](performance.md) · [M1 交互对照](baselines/m1.md) · [M0 记录](baselines/m0.md) |
| 学术算法如何成为工程实验 | [PBRT、SIGGRAPH、GDC 与论文索引](research.md) |

文档把**当前实现**、**候选设计**和**实测记录**分开维护。能力对照固定了外部版本。新增主线功能时，在路线图关联对应编号，附场景与预算。若新资料推翻旧结论，保留当时适用的版本和差异。新测量另建带日期的记录并链接原始数据。
