# 解析场景的渐进参考图

状态 `baseline` · 功能族 `L10` · 场景 `studio`

[技术设计](design.md) · [功能索引](../README.md)

## 目标与边界

渲染开发者要用同一组解析几何观察光栅近似与逐帧采样的差异。该参照仅支持球和盒，不能用它验证 GLB 和材质扩展。

## 验收条件

- AC-3 参考图可用 `--linear` 导出未曝光的 RGB 均值。相同随机序列改变曝光后读数保持不变。

- AC-1 静态展台参考路径到达 128 次采样后停止。仅改曝光和空间滤波后样本数保持 128。
- AC-2 切换相机、几何或视图后重置历史。包含 GLB 的相机场景应拒绝参考路径。

## 演示与对照

[打开 studio](http://127.0.0.1:8080/?scene=studio&path=reference) · [场景配置](../../../web/scenes/studio.json)

在浏览器等展台收敛，再移动镜头看采样重启。下面分别渲染 128 和 8 次采样，检查阴影与高光噪声。

```sh
./xd render studio --set '/render/path="reference"' --out artifacts/reference_tracing-a.png
./xd render studio --set '/render/path="reference"' --set /render/samples=8 --out artifacts/reference_tracing-b.png
```
