# HDR 环境照明与镜面预滤

状态 `baseline` · 功能族 `L09` · 场景 `laguna` · 任务 `ibl`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

材质作者希望在同机位给金属和粗糙表面更换实拍光场，分辨色偏、反射宽度、曝光和材质吸收。输入为远场线性 RGB 辐亮度，变化随方向和粗糙度。仅验证无扩展涂层的 Forward。局部遮挡、探针视差和动态间接反弹另立实验。

## 验收条件

- AC-1 恒定的彩色环境 L 下，辐照度为 πL。白金属多次散射开启后反射 L，关闭后与独立方向反照率对照。对照 [2, 1, 0.25] 和高亮 [40000, 10000, 1] 的未曝光读回，线性通道相对误差低于 1%。极暗量受半精度下溢限制。
- AC-2 单亮斑随右手 Y 轴旋转。扫描同机位正对与背向、跨立方体面、粗糙度和曝光。与独立半球求积分别报告漫反射与镜面误差，亮斑峰值偏角不超过 3°。旋转一圈后输出复原。
- AC-3 桌面、窄屏及脚本可切换日落和棚拍、旋转、亮度、漫射算法与背景。页面切换有效光场或预滤档位保留当前分项和物理进度。重建设备后复原。缺文件明确回退到程序棚灯，非法路径和损坏输入应被拒绝。旧场景不付出环境预滤开销。

## 演示与对照

[打开泻湖余晖](http://127.0.0.1:8080/?scene=laguna) · [输入](../../../web/scenes/laguna.json) · [实测](../../baselines/ibl.md)

在「环境照明」切换光场。旋转背景后检查金属高光，关闭背景后保持材质照明。选择「程序棚灯」对照，重置回日落。另用 `alloy` 作独立白炉对照。

```sh
./xd inspect laguna
./xd render laguna --out artifacts/sunset.png
./xd render laguna --set '/render/ibl/source/file="studio_small_09.hdr"' --out artifacts/softbox.png
./xd render laguna --set /render/ibl=null --out artifacts/legacy.png
./xd render alloy --set /render/shading/furnace=true --out artifacts/furnace.png
```
