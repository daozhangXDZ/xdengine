# Agent 接口 v1

最小闭环为发现能力、读取配置、修改、验证、渲染、检查统计和产物。浏览器和 CLI 共用 [SceneFile](../crates/xd-scene/src/config.rs)、[Session](../crates/xd-lab/src/lib.rs) 和着色器。自动化可直接读写数据，无需模拟鼠标点击。

## 1. 进程契约

从仓库根目录运行 `./xd help`。第一次会通过 Cargo 编译。构建成功后可直接调用 `target/release/xd`，把 `XD_SCENES` 指向场景目录即可重定位内置资产。Windows 可直接使用 `cargo build --locked --release -p xd-lab --bin xd` 构建的可执行文件。

- 成功返回退出码 0，stdout 为 `{"api":1,"ok":true,"data":...}`。参数错误、无效资产或设备申请失败返回非零退出码和 `{"api":1,"ok":false,"error":{"message":"..."}}`。调用者先判断退出码和 api，再消费数据。编译器与进程启动故障可能仅有 stderr。
- `list` 返回本地场景 ID、标题、描述、模型和物理开关。`schema` 返回由 Rust 类型生成的 [JSON Schema](scene.schema.json)。`capabilities` 申请原生适配器，返回当前后端、渠道、资源上限和实际启用状态。
- `inspect` 返回规范化的 `data.scene`、GLB primitive 的局部包围盒、顶点与索引数、实例数、贴图引用及图像尺寸。`validate` 解析并校验场景和关联模型，不创建设备。JSON Schema 之外的跨字段限制以 `validate` 为准。
- `bake` 在 CPU 烘焙静态天空光，返回全部世界空间探针和基函数，详见[漫反射探针](#漫反射探针)。
- `render` 输出 PNG 和统计。默认写 `artifacts/frame.png`，可用 `--out` 指定。若目标存在会覆盖，批量任务建议按场景、参数和帧编号区分路径。`--linear` 额外保存曝光和显示变换前的 PFM，RGB、小端 f32、自底向上。Forward 读 RGBA16Float，reference 读 RGBA32Float 未滤波样本均值。调试通道导出的是对应数据。
- `--tick N` 对物理场景从初始状态起跳或播放指定步态，按 120 Hz 前进最多 N 步，休眠后停止。取值 0–3600。读取 `stats.physics_ticks` 获取实际求解步数。Web 交互使用插值，离屏捕获使用整步。
- `bench` 支持 `--mode orbit|static|physics`、`--warmup 0..1000`、`--frames 1..10000`。默认 orbit、20、120。输出 `data.frame_ms` 原始数组和 `data.bench` 分位数。static 强制绘制，用来量重复工作的成本。浏览器闲置由停帧测试单独验证。参考路径的非 orbit 模式限制总帧数不超过所配采样上限。

```sh
./xd help
./xd capabilities
./xd inspect camera
./xd validate studio --set /geometry/spheres/0/material/roughness=0.65
./xd render studio --set '/render/path="reference"' --set /render/samples=64 --out artifacts/ref.png
./xd render sweep --set '/render/channel="roughness"' --out artifacts/roughness.png
./xd render kinetic --tick 36 --out artifacts/0036.png
./xd bench studio --mode orbit --warmup 300 --frames 1800
```

### 查找一项功能的开发文档

```sh
./xd docs
./xd docs coat_absorption
./xd docs thin_transmission
```

`docs` 无需 GPU。`data.features[]` 覆盖[功能文档索引](features/README.md)，传入一个 ID 则 `data` 直接返回该项。`requirements` 与 `design` 都是仓库根目录相对路径。`acceptance` 中的编号把需求条件和设计中的验证方法配对。部分记录还包含 `task`、实测报告 `evidence` 和单项对照参数 `disable`。未知 ID 或多余参数会非零退出。CLI 编译时嵌入[索引文件](features/index.json)，编辑后用 `make docs` 更新并通过 `./xd` 重新构建。

| 文档状态 | 如何使用 |
| --- | --- |
| `draft`、`implementing` | 先读需求与待决问题。`scene` 指向已存在的对照，不代表新算法可用 |
| `experiment` | 对应 `./xd features` 的同名材质或着色实验，可用 `disable` 复现对照 |
| `baseline` | 引擎已有基础行为，按需求文件里的命令复现。设备能力仍需单独检查 |

路线图任务可以包含多个功能。要从 `./xd roadmap` 的当前重点进入一项具体工作，可筛选 `task` 字段。以下只输出文件路径，不申请设备。

```python
import json, subprocess

def query(command):
    return json.loads(subprocess.check_output(["./xd", command]))["data"]

focus = query("roadmap")["focus"]
for entry in query("docs")["features"]:
    if entry.get("task") == focus:
        print(entry["status"], entry["requirements"], entry["design"])
```

### 发现当前研发任务

`./xd roadmap` 返回 [web/roadmap.json](../web/roadmap.json) 中的阶段、任务与当前重点。CLI 编译时嵌入，浏览器按需加载。无 GPU 可通过 CLI 或直接读取 JSON。任务查询示例为 `./xd roadmap forward_plus` 和 `await window.xd.roadmap('forward_plus')`。未找到任务时 CLI 非零退出，浏览器 Promise 拒绝。

- `scope=planning` 表示研发计划。`focus` 是当前首项任务 ID，`stages` 的顺序表示研发优先级。`baseline` 阶段保留已有参照，`focus` 阶段正在推进，`planned` 阶段尚待实现。阶段状态不能替代单项能力检查。
- `tasks[]` 中每项有稳定 ID、所属阶段和 `depends_on`。按列表顺序读取时，依赖项一定在前面。任务的 `baseline` 是可运行的内置场景 ID，`demo` 描述实验输入，可选的 `evidence` 列出同任务已验证的 `docs` 功能编号，`acceptance` 和 `fallback` 约定验收与回退。切换外部场景目录后要重新检查 ID。
- 新建任务时修改 JSON，再用 `make roadmap` 同步阶段表。`make check` 只检查一致性，不自动改写。已测过的功能另行维护在 `features` 和 `capabilities` 中。

以下脚本从当前重点自动选出对照场景，改动前可直接留存一份输入和线性基准。

```python
import json, subprocess
from pathlib import Path

def xd(*args):
    return json.loads(subprocess.check_output(["./xd", *args]))["data"]

plan = xd("roadmap")
task = xd("roadmap", plan["focus"])
scene = task["baseline"]
stem = Path("artifacts/plan") / task["id"]
stem.parent.mkdir(parents=True, exist_ok=True)
stem.with_suffix(".json").write_text(json.dumps(xd("inspect", scene)["scene"], indent=2), encoding="utf-8")
xd("render", scene, "--out", str(stem.with_suffix(".png")), "--linear", str(stem.with_suffix(".pfm")))
```

该示例保留模型引用。重放时让 GLB、HDR 与配置相邻，或从 `web/scenes/` 通过 stdin 送入 JSON。后期实验的内存预估用 `python3 scripts/pipeline-budget.py --capacity 16`。该工具只做算术估计，不申请设备或更改渲染器。

## 2. 配置、脚本和回放

`inspect`、`validate`、`render`、`bench` 的第一个位置参数可以是内置 ID、以 .json 结尾的文件路径或 `-`（stdin 单个配置）。缺省为 studio。重复 `--set /json/pointer=JSON` 只替换已有字段，按参数顺序生效，不修改文件。字符串值保留 JSON 双引号。场景输入上限 2 MiB。模型路径只允许同目录 GLB 文件名，stdin 时相对进程工作目录解析。导出带模型的 JSON 后把 GLB 放在旁边。

```python
import json
import subprocess

def call(*args, scene=None):
    p = subprocess.run(["./xd", *args], text=True, capture_output=True,
                       input=json.dumps(scene) if scene is not None else "")
    reply = json.loads(p.stdout)
    if p.returncode or not reply["ok"]:
        raise RuntimeError(reply["error"])
    return reply["data"]

data = call("inspect", "studio")["scene"]
data["camera"]["yaw"] = -0.25
data["geometry"]["spheres"][0]["material"]["base_color"] = [0.08, 0.3, 0.65]
call("validate", "-", scene=data)
result = call("render", "-", "--out", "artifacts/blue.png", scene=data)
assert result["stats"]["raster"]["opaque_draws"] == 2
```

[完整批量脚本](../scripts/agent-demo.py)可直接运行。它不导入引擎内部模块。新场景先复制[最小示例](../web/scenes/studio.json)，保留字段名并删除不需要的数组成员。

| 数据 | 解释与限制 |
| --- | --- |
| `version`、`id` | v1。ID 用字母、数字、连字符或下划线。未知字段报错。兼容性变更需增加版本并给迁移说明 |
| `camera` | 右手系，Y 向上，位置和距离为米。yaw、pitch 用弧度，垂直视角用度。相机看向 target |
| `geometry` | 球用中心和半径，盒用中心和半尺寸。颜色为线性 sRGB，粗糙度和金属度在 [0,1]。合计最多 4096 个，物理启用时球数 1–256 |
| `lighting` | sun 指向光源，intensity 为相对强度，background 是光栅清屏色。shadow_extent 为以相机目标为中心的阴影相机半宽。参考路径使用程序环境 |
| `render` | forward 或 reference。宽高各 16–4096，总像素 ≤ 4,194,304。曝光 −4 到 +4 EV。samples 为参考上限 1–512，smooth 控制参考美术画面的空间滤波 |
| `channel` | beauty、direct、albedo、normal 两端共用。roughness、depth、coat_normal、coverage、thickness、diffuse_furnace、object_id、depth_meters、motion、reprojection 仅光栅支持。depth 以相机距离归一化，供观察前后关系 |
| `model` | 可空，静态 GLB ≤ 32 MiB。单 BIN、三角形、OPAQUE/MASK/BLEND、UV0、内嵌 PNG/JPEG、金属粗糙度、法线、unlit。支持 repeat、clamp、mirror 与 GLB 采样过滤。拒绝稀疏 accessor、蒙皮和形变，不播放动画。未处理顶点色、自发光和 AO 图。模型没有碰撞代理 |
| `stats.raster` | `triangles` 计实例展开的主视图提交量，不计剔除后的实际可见量。`opaque_draws` 只算主绘制，`draws_last_frame` 包含当帧阴影和显示。`geometry_bytes` 只含网格和实例缓冲 |

## 3. 浏览器接口

页面就绪后可在 DevTools 或 Playwright 中调用。URL 接受 `?scene=camera&channel=normal` 和 `?scene=studio&path=reference`。页面会按需提交，不需要常驻 JavaScript 动画循环。

```js
const engine = window.xd
await engine.load('studio')
const scene = engine.config()
scene.geometry.spheres[0].material.metallic = 0.85
await engine.load(scene)
engine.orbit(0.3, 0.05, -0.2)
engine.display('beauty', -0.4)
const report = await engine.idle()
console.log(report.raster)
engine.launch()
await engine.idle()
```

- `list()` 返回演示 ID。`load(idOrScene, {glb, path, channel})` 可传入自有 GLB 的 Uint8Array。调用时复制外部字节以供重置和设备重建，返回 Promise 后即可复用输入数组。未传二进制时按文件名从页面 scenes 目录读取。语义校验或导入失败会拒绝 Promise 并保留当前场景。
- `config()` 返回当前相机和创作参数的副本，物理几何是起始状态。`stats()` 报告该次加载以来的提交数和物理步数。`reset()` 恢复上一次 load 的场景。`spin(false)` 可停止自动旋转。
- `resize(width,height)`、`orbit(dx,dy,zoom)`、`display(channel,ev,smooth)` 和 `launch()` 调度下一帧。尺寸必须是 16–4096 的整数，合计最多 4,194,304 像素。非法尺寸保留原画面、界面读数与图代次。`idle(timeoutMs)` 等待调度结束，默认 30 s。持续旋转时先停转。该接口不等待 GPU fence，截图使用浏览器合成结果。
- 复杂自动化可直接调用 Rust 的 `SceneFile::parse`、`load_glb`、`Session::new`、`advance`、`render` 和 `stats`。入口见[原生命令实现](../crates/xd-lab/src/cli.rs)和[浏览器绑定](../crates/xd-lab/src/browser.rs)。

## 4. 材质层与逐项实验

`./xd features` 在无 GPU 的主机上返回[材质清单](../web/features.json)。`data.features[]` 的每行给出稳定 ID、功能族、演示、单项对照、出处和范围。`disable` 是可以原样传入 `--set` 的一个参数。IOR 的对照为恢复默认 1.5。`disable_all` 在材质层场景中关闭整套扩展。其他场景优先读 `disable_by_scene` 和 `path_by_scene`。能力清单描述内置场景，若用 `XD_SCENES` 替换目录，要保留对应 ID 和字段。

```sh
./xd features
./xd inspect film
./xd render film --set /finishes/0/film_nm=285 --out artifacts/285.png
./xd render velvet --set '/finishes/0/sheen=[0,0,0]' --out artifacts/no-sheen.png
./xd render wax --set '/finishes/0/diffusion_mm=[5,5,5]' --out artifacts/wax.png --linear artifacts/wax.pfm
./xd render mirror --set /render/finishes=false --out artifacts/no-mirror.png
python3 scripts/check-materials.py
```

[检查脚本](../scripts/check-materials.py)遍历所有清单项，通过公开 CLI 进行逐项对照。图片、线性数据和 `checks.json` 在 `artifacts/material-checks/`。用[基准脚本](../scripts/bench-materials.py)测同机位轨迹，记录见[实测](baselines/materials.md)。

### 保留机位的材质对照

`features.presets[scene]` 给出每组预设的 `id`、`label` 和 `set`。`set` 把已有字段的 JSON Pointer 映射到新数值。CLI 在 `inspect`、`validate`、`render`、`bench` 中按命令行顺序执行 `--preset` 与 `--set`。写错名字、路径不存在或非数值均报错。改过清单要重建原生与 Wasm。预设只改列出的字段，不恢复相机或其他参数。

```sh
./xd inspect patina --preset thin --set /finishes/0/varnish/base_rotation=0
./xd render patina --preset clear --out artifacts/clear.png --linear artifacts/clear.pfm
./xd render patina --set '/render/channel="coat_normal"' --out artifacts/coat-normal.png
./xd render clay --preset lambert --out artifacts/lambert.png
./xd render clay --preset eon --set '/render/channel="diffuse_furnace"' --out artifacts/diffuse.png
```

```js
await window.xd.load('patina')
window.xd.preset('thin')
window.xd.finish(0, { varnish: { thickness_um: 65, rotation: 0.7 } })
window.xd.display('coverage')
await window.xd.idle()
const replay = window.xd.config()
```

浏览器也可直接进[薄漆](http://127.0.0.1:8080/?scene=patina&preset=thin)或 [Lambert](http://127.0.0.1:8080/?scene=clay&preset=lambert)。`window.xd.preset(id)` 经 `Session::preset` 热更新受影响的行。先开启「材质层」。`patina` 的 `bare`、`clear`、`thin`、`blue`、`thick` 控制覆盖和厚度。`clay` 的 `lambert`、`eon` 一次设置三件器物的漫反射粗糙度，保持 IOR 不变。取消勾选「材质层」会一起恢复默认 IOR，适合测整组成本。

### 薄片背光与外部遮挡

[琥珀光屏](http://127.0.0.1:8080/?scene=amber)的 `opaque` 只归零三个透射权重，`even` 将三片恢复到权重 1、厚度 1 mm，`steps` 恢复权重 1 和 0.5、1、2 mm。三组预设均保留消光系数和 IOR。挡板直接改变几何体位置，单独切换，保留相机和材质。功能清单中的 `occluder` 给出盒体下标、移开与遮挡的 Y 坐标（米）。

```sh
./xd render amber --preset opaque --out artifacts/amber-off.png
./xd render amber --preset steps --set /geometry/blocks/0/center/1=0.82 --out artifacts/amber-blocked.png
./xd render amber --set '/render/channel="direct"' --set /finishes/1/thin_transmission/thickness_mm=3 --out artifacts/amber-3.png --linear artifacts/amber-3.pfm
```

```js
await window.xd.load('amber')
window.xd.finish(1, { thin_transmission: { thickness_mm: 3 } })
const replay = window.xd.config()
replay.geometry.blocks[0].center[1] = 0.82
await window.xd.load(replay)
await window.xd.idle()
```

`thin_transmission` 支持嵌套字段合并，RGB 数组整体替换。省略或 null 时关闭。提供对象时三个字段必填。非零权重仅支持非金属、无贴图法线的受光平面 GLB，或具有唯一最短轴的非金属盒的两个宽面。镜面反射层、清漆、闪片、虹彩、经纬、绒光、各向异性与扩散不能和透射同时启用于同一行。光线不会透过物体照亮背景。参见[校验边界与读回](baselines/amber.md)。

### 数据绑定

- `finishes` 默认为空数组，至多 256 行。`render.finishes` 缺省为 true。原有场景无需修改。非空数组只支持 Forward，路径追踪即使关闭开关也会拒绝含扩展的配置。关掉时仍校验输入与绑定。
- 每行的 `name` 必须唯一、非空，最多 128 个字符。匹配 GLB 原始材质名时同时作用于全部同名 primitive。`inspect` 报告 `material_name` 和匹配到的 `finish`。未匹配且没有程序几何引用的行报错。无光照 GLB 不接受材质层。程序球和盒用 `material.finish` 引用数组的零基下标。
- `--set` 操作的是输入 JSON，缺失字段不能直接覆盖。要添加一层可替换完整对象，例如 `./xd validate film --set '/finishes/0={"name":"titanium","coat":1}'`。也可先取 `inspect` 的 `data.scene`，改动默认字段后传回 stdin。模型需在进程工作目录，内置 GLB 可在 `web/scenes/` 下运行 `../../xd render -`。
- 这是 XD 的具名参数绑定，未自动解码 GLB 的清漆、虹彩、绒光、各向异性等 KHR 扩展。带不支持的必需扩展会拒绝加载。现有材质基础纹理照常读取。

| 字段 | 解释 |
| --- | --- |
| `ior` | 底层介质折射率 1–3，默认 1.5，纯金属由基础色决定 |
| `coat`、`coat_roughness` | 顶层清漆权重与粗糙度 0–1。高光计算将粗糙度限制在 0.065 以上 |
| `diffuse_roughness` | 0–1，默认 0 即 Lambert，大于零启用 EON。与镜面粗糙度无关 |
| `varnish` | 缺省或 null 走旧清漆。提供对象后 `coat` 变为面积覆盖率，顶层 IOR 1.5，不允许与平面镜绑定同一行 |
| `varnish.thickness_um`、`absorption_per_mm` | 物理厚度 0–1000 µm，RGB 吸收系数各 0–100 mm⁻¹，默认全零。与 `film_nm` 的相位膜分开 |
| `varnish.texture`、`map_strength` | 可选 GLB `images[]` 零基下标。线性 RGBA，RG 编码切空间 XY，B 和 A 分别乘覆盖率与厚度。强度 0–1，默认 1，归零只移除 B/A 变化 |
| `varnish.normal_scale`、`rotation` | 顶层切空间扰动强度 0–2，旋转 −6.284 到 6.284 rad。默认 1 和 0 |
| `varnish.base_scale`、`base_rotation` | 同范围。调整底层 GLB `normalTexture` 的法线方向及强度，保留原图坐标 |
| `flakes`、`flake_density` | 闪片强度 0–1、单位 UV 的网格数 1–4096 |
| `iridescence`、`film_nm`、`film_ior` | 干涉权重 0–1、膜厚 0–2000 nm、薄膜折射率 1–3。厚度 0 恢复基础反射 |
| `sheen`、`sheen_roughness` | 线性 RGB 绒光色、绒光粗糙度，各分量 0–1 |
| `anisotropy`、`rotation` | 方向强度 0–1、从切线开始的旋转角度，单位弧度 |
| `weave`、`threads` | 平纹强度 0–1、单位 UV 的纱线数 1–4096。和闪片、各向异性一样，GLB 须有 UV0 |
| `subsurface`、`diffusion_mm` | 漫反射参与扩散的比例 0–1、RGB 各 0.001–1000 mm。仅做可见面空间过滤 |
| `thin_transmission.weight` | 背光透射权重 0–1，0 保留不透明着色 |
| `thin_transmission.thickness_mm` | 指定片厚 0–1000 mm。零厚度保留界面，独立于几何尺寸和涂层诊断通道 `thickness` |
| `thin_transmission.extinction_per_mm` | 线性 RGB 消光系数各 0–100 mm⁻¹，每通道分别指数衰减 |
| `mirror` | 水平盒顶镜像权重 0–1。至多一个镜面盒，球或 GLB 绑定会报错 |

`varnish` 无贴图时使用均匀厚度、均匀覆盖和网格法线。球和盒只支持均匀层。引用贴图需要 UV0 与有效内嵌图像。修改顶层贴图参数需要 `texture`，修改底层法线参数需要同名材质的所有图元都有 `normalTexture`。更换 `varnish.texture` 需重新 `load`。浏览器对嵌套 `varnish` 做字段合并，数组整体替换。原生可将 `SceneFile` 序列化为 JSON 值，调用 `xd_lab::apply_preset` 后按常规流程校验并创建会话。

诊断量都可线性读回。`normal` 与 `coat_normal` 分别显示底层和顶层世界法线，编码 `0.5 N + 0.5`，无扰动时返回网格法线。`coverage` 为有效覆盖，`thickness` 为乘遮罩后的毫米厚度，独立于覆盖。`diffuse_furnace` 为漫反射方向反照率乘 `1−metallic`，排除镜面、遮挡、涂层及实际灯光。测量时取物体内部像素，避开背景与混合边缘。

### 浏览器与 Rust

```js
const catalog = await window.xd.features()
await window.xd.load('film')
window.xd.finish(0, { film_nm: 285, film_ior: 1.55 })
await window.xd.idle()
const shot = window.xd.config()
await window.xd.load(shot, { finishes: false })
await window.xd.idle()
```

`finish(index, patch)` 合并一行后调用 Rust 的 `Session::edit_finish`。数值修改只更新对应 GPU 行，保留相机和阴影缓存。更换名称、跨过镜面或散射的零值边界会改变绑定或附件，需要用 `load` 加载新配置。非法数值被拒绝，旧行保持可用。浏览器初始对照可直接用 [film 关闭版](http://127.0.0.1:8080/?scene=film&finishes=off)。导出的 JSON 保存当前配置。

`stats.raster.finish_bytes` 统计材质表，含一行 256 B 的默认记录。`mirror_draws` 是额外的镜像几何绘制次数。`diffusion_passes` 为 0 或 2。`draws_last_frame` 包含主绘制、可选阴影、镜像、扩散、轮廓和显示。关闭全部扩展重建会话后，镜像和扩散计数均应为 0。

## 5. 选择与编辑着色方式

版本 1 的 `render.shading` 是[带标签的联合类型](../crates/xd-scene/src/shading.rs)，省略时为 `{"model":"standard"}`。下表中的参数均须显式提供。最简便的是从现有 Demo 读取一套完整参数。CLI 的 JSON Pointer 要求键已存在，旧场景可先走 `inspect` 补全默认字段。带模型的 stdin 输入要从 GLB 所在目录运行。

| model | 数据契约 | 资源与回退 |
| --- | --- | --- |
| standard | 无额外键 | 原有基础着色和材质表，参考路径仍受模型、通道与图元限制 |
| ggx | 布尔值 `multiple_scattering` 和 `furnace` | [棋局](../web/scenes/alloy.json)只在 beauty 应用单位入射。关掉补偿还保留 GGX 环境积分。换 standard 释放表 |
| illustration | `tone` 为 cel 或 gooch。整数 `bands` 2–8 仅用于 cel。浮点 `ink_width` 0–4 渲染像素、`hatch` 0–1、`hatch_scale` 1–512 周期/模型单位。线性 RGB 数组 `ink`、`cool`、`warm` 每通道 0–1 | [小艇](../web/scenes/ink.json)与[制图](../web/scenes/draft.json)只改 beauty。半径为零停用描边，换 standard 后释放全部插画附件 |

两条新路径只接受 Forward 和空 `finishes` 表，模型选择按场景生效。非法组合返回错误。需要不同附件时通过 `load` 重建。无 WebGPU 时页面标记离线，显示展台静态图。调用 `./xd features` 时，优先使用 `data.disable_by_scene[id]`，缺省再用 `data.disable_all`。行内 `disable` 为单项对照。带 `kind: "shading"` 的条目属于场景级着色，`probe` 为附加诊断。CLI `capabilities` 将其与 `forward.finishes` 分开列出。

```sh
./xd render alloy --set /render/shading/furnace=true --out artifacts/white.png --linear artifacts/white.pfm
./xd render ink --set /render/shading/ink_width=0 --set /render/shading/hatch=0 --out artifacts/flat.png
./xd render draft --set '/render/shading={"model":"standard"}' --out artifacts/standard.png
```

```js
const xd = window.xd
await xd.load('ink')
xd.shading({ tone: 'gooch', ink_width: 1.5, cool: [0.02, 0.03, 0.15] })
const view = await xd.idle()
const replay = xd.config()
await xd.load(replay, { shading: { model: 'standard' } })
await xd.idle()
await xd.load(replay)
```

`shading(patch)` 合并到当前着色参数，调用共享的 Rust `Session::edit_shading`。通过校验后写下一帧 uniform，保留相机与缓存阴影。模型切换和越界值会失败，原值保持可用。`stats.shading` 是当前参数，`stats.raster.ggx_lut_bytes` 为 0 或 38416，`contour_passes` 为 0 或 1，后者计入总绘制数。需要对比 URL 时可用[小艇标准版](http://127.0.0.1:8080/?scene=ink&shading=standard)。测量命令与结果见[验收记录](baselines/shading.md)。

## 动态时间线与材料对照

```sh
./xd render gaze --preset dilated --out artifacts/eye.png
./xd render orbis --set '/optics/media/1/absorption_per_m=[0.34,0.0565,0.00922]' --out artifacts/water.png
./xd render vitrail --set /render/alpha_layers=false --out artifacts/solid.png
./xd render headland --set /render/environment/time_s=17.5 --out artifacts/sea.png
./xd sequence passage --fps 30 --frames 5 --orbit .62 --pan .56 --zoom -1.1 --aovs beauty,reprojection --out artifacts/ink
./xd sequence crossing --tick 168 --fps 60 --frames 36 --ipd-mm 64 --pq-white 203 --aovs beauty,normal,depth_meters,object_id,motion --out artifacts/take
```

`sequence` 只接受 Forward。默认 60 fps、单帧、单眼、beauty。第 i 帧取第 `tick + i × 120/fps` 步，首帧为 0 号，整段不超过第 3600 步。频率可选 30、60、120。相机从第 0 步起按 `--orbit` 的偏航角速度 rad/s、`--pan` 的目标 X 速度 m/s 及 `--zoom` 的距离速度 m/s 运动。环境同样按物理时刻累加秒数。双眼需 0–200 mm 内的正眼距。0 为单眼。目标平面为零视差面。独立轨道按相同输入回放。

目录下 `take.json` 记录源配置、每条轨道和逐帧相机、时间步、历史与运动。按 `stem` 取 PNG 预览及对应 PFM。例如 `L-beauty-00000.pfm`，单眼用 C。指定 `--pq-white` 时以该值作为线性 1 对应的 cd/m²，限 0–10000。大于 0 时为合成图多写一张 `-pq.png`。注意 36 帧、双眼、五层、960 × 600 仅 PFM 就需要约 2.32 GiB。精确比较用线性层。

| 通道 | PFM 的含义 |
| --- | --- |
| `object_id` | 完整覆盖区为低 8 位、高位、1。单一实例可按 R + 256G 还原。背景为 0。四采样混合边界不得当作唯一 ID |
| `motion` | R/G 为当前像素相对上一次实际提交的位移，右、下为正，单位为像素。首帧与无历史的槽为零。B 表示覆盖。单张 `render --tick N` 在运动通道以 N−1 步为前帧 |
| `depth_meters` | 视轴深度，米，三通道相同，上限 65000。背景不参与距离比较 |
| `reprojection` | R 可用历史权重和，G 完整覆盖标志，B 当前覆盖率。需要插画模式及正的 `render.stroke_history`，最大 0.9。历史最多支持 2048 个实例，含 GLB 各图元变换、角色、布料、碎片及休眠粒子槽 |

`stats.raster` 还报告 `alpha_primitives`、`blended_draws`、`environment_draws`、`history_bytes`、`history_valid` 和 `u32_batches`。材质字段见[人物](baselines/gaze.md)、[介质](features/nested_dielectric/design.md)及[镂空](features/alpha_layers/design.md)。`stats.motion` 含最后完整步的姿态与事件。时间定位适用于物理场景，`time` 和 `waterHeight` 需要当前配置启用相应环境。

```js
await window.xd.load('headland')
window.xd.time(17.5)
await window.xd.idle()
console.log(window.xd.waterHeight(0, 0))
await window.xd.load('crossing')
window.xd.seek(196)
console.log((await window.xd.idle()).motion)
```

[双眼回放](http://127.0.0.1:8080/review.html)使用独立的 `window.review`。选择包含清单和所有 PNG 的目录，或直接播放内置影片。加载后用 `stop()` 暂停、`await window.review.seek(42)` 定位零起始帧、`state()` 读当前帧与播放状态。帧目录以清单的频率为准。浏览器视频以 30 fps 近似定位。见[输出设计](features/shot_sequence/design.md)及[设备实测](baselines/imaging.md)。

## 管线、局部灯与重建

[星仪长廊](http://127.0.0.1:8080/?scene=arcade)默认有 64 盏灯，开启两盏聚光灯投影。展开“管线与设备”选择灯具、光强、阴影、灯表和提交策略，切到“灯表”看覆盖，再将每格容量调为 1。红色表示该区域回退全灯。切回合成图检查是否丢光。重置恢复原始场景与机位。光强滑杆只更新单灯的强度字段。更改管线、灯具几何或投影设置会重新加载配置，动态场景从初态开始。单独重建设备会保留当前模拟。

```sh
./xd inspect arcade
./xd render arcade --set '/render/pipeline/lights="all"' --linear artifacts/all.pfm --out artifacts/all.png
./xd render arcade --audit on --set '/render/pipeline/lights="clustered"' --linear artifacts/cluster.pfm --out artifacts/cluster.png
./xd render arcade --audit on --set /render/pipeline/capacity=1 --set '/render/channel="light_count"' --out artifacts/overflow.png
./xd render arcade --set /lighting/local/0/candela=0 --out artifacts/key-off.png
./xd render arcade --set /render/pipeline/local_shadows=false --out artifacts/shadow-off.png
./xd render wax --set '/render/pipeline/schedule="graph"' --set '/render/pipeline/store="retain"' --out artifacts/graph.png
./xd render sweep --set '/render/pipeline/submission="indirect"' --set /render/pipeline/indirect_capacity=34 --out artifacts/direct.png
./xd recover crossing --tick 196
./xd bench arcade --timestamps on --mode orbit --frames 1800 --warmup 300
```

`render.pipeline` 由 [Rust 配置](../crates/xd-scene/src/pipeline.rs)定义。CLI 在应用覆盖项之前补齐本对象和 `lighting.local`，老场景可直接用同一命令。参考路径只接受默认策略和空灯组。表中首选值为缺省。

| 字段 | 可选值和含义 |
| --- | --- |
| `schedule` | `fixed` 按固定顺序编码，`graph` 由生产者依赖排序 |
| `store` | `discard` 丢弃无后续读取的多采样源和深度，`retain` 全部保存 |
| `submission` | `direct` 直接实例绘制，`indirect` 计算实例表与间接参数。容量不足、含混合排序或设备不支持时整场回退，查看 `direct_fallback` |
| `indirect_capacity`、`hide_instances` | 65536，允许 0–65536。隐藏开关默认关闭，开启后所有批次提交零实例 |
| `lights` | `all` 穷举，`tiled` 按屏幕瓦片，`clustered` 按瓦片和眼空间深度分簇 |
| `tile`、`slices`、`cluster_far_m` | 16 px（8、16、32），12 层（1–32），100 m（1–10000）。远处归入最后一层 |
| `capacity` | 每格 32 盏（1–128）。含计数头的列表上限 64 MiB，超过则拒绝。单格溢出时该格改用全灯 |
| `local_shadows`、`cache_shadows` | 默认均开。分别控制局部投影和方向光、局部投影的跨帧复用 |
| `ambient_scale` | 默认 1，0–10。缩放程序环境填光，0 关闭。局部灯、分区与填光调整只接受无扩展层、无户外环境的 standard Forward |

`lighting.local` 按数组顺序求和，最多 1024 盏。每灯必填唯一 `id`（1–64 字节）、`position`（米，世界坐标）、`color`（线性 RGB 各 0–1）、`candela`（0–1000000）、`range_m`（0.1–10000）。可选 `spot` 含向外的非零 `direction`、内外半角 `inner_deg`、`outer_deg`，外角 0.5–85°，内角至少小 0.1°且非负。无锥体即点灯。`shadow` 默认关闭，点灯使用六个 512² 深度面，聚光灯一个，全场最多 24 面。主方向灯独立。灯色为乘数，白光可直接做轴向强度对照，彩光没有按光谱光视效率重新归一化。

`local_lux` 为局部直射照度。对无遮挡白色点灯，作用范围前 80% 内、距离大于 0.01 m 时，正入射达到 `candela / 距离²` lx。斜入射乘以未扰动插值法线的余弦，锥体、半径窗和投影会降低照度。彩光取线性 RGB 乘以 0.2126、0.7152、0.0722 后相加，作为相对照度估计。PFM 三通道重复同一标量，最高 65000 lx。显示采用 0.1 到 1000 lx 的对数伪彩，超过范围的高值显示红色，低于 0.1 的值渐变至黑。该通道不包含主方向灯、棚光、漫反射互照或表面反射率。

`light_count` 的线性 PFM 三通道为原候选数、是否溢出、已着色覆盖率。`local_visibility` 仅显示第一盏灯的投影可见性，未投影时为 1。未照明材质与背景输出零，边界是四采样解析值。使用 `--audit on` 仅在 tiled 或 clustered 的离线 render 后读回 GPU 列表。返回 `audit` 中分位数、溢出格、实际列表项 `listed`、CPU 投影球包围矩形要求的 `compared` 项、额外候选 `extra`、漏项 `missing` 及回退覆盖项 `fallback_pairs`。回退的像素误差另用全灯 PFM 核对。

```js
await window.xd.load('arcade')
const scene = window.xd.config()
scene.render.pipeline.lights = 'tiled'
scene.lighting.local[0].candela = 80
await window.xd.load(scene)
await window.xd.idle()
window.xd.intensity('lamp_00', 42.5)
window.xd.display('local_lux')
const before = await window.xd.idle()
console.log(before.pipeline.graph.resources, window.xd.device())
const restored = await window.xd.recover()
console.log(restored.device_generation, restored.pipeline)
```

`window.xd.intensity(id, cd)` 调用 `Session::set_light_intensity`，只写 4 B 并触发下一帧，投影缓存可复用。无效 ID、非有限值及越界值均拒绝，旧值不变。用 `window.xd.config()` 检查或导出结果。原生 CLI 用 `--set /lighting/local/0/candela=42.5` 复现同一输入。

`stats.pipeline` 记录实际策略、编译的绘制与计算管线数量、候选实例、提交实例、附加缓冲字节、当前投影视图数与更新数。全隐藏时保留候选数，`submitted_instances` 和 `raster.triangles` 为零。每次装载或实际改变尺寸都会更新 `pipeline.graph.generation`，同一设备可有多个图代次。图的 `resources` 用有序通道下标记录首末使用，外部导出占用至通道末尾。`discardable_bytes` 是可放弃保存的逻辑量，硬件外存流量未知时为 null。

`device` 区分适配器、请求和启用状态。应再检查 `stats.scene_submitted` 和实际图像。Forward 的 `render` 与 `recover` 可用 `--max-dimension 512` 或 `--max-bindings 4` 复现低预算拒绝。参考路径每组需 2 个绑定槽。原生 `bench` 的 `startup_ms` 分设备创建、会话构造与首帧等待，未包含读文件时间。原生 `bench --timestamps on` 另记主机编码与提交 `host_submit_ms`、轮询等待 `host_wait_ms`。支持时间戳时批量解析主绘制的 GPU 时间，非递增样本排除，`gpu_main_ms` 为 null 表示无有效结果。所有帧完成后才映射查询缓冲。详见[实测与局限](baselines/pipeline.md)。

## HDR 环境照明

[泻湖余晖](http://127.0.0.1:8080/?scene=laguna)的[配置](../web/scenes/laguna.json)内置两份可选实拍光场，另有可解析输入。调用 `./xd capabilities` 查 `data.forward.ibl`，`./xd inspect laguna` 查 `data.hdr_size`。未声明的场景可整体设置 `/render/ibl`。置为 `null` 后使用旧棚灯。启用时只替换环境项，保留场内方向灯和兼容的局部灯。若实拍已包含主光，宜将 `lighting.intensity` 设为 0。

```sh
./xd render laguna --set '/render/ibl/source/file="studio_small_09.hdr"' --out artifacts/softbox.png
./xd render laguna --set '/render/ibl/source={"kind":"constant","rgb":[2,1,0.25]}' --set '/render/channel="irradiance"' --linear artifacts/pi.pfm --out artifacts/pi.png
./xd render laguna --set '/render/ibl/source={"kind":"lobe","direction":[0,0,1],"rgb":[8,4,1],"power":32}' --set /render/ibl/rotation_deg=90 --out artifacts/spot.png
./xd sequence laguna --frames 3 --orbit .3 --aovs beauty,direct,irradiance,ibl_diffuse,ibl_specular --out artifacts/light
./xd recover laguna
```

| `render.ibl` 参数 | 含义 |
| --- | --- |
| `source` | 线性 sRGB 的 `constant` 或 `lobe` 颜色每通道 0–65000。亮斑为正向点积的 1–256 次幂，方向自动归一化。`hdr` 的 `file` 与配置相邻，stdin 相对当前目录。限 ASCII 字母、数字、点、下划线和连字符，含小写 .hdr 后缀共 5–128 字节 |
| `rotation_deg`、`intensity` | ±360° 内绕 +Y 旋转，+90° 将 +Z 转向 +X。倍率 0–16 同时影响背景与环境光。曝光在最终显示阶段生效 |
| `background`、`local_hits` | 分别控制可见全景和静态近场近似。后者默认关，只支持最多 32 个球和轴对齐盒，无 GLB 或物理。仅球遮蔽漫射，球和盒参与一次镜面求交 |
| `diffuse`、`quality` | 漫射选 `cosine` 或 `sh9`。镜面预滤选 `balanced` 或 `high`，改变质量需要重新加载 |

Radiance RGBE 采用 `-Y +X` 的 2:1 经纬图，宽度为 32–2048 的二次幂，最大 16 MiB。默认文件已在线性 sRGB 中，不根据相机或文件头推断绝对亮度。全景中心为 +Z，图像右侧 3/4 处为 +X，上极点为 +Y。仅支持 Standard 或非白炉 GGX Forward，不与天气、扩展材质混用。Standard 的环境项含 GGX 多次散射，直接光算法保持原样。

```js
await xd.load('laguna')
xd.ibl({rotation_deg: 45, intensity: 0.7, diffuse: 'sh9', local_hits: false})
xd.display('ibl_specular')
await xd.idle()
const scene = xd.config()
scene.render.ibl.quality = 'balanced'
await xd.load(scene)
xd.reset() // 恢复最近一次 load 所指定的输入
```

`xd.ibl(patch)` 返回更新后的参数。脚本整场换源或质量使用 `xd.load(scene, {hdr: bytes})`，其中 `bytes` 为非空 Uint8Array，可同时给 `glb`。未给字节时读 `web/scenes/`。本机文件通过页面选择，无需上传，不能直接用作配置名时导出为 `local.hdr`。外部文件即使与内置资源重名也显示为自定义。导出的 JSON 只含引用，命令行复现时须将原文件按引用名放在 JSON 旁。网页控件切图或切换质量保留机位、物理时钟和当前环境分项，关闭或缺图时分项回到合成。脚本 `load` 重新创建整个场景。

`stats.ibl` 返回输入尺寸、预滤层数、采样数、上传量、常驻字节、活动状态和当前参数。没有配置时省略该字段。原生文件缺失或浏览器离线、404 时，普通出图返回 `active=false`、`fallback="studio"` 和原因。序列返回值与 `take.json` 也记录 `ibl`。严格校验、检查资产、要求 IBL 专属通道时缺图会失败。损坏文件、非法路径或参数不被接受。浏览器失败时保留原会话。

`irradiance` 是材质吸收与 `local_hits` 近场遮挡前的辐照度，含环境强度和管线环境倍率。启用探针时包含探针可见性与可选球体接触修正。`ibl_diffuse` 与 `ibl_specular` 是合成前的间接漫射和镜面贡献，后者包含多次散射。三者都剔除全景背景。三项均在显示时曝光和映射。合成中的方向光沿用旧棚灯远距衰减，直接光通道仍提供衰减前的原值。用未曝光的 PFM 对照[定量实测](baselines/ibl.md)。没有校准数据时数值只表示相对线性单位。


极亮光场按 2 的整数次幂缩放后写入 RGBA16Float。直接访问 Rust `Session::linear()` 或 `Forward::linear()` 时，纹理 RGB 乘同一帧的 `linear_scale()` 即为原线性值。`stats.ibl.linear_scale` 返回最近绘制帧的系数，初始为 1。显示、PFM、PQ、设备恢复比较均已还原，调用方无需再乘。直接镜面沿用原有 65000 上限，合成时另为环境项保留范围。环境资源本身仍受 RGBA16Float 精度限制，相对峰值极暗的通道可能下溢。

## 漫反射探针

[向光双室](http://127.0.0.1:8080/?scene=atrium&tick=120)用[轴对齐静态盒体](../web/scenes/atrium.json)烘焙天空和一次漫反弹。`data.forward.ibl.probes` 列出设备侧约束，`./xd docs sky_bake` 和 `./xd docs light_probe` 返回验收方法。[图像与读回](baselines/probes.md)包含两种精度和薄墙试片。

```sh
mkdir -p artifacts
./xd bake atrium > artifacts/atrium-sh.json
./xd bake - --set '/render/ibl/probes/order="sh9"' < web/scenes/atrium.json > artifacts/nine.json
./xd render atrium --tick 120 --out artifacts/door.png
./xd render atrium --tick 120 --set /render/ibl/probes=null --out artifacts/global.png
./xd render atrium --tick 120 --set '/render/ibl/probes/missing_pages=[7,8]' \
  --set '/render/channel="probe_weight"' --out artifacts/pages.png --linear artifacts/pages.pfm
```

`bake` 无需 GPU。`data.nodes` 按 X、Y、Z 排列，Z 最快。`position` 以米为单位，`valid` 表示位置在所有盒体外，`cell_blockers` 的位号对应 `blocks` 的下标。每点的 `sh` 与 `basis` 一一对应，单位世界法线代入各基函数后加权相加，获得尚未乘环境强度和管线环境倍率的线性 RGB 辐照度除以 π。导出所有页，不受 `enabled` 与 `missing_pages` 影响。

| `render.ibl.probes` 字段 | 输入和边界 |
| --- | --- |
| `origin`、`spacing`、`counts` | XYZ 起点各分量 ±1000 m，间距 0.02–100 m，每轴 2–16 点。有效范围向外延半格 |
| `samples`、`order`、`bounce` | 每点主射线数为 128–4096 的二次幂。全场至多 2²¹ 条、2²⁴ 次主射线与盒体测试。`sh9` 为省略时默认，`sh18` 增加四次项。可开启一次静态盒体反弹 |
| `enabled`、`visibility`、`contact` | 启用网格、检查隔墙、近距离球体遮挡。接触修正默认关，开启限四球。关闭网格保留资源，设置整个网格为 `null` 免分配 |
| `missing_pages` | 默认 `[]`。每页是一张 X 切片，从 0 编号，须在范围内且不重复。空权重、越界、关闭时取全局漫射 |

遵循 IBL 的 Forward 约束，需关闭 `local_hits`，不接受 GLB、关节运动和超过 31 个静态盒体。`/launch_velocity` 是普通物理球体的可选初速度向量，模长至多 50 m/s。`stats.sphere_centers` 在设置初速度时报告球心。`stats.ibl.probes` 返回几何有效点数 `valid`、`nodes`、`terms`、`missing_mask`、`page_writes`、`page_bytes` 和 `resident_bytes`。缺页模拟不释放缓冲。`probe_weight` 的 RGB 依次是剩余和被墙剔除的原始权重、全局回退标志。缺少全景时普通合成退回棚灯，探针专属通道与烘焙失败。

```js
await xd.load('atrium')
xd.seek(120)
xd.probes({visibility: true, missing_pages: [7, 8]})
xd.display('probe_weight')
console.log((await xd.idle()).ibl.probes)
xd.probes({missing_pages: [], order: 'sh9'})
xd.display('beauty')
await xd.idle()
```

`xd.launch()` 在有初速度的场景从头回放，`xd.pauseRoll()` 停在最后一个完成的求解步。`xd.probes(patch)` 修改已有网格，返回新参数。即使传回完整网格，开关和缺页也按值检查并即时生效，改变网格位置、密度、采样、反弹、方向精度或 `xd.ibl({rotation_deg: 90})` 会同步重烘焙，保留机位、物理步和通道。换源时用 `xd.load` 或网页选项。页面选项保留上下文，`load` 重建整个会话。直接调用 `Forward::render` 时不能改变原烘焙所用的光场、网格布局或静态盒体。遇到资源失配时会在写页前返回错误，请重建渲染器。
