# 静态 GLB 与材质输入

状态 `baseline` · 功能族 `G01` · 场景 `camera`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

资产作者需要在无 GPU 的机器检查模型和材质，再在 Web 与原生比较同一台相机。只支持项目定义的静态 GLB 子集。

## 验收条件

- AC-1 相机场景可从嵌入数据解出 3 幅图像和 11 个图元。渲染时橙色外壳保持暖色，法线通道能看到镜筒的曲面。
- AC-2 文件长度错误、越界索引、循环节点和超预算资源在上传前拒绝，消息能定位输入。
- AC-3 同一纹理可独立设置夹边、镜像、重复与过滤。单三角形跨越 65536 顶点分界时，中心采样结果一致。

## 演示与对照

[打开 camera](http://127.0.0.1:8080/?scene=camera) · [场景配置](../../../web/scenes/camera.json)

先看合成图，再用法线通道检查方向。如果两图都异常，用 inspect 核对实例数、局部包围盒和贴图索引。

```sh
./xd render camera --out artifacts/glb_import-a.png --linear artifacts/glb_import-a.pfm
./xd render camera --set '/render/channel="normal"' --out artifacts/glb_import-b.png --linear artifacts/glb_import-b.pfm
```
