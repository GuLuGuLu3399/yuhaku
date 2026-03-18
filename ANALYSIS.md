# Yuhaku 余白 — 项目深度分析与优化建议

> 基于源码全量审阅，覆盖前端、Rust 核心引擎、Tauri IPC 层与 Android 原生层。

---

## 一、项目总览

Yuhaku 是一个以"零冗余"为设计哲学的漫画/PDF 阅读器，代码量极小但功能密度极高。核心架构清晰：前端仅负责渲染与交互，所有 I/O 密集操作（归档解压、PDF 光栅化、文件导入）全部下沉到 Rust 层，通过自定义 `yuhaku://` 协议直出二进制图片流，绕过了 Tauri IPC 的 JSON 序列化瓶颈。

**代码统计：**
| 层 | 文件数 | 核心逻辑行数（估算） |
|----|--------|---------------------|
| 前端 Vue/TS | 6 | ~600 |
| Rust 核心引擎 | 10 | ~650 |
| Android Kotlin | 2 | ~80 |
| 构建脚本 | 2 | ~50 |
| **合计** | **20** | **~1380** |

在约 1400 行核心代码中实现了：多格式解析、双引擎渲染、自定义协议、ETag 缓存、LRU 多级缓存、Android JNI 流式导入、音量键翻页——这个功能密度是非常优秀的。

---

## 二、架构亮点

### 2.1 自定义 URI Scheme 替代 IPC invoke

```
前端 <img src="http://yuhaku.localhost/read?path=...&page=0">
  → Tauri 拦截 yuhaku:// 协议
  → Rust 直接返回 Response<Vec<u8>>
  → 浏览器原生图片解码
```

这是整个项目最精妙的架构决策。如果用 `invoke("read_page", ...)` ，Tauri 必须将图片二进制做 base64 编码后 JSON 序列化，300KB 的 JPEG 会膨胀到 400KB 的 JSON 字符串，且经过 V8 → IPC → Rust 三次拷贝。URI Scheme 方案让图片走 HTTP 响应路径，零序列化、零拷贝。

### 2.2 ETag + 304 Not Modified

基于 `(canonical_path + modified_unix_nanos + len + page_index)` 生成强 ETag。前端 `<img>` 标签自动携带 `If-None-Match`，命中缓存时 Rust 仅返回 304 空响应体，节省了全部 I/O 和计算。

### 2.3 Android content:// 流式导入

通过裸 JNI（jni-sys）直调 `ContentResolver.openInputStream()` → `FileOutputStream` 流式拷贝，8KB 固定缓冲区。没有使用 jni-rs 的高层封装，避免了额外依赖和 FFI 开销。条件编译 `#[cfg(target_os = "android")]` 保证桌面端零成本。

### 2.4 自然排序

`natural_path_cmp` 实现了完整的自然排序（`page2 < page10`，而非字典序 `page10 < page2`），这对漫画阅读器是刚需。

---

## 三、问题与优化建议

### 🔴 P0 — 必须修复

#### 3.1 PDF 每次请求都重新绑定和加载文档

**文件：** `comic/pdf.rs` — `read_pdf_page_binary()`

```rust
let pdfium = bind_pdfium()?;          // 每次都绑定
let document = pdfium.load_pdf_from_file(path, None)?;  // 每次都从磁盘加载
```

虽然有 LRU 缓存光栅化结果（`PdfCacheState`），但缓存容量在 Android 上仅 3 页。用户连续翻页时，第 4 页就会触发完整的 `bind_pdfium → load_pdf_from_file → render → encode` 链路，耗时可能达数百毫秒。

**建议：** 引入 `PdfDocumentCache`，缓存 `(路径, mtime) → Pdfium 文档句柄`。Pdfium 的 `PdfDocument` 本身是线程安全的（启用了 `thread_safe` feature），可以跨请求复用：

```rust
struct PdfDocumentCache(Mutex<LruCache<ArchiveCacheKey, Arc<PdfDocument>>>);
```

这样翻页时只需 `document.pages().get(idx).render()`，跳过 bind 和 load 两个最重的步骤。

#### 3.2 ZIP 归档每次请求都重新打开

**文件：** `comic/commands.rs` — `read_archive_page_binary_for_identity()`

```rust
let file = File::open(&source.canonical_path)?;
let mut archive = ZipArchive::new(file)?;
```

对于 300MB 的 CBZ 文件，每次翻页都重新打开 ZIP、解析中央目录。虽然 `ZipArchive::new` 只读中央目录不会解压数据，但仍有不必要的文件 I/O 和内存分配。

**建议：** 类似 PDF，缓存 `ZipArchive` 实例。注意 `ZipArchive` 持有 `File` 句柄，需要用 `Mutex` 包裹：

```rust
struct ZipHandle(Mutex<ZipArchive<File>>);
```

#### 3.3 Mutex 锁粒度过大导致潜在卡顿

**文件：** `lib.rs` — `handle_yuhaku_protocol()`

PDF 缓存的读写在同一个 `Mutex<LruCache>` 中完成。如果两个并发请求同时未命中缓存，一个在光栅化（可能 100ms+），另一个会被阻塞在 `lock()` 上。

**建议：** 将 `Mutex` 替换为 `RwLock`，读命中时用 `read()`（允许多个读者并发），仅在写入时用 `write()`。或者更进一步，使用 `dashmap` 替代 `Mutex<LruCache>` 实现无锁并发读。

---

### 🟡 P1 — 强烈建议

#### 3.4 `useReaderCore` 是模块级单例，违反可测试性

**文件：** `composables/useReaderCore.ts`

```typescript
const archivePath = ref("");
const pages = ref<PageDescriptor[]>([]);
// ... 所有状态都在模块顶层定义
```

所有响应式状态定义在模块作用域而非函数内部，这意味着：

- 整个应用只能有一个阅读器实例
- 无法在测试中隔离状态
- 热更新（HMR）时状态不会被重置

**建议：** 将状态移入工厂函数或 `createGlobalState`（VueUse 提供）：

```typescript
export const useReaderCore = createGlobalState(() => {
  const archivePath = ref("");
  // ...
  return { archivePath /* ... */ };
});
```

`createGlobalState` 既保持了单例行为，又让代码结构更清晰，且支持 SSR 场景。

#### 3.5 前端预取策略过于保守

**文件：** `composables/useReaderCore.ts` — `prefetchNearbyPages()`

```typescript
function prefetchNearbyPages() {
  prefetchPage(currentIndex.value + 1);
  prefetchPage(currentIndex.value - 1);
  if (isDoubleSpreadActive.value) {
    prefetchPage(currentIndex.value + 2);
  }
}
```

只预取前后 1 页（双页时 +2），对于快速翻页场景不够。且 `prefetchPage` 使用 `new Image()` 但没有设置 `crossOrigin`，在某些协议下可能被 CORS 阻断。

**建议：**

- 预取窗口扩大到前后 2-3 页
- 长卷模式下预取可视区域下方 3-5 页
- 添加预取取消逻辑（翻页时 `abort` 前一个预取）

#### 3.6 长卷模式下全部页面同时发出请求

**文件：** `components/ReaderCanvas.vue`

```html
<img
  v-for="page in pageCount"
  :src="getImageUrl(page - 1)"
  loading="lazy"
  ...
/>
```

虽然使用了 `loading="lazy"`，但浏览器的懒加载阈值不可控。对于一个 200 页的漫画，切换到长卷模式时可能瞬间发出几十个请求，每个都会在 Rust 端打开 ZIP 并解压。

**建议：**

- 实现虚拟滚动（只渲染可视区域 + 缓冲区的 DOM 节点）
- 或使用 Intersection Observer 手动控制请求发起时机

#### 3.7 `println!` 调试日志残留

**文件：** `comic/pdf.rs`（7 处）、`lib.rs`（1 处）

PDF 模块中有大量 `println!` 探针日志，包含详细的耗时分解。这些在生产环境中会输出到 stdout，在 Android 上会出现在 logcat 中，影响性能和日志清洁度。

**建议：**

- 使用 `log` + `env_logger`（或 `tracing`）替代 `println!`
- 通过 `RUST_LOG=yuhaku=debug` 环境变量控制级别
- release profile 下通过 `#[cfg(debug_assertions)]` 条件编译消除

#### 3.8 未使用的 imports

**文件：** `comic/pdf.rs`

```rust
use once_cell::sync::OnceCell;  // warning: unused
use std::env;                     // warning: unused
use std::path::PathBuf;           // warning: unused (部分平台)
```

编译器已发出 3 个 warning。虽然不影响功能，但应清理以保持 `cargo build` 零警告。

---

### 🟢 P2 — 建议优化

#### 3.9 PNG/WebP 预处理是空操作

**文件：** `comic/image/png.rs`、`webp.rs`、`jpeg.rs`

```rust
pub fn prepare_for_render(bytes: Vec<u8>) -> Vec<u8> {
    bytes  // 什么都没做
}
```

三个处理器的 `prepare_for_render` 都是直接返回原始字节。如果未来不做处理（比如 PNG → JPEG 转码以减小传输量），这个 trait 和三层间接调用就是纯粹的架构开销。

**建议：** 如果短期内不打算实现转码，可以简化为直接 `infer_mime_type` + 透传，删除 `ImageProcessor` trait。如果计划实现转码，建议优先处理 PNG（因为 PNG 解码+JPEG 重编码可以显著减小体积）。

#### 3.10 双页模式仅从第 2 页开始

**文件：** `composables/useReaderCore.ts`

```typescript
const isDoubleSpreadActive = computed(
  () =>
    readMode.value === "single" &&
    viewLayout.value === "double" &&
    currentIndex.value > 0, // ← 第 0 页永远不双页
);
```

封面页不参与双页是漫画阅读器的常见做法（封面通常是单页设计），但这个行为没有文档说明，用户可能困惑为什么第一页总是单页。

**建议：** 在 UI 中添加提示，或提供设置项让用户选择是否从第一页开始双页。

#### 3.11 错误处理中缺少用户友好的分类

**文件：** `lib.rs` — `classify_protocol_error_status()`

错误分类是基于字符串匹配的硬编码：

```rust
if err.contains("缺少") || err.contains("无效") || ...
```

这种方式脆弱且不可维护。如果 Rust 层的任何错误消息措辞变化，前端就会收到错误的 HTTP 状态码。

**建议：** 在 Rust 端定义 `enum ReaderError`，实现 `Into<Response<Vec<u8>>>`，在类型层面绑定状态码：

```rust
enum ReaderError {
    BadRequest(String),    // → 400
    NotFound(String),      // → 404
    Internal(String),      // → 500
    PayloadTooLarge(usize), // → 413
}
```

#### 3.12 缺少阅读进度持久化

当前关闭应用后，下次打开不会恢复到上次阅读的位置。对于长篇漫画，这是明显的体验缺失。

**建议：** 在切换页面时，将 `(archive_path, page_index, timestamp)` 写入本地 JSON 文件或 SQLite。启动时检查并恢复。

#### 3.13 Android 缓存文件无清理机制

`import_from_content_uri` 将文件拷贝到 `app_cache_dir/imports/` 并加了时间戳前缀，但没有清理逻辑。长期使用后，缓存目录会持续膨胀。

**建议：**

- 在应用启动时扫描 `imports/` 目录，删除超过 N 小时的文件
- 或在 `clear_archive_cache` 命令中同时清理导入缓存
- 设置总缓存大小上限（如 500MB），LRU 淘汰

#### 3.14 `is_pdf_source` 函数重复定义

**文件：** `commands.rs` 第 28 行 和 `lib.rs` 第 61 行

完全相同的函数在两个文件中各定义了一次。

**建议：** 移到 `types.rs` 或 `utils.rs` 中统一导出。

#### 3.15 `ContentUriHelper` 和 `MainActivity` 在 Tauri 生成目录中

**文件：** `gen/android/app/src/main/java/...`

Tauri 文档标注 `gen/` 为自动生成目录，`tauri android init` 或版本升级时可能覆盖。自定义的 Kotlin 文件应放在非 gen 目录中（如 `app/src/main/java/` 的独立源集），通过 `build.gradle.kts` 添加源目录。

**建议：** 将 `ContentUriHelper.kt` 和 `MainActivity.kt` 迁移到独立源集，避免被 Tauri 升级意外覆盖。

---

## 四、安全性评估

### 4.1 路径遍历风险

`normalize_archive_path` 使用 `canonicalize()` 消除了 `../` 路径遍历，且 `yuhaku://` 协议的 path 参数经过 URL 编码/解码。但 `allocate_import_path` 命令接受任意 `file_name`，未做路径净化：

```rust
fn allocate_import_path(app: tauri::AppHandle, file_name: String) -> Result<String, String> {
    // file_name 未检查是否包含 ../ 或绝对路径
    Ok(import_dir.join(file_name).to_string_lossy().to_string())
}
```

**建议：** 对 `file_name` 做 `Path::new(&file_name).file_name()` 提取，丢弃任何目录组件。

### 4.2 协议响应缺少安全头

`yuhaku://` 协议响应设置了 `Access-Control-Allow-Origin: *`，虽然是本地协议，但如果未来引入任何远程资源加载，这个通配符会成为安全隐患。

**建议：** 将 `*` 替换为具体的 origin（如 `tauri://localhost`），或直接移除（本地协议不需要 CORS）。

### 4.3 JNI 无异常隔离

`android_import.rs` 的 JNI 调用虽然有 `check_exception`，但 `AttachCurrentThread` 失败或 `FindClass` 返回 null 时，错误会直接以 `String` 传播到前端。恶意构造的 URI 理论上可以触发 Kotlin 侧的异常（如文件路径超长），但这些异常会被 `try-catch` 捕获并转为 null 返回，风险较低。

---

## 五、性能指标建议

基于当前架构，建议添加以下性能基线监控：

| 指标                   | 目标值   | 测量点                       |
| ---------------------- | -------- | ---------------------------- |
| 首页渲染（ZIP）        | < 50ms   | `loadPage` → `onImageLoaded` |
| 首页渲染（PDF）        | < 200ms  | 同上（含光栅化）             |
| 翻页延迟（缓存命中）   | < 16ms   | ETag 304 响应时间            |
| 翻页延迟（缓存未命中） | < 100ms  | 完整解压/光栅化链路          |
| content:// 导入速度    | > 50MB/s | 流式拷贝吞吐量               |
| 内存占用（Android）    | < 80MB   | 阅读中的稳态 RSS             |

前端已有的 `lastReadMs` 是一个好的起点，但它测量的是前端感知延迟（包含网络请求开销），建议在 Rust 端也添加耗时埋点，区分"解析耗时"和"传输耗时"。

---

## 六、架构演进路线图（建议）

```
Phase 1（当前）— 功能完整，可用
  ✅ 多格式支持、双模式阅读、Android 导入、音量键翻页

Phase 2（性能优化）— 流畅体验
  🔲 PDF 文档句柄缓存（消除重复 bind+load）
  🔲 ZIP 归档句柄缓存
  🔲 RwLock / DashMap 替代 Mutex
  🔲 虚拟滚动（长卷模式）
  🔲 扩大预取窗口

Phase 3（体验完善）— 日常用具
  🔲 阅读进度持久化
  🔲 缓存自动清理
  🔲 PNG → JPEG 转码（减小传输量）
  🔲 structured logging 替代 println

Phase 4（功能扩展）— 竞品级
  🔲 书架 / 收藏管理
  🔲 目录书签
  🔲 深色/浅色主题
  🔲 RAR/CBR 支持（需要 unrar 库）
  🔲 iOS 适配（Tauri v2 已支持）
```

---

## 七、总结

Yuhaku 在约 1400 行核心代码中实现了远超体量的功能密度，架构决策（自定义协议、ETag 缓存、JNI 流式导入）均体现了对性能边界的深刻理解。最紧迫的优化点是 PDF/ZIP 句柄缓存（P0），这将把翻页延迟从百毫秒级降到十毫秒级。其次是前端状态管理的规范化（P1）和长卷模式的虚拟滚动（P1）。

代码质量整体很高，Rust 端的错误处理链路完整（虽然分类方式可以更优雅），前端的 composable 拆分合理。唯一需要注意的是 `gen/android` 中的自定义 Kotlin 文件需要迁移，以及 `println!` 日志的清理。
