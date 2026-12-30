# XD Engine 协作约定

本文件适用于本仓。目标是 Rust、Web 优先、渲染质量可验证的跨端 3D 引擎。物理以固定步运行，渲染消费快照。首要任务是建立可复用的渲染器和质量参照，演示页用来暴露可观察的行为。

## 开始工作

1. 先读 [README](README.md) 和 [路线图](docs/roadmap.md)，检查 `git status --short`。涉及性能、场景接口或新后端时读 [预算](docs/performance.md) 和 [架构](docs/architecture.md)。沿用用户正在进行的修改。
2. 通过 `./xd roadmap` 读当前重点，`./xd roadmap <任务 ID>` 读实验与依赖。先写实材质、非真实感与动态内容，再做渲染管线、IBL 和探针，最后专项加速。每阶段仍测性能回归。阶段和任务源在 [web/roadmap.json](web/roadmap.json)，更新后运行 `make roadmap`。规划项和已实现能力分开登记。
3. 选择一个能在场景或读回结果上验证的改动。给新增功能关联[能力清单](docs/engine-inventory.md)中的编号，写清输入、支持路径、失败或降级方式、验收条件。
4. 仓库内文档和任务交接以中文为主。Rust、WGSL 和公开接口用英文命名。把用户可见的行为与实验提案分开记录。

## 按功能共同开发

- **开工前** 用 `./xd docs <功能 ID>` 读已有需求和设计。新增行为按[功能开发流程](docs/features/README.md)创建 `requirements.md` 和 `design.md`。先写使用者、边界与可重放的验收条件，再写接口、算法、资源代价与回退。每条 `AC-数字` 在设计中有同号验证方法。
- **交接时** 写明正在修改的接口、已验证的步骤和下一步。行为变更同步需求，技术选型或限制变化同步设计。仅修复已有行为时复用原文档，补回归依据。
- **交付前** 在设计里链接测试和实测，在需求中更新状态、Demo 和对照。执行 `make docs` 后跑 `make check`。草案或开发中的内容保留在文档索引，`web/features.json` 只登记已有可运行实验证据的功能。

## Agent 优先，按功能交付 Demo

- 先用 `./xd help`、`./xd list`、`./xd inspect <id>` 和 [接口手册](docs/agent-api.md) 发现现有能力。用配置和标准输入复现场景，优先通过公开 API 做自动化。`./xd features` 中的 `presets` 提供同机位数值对照。用 `./xd render patina --preset clear` 或 `window.xd.preset("clear")` 复现。新增预设在 `web/features.json` 声明，只改已有数值，测试切回原值与无效输入。
- 每个新增的可观察功能都要有可操作的演示、可重放的输入和检查方法。允许复用场景。标明如何开启、看到什么、如何对照关闭状态、由哪个测试检查、在什么设备上测过。性能功能附前后数据，画质功能检查实际输出。
- 场景源放 `web/scenes/`。每个 Demo 有稳定 ID、中文说明、CLI 入口和浏览器入口。页面缩略图来自引擎本身。新增场景同步浏览器导航、`make demos` 和冒烟检查。覆盖条件用场景数据和能力表达，避免在渲染器内按 Demo 名称分支。
- 配置改动从 `xd-scene` 的 Rust 类型和语义校验开始，`make schema` 更新 JSON Schema。保留版本、stdin、JSON Pointer 覆盖、机器可读统计、失败退出码及旧场景兼容性。不能只在 UI 暴露算法。共用 Session 的 API 要能被 CLI、Wasm 和脚本调用。
- 可执行交接记录包括场景 ID、配置或覆盖项、命令、输出路径、预期结果和限制。示例见 [Agent 批量实验](scripts/agent-demo.py)。

## 代码边界

- `xd-scene` 只定义 CPU 数据及测试场景。场景不得持有 DOM、Rapier 或 GPU 对象。几何以米为单位、右手系、Y 向上，颜色以线性 sRGB 传递。
- `xd-physics` 维护模拟时钟、碰撞与场景同步。保持固定步与补步上限。不要用可变渲染帧间隔直接驱动求解器。
- `xd-rhi` 负责设备协商和跨端能力，底层复用 wgpu。可选功能要区分适配器可用、设备已启用、场景已验证。Web 默认不申请实验特性。
- `xd-render` 负责 GPU 数据布局、WGSL、资源、通道和历史。着色器布局变化同步修改 Rust 编码及测试。明确每个历史缓冲的失效条件。避免主循环同步读回、每帧创建管线或每物体跨 Wasm 调用。
- `xd-lab` 负责窗口或画布、输入、调度、截图与测量。页面控件必须对应真实状态，失败时显示离线标记。调试信息不得遮盖或替代验证结果。
- 工作区禁止 unsafe。更新 Rust、wgpu、Rapier、wasm-bindgen 时一起检查原生和 Wasm。提交依赖锁文件，保持 wasm-bindgen CLI 与 crate 精确同版。

## 验证和交付

- 常规代码改动跑 `make check`。渲染或资源改动再跑 `make gpu-test` 和 `make capture`，查看成图。浏览器相关改动跑 `make smoke`，确认桌面、窄屏、交互和无 WebGPU 路径。
- 给修复补上能复现问题的最小测试。GPU 比较用线性量、像素区域或带容差的通道值。跨后端避免逐字节 PNG 哈希断言。缺少设备时写清未测项。
- 涉及性能的改动保留相同输入和构建条件下的前后测量，区分 CPU、GPU、同步等待、浏览器帧间隔。新决策及其代价写回对应文档。
- `artifacts/`、`target/`、`web/pkg/`、`node_modules/` 是本地输出。只有检查过的展示图可以更新 `web/studio.png`。不要把第三方场景、论文插图或 SDK 默认当成可再分发材料。
- 完成时说明实现范围、验证命令与实测平台、已知限制。没有实际输入、可见结果和回退验证的功能保留为规划或实验。
