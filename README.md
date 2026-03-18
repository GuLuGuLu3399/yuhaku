# Yuhaku 余白

一款极简、高性能的跨平台漫画/PDF 阅读器，基于 **Tauri v2 + Vue 3 + Rust** 构建。

桌面端（Windows）与移动端（Android）共享同一套核心渲染引擎，通过条件编译实现平台差异化适配。

## ✨ 特性

- **多格式支持** — CBZ、ZIP（漫画归档）与 PDF
- **双渲染引擎** — ZIP 归档直接解压图片；PDF 通过 Pdfium 原生光栅化
- **零内存拷贝协议** — 自定义 `yuhaku://` URI Scheme，后端直出二进制图片流，绕过 IPC 序列化
- **ETag 缓存** — 基于 `(路径 + 修改时间 + 文件大小 + 页码)` 生成 ETag，304 Not Modified 零开销
- **LRU 多级缓存** — 归档索引缓存 + PDF 光栅化结果缓存，Android/桌面端容量按平台分级
- **Android content:// 流式导入** — JNI 直调 ContentResolver，8KB 固定缓冲区流式拷贝，无论文件多大都不会 OOM
- **音量键翻页** — Android 原生层拦截音量键，注入 CustomEvent 到 WebView
- **Edge-to-Edge** — Android 全面屏沉浸式体验

## 📖 阅读模式

| 模式     | 说明                                           |
| -------- | ---------------------------------------------- |
| 单页模式 | 逐页翻阅，支持 contain / width 两种适配        |
| 双页模式 | 单页模式下的跨页展开，带中线阴影               |
| 长卷模式 | 全文纵向滚动，CSS snap 吸附，支持顶部/中心对齐 |

## ⌨️ 快捷键（桌面端）

| 按键                                        | 功能                    |
| ------------------------------------------- | ----------------------- |
| `O`                                         | 打开归档                |
| `M`                                         | 切换单页 / 长卷         |
| `F`                                         | 切换适应屏幕 / 适应宽度 |
| `D`                                         | 切换单页 / 双页         |
| `S`                                         | 切换吸附顶部 / 吸附中心 |
| `←` / `→` / `Space` / `PageUp` / `PageDown` | 翻页                    |
| `Ctrl + 滚轮`                               | 缩放（1x ~ 4x）         |
| `右键`                                      | 呼出 / 隐藏控制台       |
| `F11`                                       | 真全屏                  |
| `Esc`                                       | 隐藏 UI                 |

## 📱 触控手势（Android）

| 手势     | 功能                   |
| -------- | ---------------------- |
| 左右滑动 | 翻页                   |
| 轻触屏幕 | 呼出菜单               |
| 音量键   | 翻页（长卷模式下滚动） |

## 🏗️ 技术架构

```
┌─────────────────────────────────────────────────────┐
│                    前端 (Vue 3)                      │
│  App.vue → ReaderCanvas.vue + ReaderHUD.vue          │
│  composables: useReaderCore / useReaderInput /       │
│               readerPaging                           │
├──────────────┬──────────────────────────────────────┤
│  Tauri IPC   │  yuhaku:// 协议 (自定义 URI Scheme)   │
│  invoke()    │  → http://yuhaku.localhost/read       │
├──────────────┴──────────────────────────────────────┤
│                 Rust 核心引擎                         │
│  comic/commands  — Tauri Command 层                  │
│  comic/archive   — ZIP 归档扫描 & 路径规范化          │
│  comic/pdf       — Pdfium PDF 光栅化                 │
│  comic/image     — 图片格式识别 & 预处理管道          │
│  comic/android_import — JNI → ContentResolver 流式拷贝│
│  comic/types     — 数据结构 & 缓存 Key 设计           │
│  comic/utils     — 自然排序                           │
├─────────────────────────────────────────────────────┤
│              平台原生层 (Android)                      │
│  MainActivity.kt   — 音量键拦截 → WebView 注入       │
│  ContentUriHelper  — content:// 流式拷贝到缓存目录    │
│  libpdfium.so      — Pdfium 原生渲染库               │
└─────────────────────────────────────────────────────┘
```

## 🛠️ 开发

### 环境要求

- Node.js ≥ 18
- pnpm
- Rust (stable)
- Android SDK & NDK（Android 开发时）
- Tauri CLI v2

### 安装与运行

```bash
# 安装依赖
pnpm install

# 开发模式（桌面端）
pnpm tauri dev

# 开发模式（Android）
pnpm tauri android dev

# 构建（桌面端）
pnpm tauri build

# 构建（Android）
pnpm tauri android build
```

### 测试

```bash
pnpm test          # watch 模式
pnpm test:run      # 单次运行
```

## 📦 核心依赖

| 依赖                                                        | 用途                 |
| ----------------------------------------------------------- | -------------------- |
| [Tauri v2](https://tauri.app/)                              | 跨平台应用框架       |
| [Vue 3](https://vuejs.org/) + [VueUse](https://vueuse.org/) | 响应式 UI & 工具函数 |
| [Tailwind CSS v4](https://tailwindcss.com/)                 | 原子化样式           |
| [pdfium-render](https://crates.io/crates/pdfium-render)     | PDF 渲染引擎         |
| [zip](https://crates.io/crates/zip)                         | ZIP/CBZ 解压         |
| [image](https://crates.io/crates/image)                     | JPEG 编码            |
| [lru](https://crates.io/crates/lru)                         | LRU 内存缓存         |
| [jni-sys](https://crates.io/crates/jni-sys)                 | Android JNI 绑定     |

## 📄 许可

Private — All rights reserved.
