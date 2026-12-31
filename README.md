# XD Engine

Rust 3D 渲染与物理引擎，Web 优先。**默认实时光栅，静止停帧，按需切换路径追踪。** 浏览器、原生 CLI 和脚本共用版本化场景与渲染会话。24 个 Demo 覆盖 GLB、材质、照明、插画、运动、环境和双视图输出。可从[成像实测](docs/baselines/imaging.md)查看数值与复现条件。

**当前进度**见[路线图](docs/roadmap.md)。M0–M5 已有单机可重放基线。打开[星仪长廊](http://127.0.0.1:8080/?scene=arcade)逐灯调光、切换分簇和全灯，或查看[帧图与多灯实测](docs/baselines/pipeline.md)。M6 已验证 [HDR 环境照明](docs/baselines/ibl.md)和[静态天空光与漫反射探针](docs/baselines/probes.md)，下一项为局部镜面探针与屏幕反射。用 `./xd roadmap` 查计划，用 `./xd features` 查可运行实验，用 `./xd docs` 查验收条件和限制。

[按功能查看需求与技术设计](docs/features/README.md) · [Agent 与 CLI](docs/agent-api.md) · [场景 Schema](docs/scene.schema.json) · [材质实测](docs/baselines/materials.md) · [M1 实测](docs/baselines/m1.md) · [架构](docs/architecture.md) · [路线图](docs/roadmap.md) · [文档索引](docs/README.md) · [协作约定](AGENTS.md)

| [向光双室](http://127.0.0.1:8080/?scene=atrium&tick=120) | [泻湖余晖](http://127.0.0.1:8080/?scene=laguna) | [星仪长廊](http://127.0.0.1:8080/?scene=arcade) |
| --- | --- | --- |
| ![天窗、白瓷球与暗室](web/preview/atrium.png) | ![威尼斯日落中的金属和陶瓷](web/preview/laguna.png) | ![灯光分簇](web/preview/arcade.png) |
| [白炉棋局](http://127.0.0.1:8080/?scene=alloy) | [深海小艇](http://127.0.0.1:8080/?scene=ink) | [冷暖制图](http://127.0.0.1:8080/?scene=draft) |
| ![GGX](web/preview/alloy.png) | ![色阶与排线](web/preview/ink.png) | ![冷暖与结构线](web/preview/draft.png) |
| [虹膜微距](http://127.0.0.1:8080/?scene=gaze) | [晶潮标本](http://127.0.0.1:8080/?scene=orbis) | [镂金叠色](http://127.0.0.1:8080/?scene=vitrail) |
| ![皮肤、发束和瞳孔](web/preview/gaze.png) | ![嵌套介质与贴花](web/preview/orbis.png) | ![透空和混色](web/preview/vitrail.png) |
| [穿越潮闸](http://127.0.0.1:8080/?scene=passage) | [岬角晨光](http://127.0.0.1:8080/?scene=headland) | [过桥信使](http://127.0.0.1:8080/?scene=crossing) |
| ![遮挡后重现](web/preview/passage.png) | ![日照、雾云与波面](web/preview/headland.png) | ![运动与碰撞](web/preview/crossing.png) |
| [流线车漆](http://127.0.0.1:8080/?scene=lacquer) | [虹彩钛结](http://127.0.0.1:8080/?scene=film) | [镜中相机](http://127.0.0.1:8080/?scene=mirror) |
| ![车漆](web/preview/lacquer.png) | ![薄膜](web/preview/film.png) | ![平面反射](web/preview/mirror.png) |
| [绒面与织锦](http://127.0.0.1:8080/?scene=velvet) | [彩蜡浮雕](http://127.0.0.1:8080/?scene=wax) | [日光展台](http://127.0.0.1:8080/?scene=studio) |
| ![织物](web/preview/velvet.png) | ![蜡器](web/preview/wax.png) | ![展台](web/preview/studio.png) |
| [釉蓝银翼](http://127.0.0.1:8080/?scene=patina) | [素陶与白垩](http://127.0.0.1:8080/?scene=clay) | [胶片相机](http://127.0.0.1:8080/?scene=camera) |
| ![涂层](web/preview/patina.png) | ![EON](web/preview/clay.png) | ![GLB](web/preview/camera.png) |
| [琥珀光屏](http://127.0.0.1:8080/?scene=amber) | [铜色矩阵](http://127.0.0.1:8080/?scene=sweep) | [弹跳阵列](http://127.0.0.1:8080/?scene=kinetic) |
| ![薄片背光](web/preview/amber.png) | ![材质矩阵](web/preview/sweep.png) | ![物理阵列](web/preview/kinetic.png) |

运行 `make serve` 后点击场景名。在「向光双室」回放滚动，暂停在第 120 步，切换探针与全局漫射，再用权重视图检查墙后和缺页区域。在「泻湖余晖」切换实拍日落与摄影棚，关闭近场反射，观察铬球中前排瓷球的变化。先在「虹膜微距」切换预设，比较皮肤、发束和角膜，再在「晶潮标本」切换纯水吸收、折射与贴花。转动「穿越潮闸」检查栅栏边缘。拖动「岬角晨光」的时间，或在[双眼回放](http://127.0.0.1:8080/review.html)暂停「过桥信使」，逐帧检查碰撞。机位、场景配置和检查方法见[接口手册](docs/agent-api.md)。

## 用配置驱动引擎

先安装 rustup。目录中的 [rust-toolchain.toml](rust-toolchain.toml) 固定 Rust 1.91.0。以下命令在仓库根目录执行，第一次会构建 release。Bash 启动器 `./xd` 也可换成 `cargo run --locked --release -p xd-lab --bin xd --`。

```sh
./xd list
./xd docs nested_dielectric
./xd render gaze --preset portrait --out artifacts/eye.png
./xd render crossing --tick 196 --out artifacts/bridge.png
./xd sequence passage --frames 5 --orbit .62 --pan .56 --zoom -1.1 --fps 30 --aovs beauty,reprojection --out artifacts/ink-path
./xd sequence crossing --tick 168 --fps 60 --frames 36 --ipd-mm 64 --pq-white 203 --aovs beauty,depth_meters,motion --out artifacts/take
./xd docs thin_transmission
./xd roadmap special_surfaces
./xd features
./xd render amber --preset steps --out artifacts/amber.png --linear artifacts/amber.pfm
./xd render amber --preset opaque --out artifacts/amber-opaque.png
./xd render patina --preset thin --out artifacts/thin.png
./xd render clay --preset lambert --out artifacts/lambert.png
./xd render alloy --set /render/shading/furnace=true --out artifacts/furnace.png
./xd render ink --set /render/shading/bands=5 --out artifacts/ink.png
./xd render film --set /finishes/0/film_nm=285 --out artifacts/film.png
./xd inspect camera
./xd validate web/scenes/studio.json --set /camera/yaw=0.6
./xd render camera --out artifacts/camera.png --linear artifacts/camera.pfm
./xd render kinetic --tick 36 --out artifacts/flight.png
./xd bench studio --mode orbit --frames 120
python3 scripts/agent-demo.py
```

查询、检查与校验不需要 GPU。渲染、测量和能力查询需要可用的 wgpu 适配器。CLI 标准输出只有一个 JSON 文档，错误用非零状态退出。批处理可直接调用编译后的 `target/release/xd`。本仓的[脚本范例](scripts/agent-demo.py)通过 stdin 发送四组材质参数，输出图片、可重放配置和 JSON 汇总。

## Web 实验室

另需 Bash、Make、Python 3 和匹配版本的 wasm-bindgen CLI。已有 0.2.108 时可跳过安装。

```sh
cargo install wasm-bindgen-cli --version 0.2.108 --locked
make serve
```

打开 [本地实验室](http://127.0.0.1:8080/)。可用 `make serve PORT=8081` 改端口。拖动或按方向键旋转，滚轮或加减键缩放。控件支持切换通道、曝光、渲染宽度与导出 JSON。页面初始化后可用 `await window.xd.load('camera')` 和 `await window.xd.idle()` 编排交互。无 WebGPU、未构建或直接打开 HTML 时显示标记过的 M0 静态图。

| Demo | 场景数据 | 验证点 |
| --- | --- | --- |
| [釉蓝银翼](http://127.0.0.1:8080/?scene=patina) | [patina.json](web/scenes/patina.json) | 从裸金属切到零厚界面、35、136 和 260 µm，分别旋转底层及漆面法线 |
| [素陶与白垩](http://127.0.0.1:8080/?scene=clay) | [clay.json](web/scenes/clay.json) | 在同一机位切换 Lambert 与 EON，检查陶瓶棱线、环的边缘和漫反射白炉输出 |
| [虹膜微距](http://127.0.0.1:8080/?scene=gaze) | [gaze.json](web/scenes/gaze.json) | 同机位变更瞳孔直径、角膜折射、发束吸收和表皮色素 |
| [晶潮标本](http://127.0.0.1:8080/?scene=orbis) | [orbis.json](web/scenes/orbis.json) | 切换纯水吸收和界面折射，查看气泡、高光与贴花覆盖 |
| [镂金叠色](http://127.0.0.1:8080/?scene=vitrail) | [vitrail.json](web/scenes/vitrail.json) | 旋转到背面，核对橙青叠色顺序和镂空投影 |
| [穿越潮闸](http://127.0.0.1:8080/?scene=passage) | [passage.json](web/scenes/passage.json) | 转动视角，切换历史有效性，检查前景栅栏后方重新显露的艇身 |
| [星仪长廊](http://127.0.0.1:8080/?scene=arcade) | [arcade.json](web/scenes/arcade.json) | 在“管线与设备”调节 64 盏灯。切换照度、灯表、局部投影、附件、间接绘制，重建设备后核对原图 |
| [岬角晨光](http://127.0.0.1:8080/?scene=headland) | [headland.json](web/scenes/headland.json) | 调太阳高度、时刻、雾消光和波幅，对照山脊、海面与水线 |
| [过桥信使](http://127.0.0.1:8080/?scene=crossing&tick=196) | [crossing.json](web/scenes/crossing.json) | 播放或跳转，开关围巾、挡板碎裂与粒子。[左右眼逐帧对照](http://127.0.0.1:8080/review.html) |
| [流线车漆](http://127.0.0.1:8080/?scene=lacquer) | [lacquer.json](web/scenes/lacquer.json) | 旋转看清漆长条反射，缩放检查翼子板上稳定的闪片与远距淡出 |
| [虹彩钛结](http://127.0.0.1:8080/?scene=film) | [film.json](web/scenes/film.json) | 将膜厚从 420 调至 285 nm，再调为 0，观察曲面反射颜色 |
| [镜中相机](http://127.0.0.1:8080/?scene=mirror) | [mirror.json](web/scenes/mirror.json) | 降低机位看平面镜中的相机底部和镜头，关闭材质层检查镜像绘制消失 |
| [绒面与织锦](http://127.0.0.1:8080/?scene=velvet) | [velvet.json](web/scenes/velvet.json) | 分别选 wine、marigold、lagoon，调绒光强度、切线旋转和经纬起伏 |
| [琥珀光屏](http://127.0.0.1:8080/?scene=amber) | [amber.json](web/scenes/amber.json) · [GLB](web/scenes/amber.glb) | 对照 0.5、1、2 mm 蜡片与等厚组，升降挡板看背光投影，关闭透射检查叶影消失 |
| [彩蜡浮雕](http://127.0.0.1:8080/?scene=wax) | [wax.json](web/scenes/wax.json) | 调整 RGB 扩散距离，检查侧光凹槽与窄高光，切换直接光查看明暗交界 |
| [向光双室](http://127.0.0.1:8080/?scene=atrium&tick=120) | [atrium.json](web/scenes/atrium.json) | 选择 9 / 18 项探针、一次漫反弹和球体接触，检查跨门连续性与隔墙漏光 |
| [泻湖余晖](http://127.0.0.1:8080/?scene=laguna) | [laguna.json](web/scenes/laguna.json) | 切换实拍 HDR、预滤档位和漫射算法，检查三项环境读回与局部反射 |
| [白炉棋局](http://127.0.0.1:8080/?scene=alloy) | [alloy.json](web/scenes/alloy.json) | 勾选白炉后开关多次散射，检查后一排最粗糙棋子的亮度和前排有色衰减 |
| [深海小艇](http://127.0.0.1:8080/?scene=ink) | [ink.json](web/scenes/ink.json) | 切换色阶数、墨线宽度和排线频率，转动镜头看艇身和尾桨 |
| [冷暖制图](http://127.0.0.1:8080/?scene=draft) | [draft.json](web/scenes/draft.json) | 同机位切换色阶和冷暖，关掉排线与描边检查镜筒，关闭插画模式恢复普通光照 |
| [日光展台](http://127.0.0.1:8080/?scene=studio) | [studio.json](web/scenes/studio.json) | 同一机位比较 Forward 和逐帧路径追踪。点击弹起，观察阴影、镜面和休眠。切换路径从初始几何重建 |
| [胶片相机](http://127.0.0.1:8080/?scene=camera) | [camera.json](web/scenes/camera.json) · [GLB](web/scenes/camera.glb) | 旋转检查金属镜筒、橙色机身、贴图和细节。切换基础色、法线、深度定位问题 |
| [铜色矩阵](http://127.0.0.1:8080/?scene=sweep) | [sweep.json](web/scenes/sweep.json) | 7×5 个实例共享一个球体网格，横向粗糙度 0.1–1，纵向金属度 0–1 |
| [弹跳阵列](http://127.0.0.1:8080/?scene=kinetic) | [kinetic.json](web/scenes/kinetic.json) | 45 个动态球、5 个静态盒，120 Hz 固定步。用 CLI 的 `--tick` 定位同一时刻 |

## 验证

| 命令 | 检查内容 |
| --- | --- |
| `make roadmap` | 按 web/roadmap.json 同步路线图中的阶段表，并检查依赖与对照场景 |
| `make docs` | 从需求和技术设计更新[功能索引](docs/features/README.md)及 CLI 使用的 JSON |
| `make check` | 文档、预算算例、格式、Clippy、Rust 单测、GLB 异常输入、CLI 契约、Naga 及 Wasm 编译 |
| `make gpu-test` | 原生像素、线性 HDR、材质逐项开关、白炉积分、互易性、轮廓与排线、法向反射率、跨轮廓扩散、薄片消光和遮挡、历史、非对齐读回、物理和阴影缓存、嵌套介质、镂空投影、运动与重投影、环境、双眼视差和 PQ 色卡 |
| `make demos` | 输出 24 个场景 PNG、双室探针系数、材质及插画开关、白炉对照和线性 PFM 到 `artifacts/demos/` |
| `make movie` | 用 ffmpeg 从两眼同步序列重新生成本站 30 fps 无声示例及轨迹 |
| `make capture` | 原生参考路径 1440 × 900、512 SPP 离屏截图 |
| `make bench` | 日光展台动态相机，输出每帧测量和分位数 |
| `make web` | 构建 `web/pkg/` 中的 Wasm 与绑定 |
| `make smoke` | Playwright 在临时本地端口自动检查 24 个场景、切换、空闲、像素、窄屏和离线回退 |

浏览器测试另需 Node 22 与 npm。运行演示本身不需要 npm。

```sh
npm ci
npx playwright install chromium
XD_BENCH=1 make smoke
```

## 同机位检查局部照明

[![星仪长廊的 64 盏局部灯](web/preview/arcade.png)](http://127.0.0.1:8080/?scene=arcade)

```sh
./xd render arcade --set '/render/channel="local_lux"' --out artifacts/lux.png --linear artifacts/lux.pfm
./xd render arcade --audit on --out artifacts/arcade.png --linear artifacts/arcade.pfm
./xd render arcade --set '/render/pipeline/lights="all"' --out artifacts/full.png --linear artifacts/full.pfm
./xd render arcade --set /render/pipeline/capacity=1 --set '/render/channel="light_count"' --out artifacts/fallback.png
./xd recover crossing --tick 196
```

`lighting.local` 接收米制位置、坎德拉、线性颜色和可选锥角。范围末端平滑截断。局部灯只支持标准光栅、空材质扩展表及无户外环境。方向光、程序棚光和显示亮度没有联合实物标定。详见[参数和读回格式](docs/agent-api.md)。

## 当前边界

标准 Forward 支持 GLB 静态三角形与内嵌 PNG/JPEG 子集，可裁剪镂空、按实例深度叠色。相交半透明面需拆分。镜面限单次平面反射，蜡质与皮肤是屏幕空间近似，[薄片](docs/baselines/amber.md)按已知厚度计算背光。[嵌套介质](docs/baselines/optics.md)限解析球和盒。光谱、真实相机和人体组织尚未做端到端实物标定。

[运动实验](docs/baselines/crossing.md)使用固定步关节、布料和预分块碰撞，GLB 未接入通用骨骼动画。实测平台为 M4 Pro 的 Chromium WebGPU 与原生 Metal。双眼序列与 HDR 文件已做数值验证，真实头显、HDR 显示链、多屏同步、手机、Windows 与 Linux 尚未实测。

[50 个渲染功能族对照](docs/engine-inventory.md)与[研究指南](docs/research.md)用于规划后续工作。阶段验收与限制见[路线图](docs/roadmap.md)。
