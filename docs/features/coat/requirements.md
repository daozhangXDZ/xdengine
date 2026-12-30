# 单层清漆高光

状态 `experiment` · 功能族 `M03` · 场景 `lacquer`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

车漆作者希望在金属闪片上方保留独立的窄反射带。此处约定不提供 `varnish` 的旧材质行为。有色吸收与双法线见[涂层吸收](../coat_absorption/requirements.md)。

## 验收条件

- AC-1 关闭清漆后，车身亮条发生变化，闪片强度与密度保持不变。
- AC-2 清漆粗糙度升高时反光带变宽。恢复参数后原场景无需补充任何新字段。

## 演示与对照

[打开 lacquer](http://127.0.0.1:8080/?scene=lacquer) · [场景配置](../../../web/scenes/lacquer.json)

固定同一机位比较车鼻和轮拱。第三张只调粗糙度，不能把关闭全材质层当作清漆开关。

```sh
./xd render lacquer --out artifacts/coat-a.png --linear artifacts/coat-a.pfm
./xd render lacquer --set '/finishes/0/coat=0' --out artifacts/coat-b.png --linear artifacts/coat-b.pfm
./xd render lacquer --set /finishes/0/coat_roughness=0.42 --out artifacts/coat-wide.png
```
