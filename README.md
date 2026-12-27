# Luma 本地视频播放器

Windows x64 便携版在 dist/Luma。双击 Luma.exe，保留同目录的 libmpv-2.dll。也可以将多个视频拖到窗口，或通过命令行传入本地路径。首版只接受本地视频和字幕文件。

## 播放

按 F3 或点击设置面板中的“调试模式”开关，可在视频左上角查看实时 FPS。默认关闭，全屏时也可显示。读数统计最近一秒提交到界面的视频帧数，约每 180 毫秒刷新，暂停显示 0。开启后约一秒读数稳定。设置面板中的片源帧率来自视频元数据。

底栏显示实际解码方式，点击它或“设置”可选择自动、软解、硬解。自动和手动硬解均请求 mpv 的 auto-copy，手动硬解回退时额外提示。硬解负责视频解码，解码后复制回系统内存，由 libmpv 软件渲染到 Slint 窗口。高分辨率或高帧率下仍可能有较高的 CPU 占用。无有效时间轴的裸流请在打开前选择解码模式。

侧栏可切换音轨与字幕、加载外挂字幕、逐帧前进、保存 PNG、旋转、上下各裁剪 10%、调色和调整同步。倍速按钮循环切换 0.5 至 2 倍。全屏时移动指针唤回控制栏。

| 快捷键 | 操作 |
| --- | --- |
| Ctrl+O 或 Cmd+O | 打开文件 |
| 空格 | 播放或暂停 |
| 左右方向键 | 跳转 5 秒 |
| 上下方向键、M | 音量、静音 |
| F、F11、双击画面 | 切换全屏 |
| Esc | 收起侧栏或退出全屏 |
| L | 播放列表 |
| S、句点 | 截图、前进一帧 |

进度以本地文件路径为键保存在用户数据目录的 history.json，Windows 路径为 %LOCALAPPDATA%\Luma\LumaPlayer\data。播放前 2 秒和最后 3 秒不续播。

## 显示与验证范围

当前窗口是 8 位 SDR 表面。PQ 或 HLG 片源会尝试通过 zscale 和 tonemap 转到 SDR。需要运行库支持对应滤镜，未实现原生 HDR 输出。未做显示器色彩校准、4K 或 8K 性能保证。

在 Windows x64 上实测 D3D11VA 与软件解码切换、暂停定位、软解回退、帧像素与截图，以及窗口和侧栏交互。Linux 和 macOS 尚未实机构建验证。

## 从源码构建

需要 Rust、Cargo、平台编译工具及 libmpv 2.x ABI。运行 cargo build --release --locked。将运行库放在可执行文件旁，或安装到系统动态库搜索目录。Linux 需桌面图形环境及对应的 X11 或 Wayland、OpenGL 开发依赖。macOS 可安装 mpv 后将其 lib 目录加入动态库搜索路径。

- Windows 使用 libmpv-2.dll。当前便携版取自 [Endpne.LibMPV.Windows 0.41.0](https://www.nuget.org/packages/Endpne.LibMPV.Windows/0.41.0) 的 build/x64。
- Linux 使用 libmpv.so.2。
- macOS 使用 libmpv.2.dylib。

安装运行库后可在项目根目录运行 cargo test。执行 python tests/generate.py 创建无音频的 H.264 测试片，设置环境变量 LUMA_H264 指向 target/test.avi，再运行 cargo test -- --include-ignored --nocapture。硬解测试要求本机有可用的 H.264 硬解设备。调试版设置 LUMA_SMOKE_TEST=1 后启动可运行约五秒的窗口测试。

## 组件来源

[Slint](https://github.com/slint-ui/slint) 1.14.1、[mpv](https://github.com/mpv-player/mpv) 和其他 Rust 依赖的版本见 Cargo.lock 及上述运行库信息。运行库独立动态加载，NuGet 包元数据标注 LGPL-2.1-or-later。对外发布前需核对所用构建的全部依赖及许可证。
