import { computed, nextTick, ref, watch } from "vue";
import { createGlobalState, useMediaQuery, watchDebounced } from "@vueuse/core";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open as dialogOpen } from "@tauri-apps/plugin-dialog";
import {
  clampIndex,
  computeNextIndex,
  computePrevIndex,
  normalizeSpreadStart,
} from "./readerPaging";

export type PageDescriptor = {
  index: number;
  fileName: string;
};

type ArchiveIndexResponse = {
  archivePath: string;
  pageCount: number;
  pages: PageDescriptor[];
};

const READER_IMAGE_BASE = "http://yuhaku.localhost/read";

/**
 * 阅读器核心状态 —— createGlobalState 保证全局唯一单例。
 *
 * 无论多少个组件调用 useReaderCore()，返回的都是同一份响应式状态。
 * 这彻底消除了 HMR 热更或未来新增侧边栏/书架时的状态分裂风险。
 * 同时将 useMediaQuery 等生命周期 Hook 安全地收容在工厂函数内。
 */
export const useReaderCore = createGlobalState(() => {
  const appWindow = getCurrentWindow();
  const isTouchDevice = useMediaQuery("(pointer: coarse)");

  // ─── 响应式状态 ───────────────────────────────────────────
  const archivePath = ref("");
  const pages = ref<PageDescriptor[]>([]);
  const currentIndex = ref(0);
  const pageSrc = ref("");
  const loading = ref(false);
  const errorText = ref("");
  const lastReadMs = ref(0);
  const pageLoadStartMs = ref(0);
  const prefetchedPages = ref(new Set<number>());
  const uiVisible = ref(false);
  const readMode = ref<"single" | "scroll">("single");
  const singlePageFit = ref<"contain" | "width">("contain");
  const viewLayout = ref<"single" | "double">("single");
  const snapAlign = ref<"start" | "center">("start");
  const readerRoot = ref<HTMLElement | null>(null);
  const scrollContainer = ref<HTMLElement | null>(null);
  const scale = ref(1);
  const translateX = ref(0);
  const translateY = ref(0);
  const isPanning = ref(false);
  const didPan = ref(false);
  const gestureHintVisible = ref(false);

  // ─── HUD 呼吸系统 ────────────────────────────────────────
  const isHudVisible = ref(true);
  let hudTimeout: ReturnType<typeof setTimeout> | null = null;

  const resetHudTimer = () => {
    if (hudTimeout) clearTimeout(hudTimeout);
    hudTimeout = setTimeout(() => {
      isHudVisible.value = false;
    }, 3000);
  };

  const showHud = () => {
    isHudVisible.value = true;
    resetHudTimer();
  };

  const hideHud = () => {
    if (hudTimeout) clearTimeout(hudTimeout);
    isHudVisible.value = false;
  };

  const toggleHud = () => {
    if (isHudVisible.value) {
      hideHud();
    } else {
      showHud();
    }
  };

  // 翻页时重置 HUD 定时器（可选：保持 HUD 活跃）
  watch(currentIndex, () => {
    if (isHudVisible.value) resetHudTimer();
  });

  // 🌟 阅读进度持久化：强制保存函数
  const forceSaveProgress = async () => {
    if (!archivePath.value || pageCount.value === 0) return;

    try {
      await invoke("save_reading_progress", {
        path: archivePath.value,
        page: currentIndex.value,
        total: pageCount.value,
      });
      console.debug(`[Save] 强制存档: 第 ${currentIndex.value + 1} 页`);
    } catch (e) {
      console.error("强制存档失败", e);
    }
  };

  // 🌟 阅读进度持久化：防抖自动存档
  // 用户停下来看 500ms 后自动存档，最多等待 2 秒
  watchDebounced(
    currentIndex,
    () => {
      forceSaveProgress();
    },
    { debounce: 500, maxWait: 2000 },
  );

  // 🌟 终极防线：切后台/退出的绝对防线
  const handleVisibilityChange = () => {
    // 当用户把 App 切到后台（此时系统随时可能杀掉 App）
    if (document.visibilityState === "hidden") {
      forceSaveProgress();
    }
  };

  // 挂载 visibility 监听器（createGlobalState 保证只挂载一次）
  if (typeof document !== "undefined") {
    document.addEventListener("visibilitychange", handleVisibilityChange);
  }

  // ─── AbortController 预取管线 ─────────────────────────────
  // 跟踪所有进行中的预取请求，翻页时一键全砍，释放连接池并发槽位。
  const activePrefetchControllers = new Map<number, AbortController>();

  // ─── 计算属性 ─────────────────────────────────────────────
  const pageCount = computed(() => pages.value.length);
  const currentPageName = computed(
    () => pages.value[currentIndex.value]?.fileName ?? "",
  );
  const currentPage = computed(() =>
    pageCount.value ? currentIndex.value + 1 : 0,
  );
  const mangaTitle = computed(() => {
    if (!archivePath.value) return "Yuhaku 余白";
    const segments = archivePath.value.split(/[\\/]/);
    return segments[segments.length - 1] || "Yuhaku 余白";
  });
  const displayTitle = computed(() => {
    const filename = archivePath.value.split(/[\\/]/).pop() || mangaTitle.value;
    return filename.replace(/\.(zip|cbz|rar|pdf)$/i, "").replace(/_/g, " ");
  });
  const isDoubleSpreadActive = computed(
    () =>
      readMode.value === "single" &&
      viewLayout.value === "double" &&
      currentIndex.value > 0,
  );
  const spreadLeftPageIndex = computed(() => {
    if (!isDoubleSpreadActive.value) return null;
    const candidate = currentIndex.value + 1;
    return candidate < pageCount.value ? candidate : null;
  });
  const progressWidth = computed(() => {
    if (!pageCount.value) return "0%";
    return `${(currentPage.value / pageCount.value) * 100}%`;
  });
  const zoomStyle = computed(() => {
    if (readMode.value === "scroll") return {};
    return {
      transform: `translate(${translateX.value}px, ${translateY.value}px) scale(${scale.value})`,
      transformOrigin: "center center",
      willChange: "transform",
      transition: isPanning.value ? "none" : "transform 0.1s ease-out",
    };
  });

  // ─── UI 操作 ──────────────────────────────────────────────
  function toggleUi() {
    uiVisible.value = !uiVisible.value;
  }
  function hideUi() {
    uiVisible.value = false;
  }
  function setGestureHintVisible(value: boolean) {
    gestureHintVisible.value = value;
  }
  function resetZoom() {
    scale.value = 1;
    translateX.value = 0;
    translateY.value = 0;
  }
  function toggleFit() {
    singlePageFit.value =
      singlePageFit.value === "contain" ? "width" : "contain";
  }
  function toggleLayout() {
    viewLayout.value = viewLayout.value === "single" ? "double" : "single";
    if (viewLayout.value === "double") {
      singlePageFit.value = "contain";
      if (currentIndex.value > 0) {
        loadPage(normalizeSpreadStart(currentIndex.value, pageCount.value));
      }
    }
  }
  function toggleSnap() {
    snapAlign.value = snapAlign.value === "start" ? "center" : "start";
  }
  function minimizeWindow() {
    void appWindow.minimize();
  }
  function toggleMaximizeWindow() {
    void appWindow.toggleMaximize();
  }
  function closeWindow() {
    void appWindow.close();
  }
  async function toggleFullscreenWindow() {
    const isFullscreen = await appWindow.isFullscreen();
    await appWindow.setFullscreen(!isFullscreen);
  }

  // ─── 核心逻辑 ─────────────────────────────────────────────
  async function materializeContentUri(contentUri: string): Promise<string> {
    return invoke<string>("import_archive_from_uri", { uri: contentUri });
  }

  function assertReaderImageUrl(url: string): string {
    if (!url.startsWith(READER_IMAGE_BASE)) {
      throw new Error(`检测到非白名单图片请求: ${url}`);
    }
    return url;
  }

  function getImageUrl(index: number): string {
    const encodedPath = encodeURIComponent(archivePath.value);
    return assertReaderImageUrl(
      `${READER_IMAGE_BASE}?path=${encodedPath}&page=${index}`,
    );
  }

  /** 终止所有进行中的预取请求，立即释放浏览器连接池并发槽位 */
  function abortAllPrefetches() {
    for (const controller of activePrefetchControllers.values()) {
      controller.abort();
    }
    activePrefetchControllers.clear();
  }

  function resetState() {
    abortAllPrefetches();
    pages.value = [];
    currentIndex.value = 0;
    pageSrc.value = "";
    errorText.value = "";
    lastReadMs.value = 0;
    pageLoadStartMs.value = 0;
    prefetchedPages.value = new Set<number>();
    uiVisible.value = false;
  }

  function scrollToCurrentPage(behavior: ScrollBehavior = "auto") {
    if (!scrollContainer.value) return;
    const currentNode = scrollContainer.value.querySelector<HTMLElement>(
      `[data-page-index="${currentIndex.value}"]`,
    );
    if (!currentNode) return;
    currentNode.scrollIntoView({ block: "center", behavior });
  }

  async function toggleReadMode() {
    readMode.value = readMode.value === "single" ? "scroll" : "single";
    if (readMode.value === "single") {
      abortAllPrefetches();
      loadPage(currentIndex.value);
      return;
    }
    await nextTick();
    scrollToCurrentPage();
  }

  async function chooseArchive() {
    errorText.value = "";
    const selected = await dialogOpen({
      multiple: false,
      directory: false,
      filters: [
        { name: "Comic Files", extensions: ["cbz", "zip", "pdf"] },
        { name: "All Files", extensions: ["*"] },
      ],
    });
    if (!selected || Array.isArray(selected)) return;

    let resolvedPath = selected;
    if (selected.startsWith("content://")) {
      try {
        resolvedPath = await materializeContentUri(selected);
      } catch (err) {
        const detail = String(err).trim();
        errorText.value = detail
          ? `导入 content URI 失败: ${detail}`
          : "导入 content URI 失败，请重试或改用本地文件路径";
        return;
      }
    }

    resetState();
    archivePath.value = resolvedPath;

    const start = performance.now();
    try {
      const indexData = await invoke<ArchiveIndexResponse>(
        "build_archive_index",
        { archivePath: archivePath.value },
      );
      pages.value = indexData.pages;
      lastReadMs.value = Math.round(performance.now() - start);

      if (indexData.pageCount > 0) {
        // 🌟 自动空降：检查是否有历史记录
        try {
          const historyPage = await invoke<number | null>(
            "get_reading_progress",
            {
              path: archivePath.value,
            },
          );
          if (
            historyPage !== null &&
            historyPage > 0 &&
            historyPage < indexData.pageCount
          ) {
            // 存在历史记录，直接空降！
            console.debug(
              `[History] 命中历史记录，空降到第 ${historyPage + 1} 页`,
            );
            loadPage(historyPage);
            return;
          }
        } catch (e) {
          console.debug("[History] 查询历史记录失败，从头开始", e);
        }
        // 新书，从头开始
        loadPage(0);
      }
    } catch (err) {
      errorText.value = String(err);
    }
  }

  function loadPage(index: number) {
    if (!archivePath.value || pageCount.value === 0) return;
    abortAllPrefetches();
    const targetIndex = clampIndex(index, pageCount.value);
    currentIndex.value = targetIndex;
    pageSrc.value = getImageUrl(targetIndex);
    pageLoadStartMs.value = performance.now();
    loading.value = true;
    errorText.value = "";
    resetZoom();
  }

  function jumpToPage(index: number, behavior: ScrollBehavior = "smooth") {
    if (pageCount.value === 0) return;
    const targetIndex = clampIndex(index, pageCount.value);
    if (targetIndex === currentIndex.value && readMode.value === "scroll") {
      scrollToCurrentPage(behavior);
      return;
    }
    if (readMode.value === "single") {
      loadPage(targetIndex);
    } else {
      currentIndex.value = targetIndex;
      nextTick(() => scrollToCurrentPage(behavior));
    }
  }

  function nextPage() {
    jumpToPage(
      computeNextIndex(
        currentIndex.value,
        pageCount.value,
        readMode.value,
        viewLayout.value,
      ),
    );
  }
  function prevPage() {
    jumpToPage(
      computePrevIndex(
        currentIndex.value,
        pageCount.value,
        readMode.value,
        viewLayout.value,
      ),
    );
  }

  /**
   * 带 AbortController 的智能预取。
   *
   * 使用 fetch() 而非 new Image()，三重优势：
   * 1. abort() 立即释放连接池并发槽位（浏览器限制同源 ~6 并发）
   * 2. 结果存入 HTTP 缓存，后续 <img> 渲染走缓存零网络
   * 3. 不触发图片解码（CPU 节约），等真正渲染时才解码
   */
  function prefetchPage(index: number) {
    if (index < 0 || index >= pageCount.value) return;
    if (prefetchedPages.value.has(index)) return;

    // 终止同一页码的旧预取（如有）
    const existing = activePrefetchControllers.get(index);
    if (existing) existing.abort();

    const controller = new AbortController();
    activePrefetchControllers.set(index, controller);

    fetch(getImageUrl(index), { signal: controller.signal })
      .then(() => {
        prefetchedPages.value.add(index);
      })
      .catch((err: Error) => {
        if (err.name !== "AbortError") {
          // 真实网络错误，静默忽略（预取失败不影响阅读）
        }
      })
      .finally(() => {
        activePrefetchControllers.delete(index);
      });
  }

  function prefetchNearbyPages() {
    prefetchPage(currentIndex.value + 1);
    prefetchPage(currentIndex.value - 1);
    if (isDoubleSpreadActive.value) {
      prefetchPage(currentIndex.value + 2);
    }
  }

  function handleScroll() {
    if (
      readMode.value !== "scroll" ||
      !scrollContainer.value ||
      pageCount.value === 0
    ) {
      return;
    }
    const container = scrollContainer.value;
    const viewCenter = container.scrollTop + container.clientHeight / 3;
    const items = container.querySelectorAll<HTMLElement>(".manga-page");
    for (let i = 0; i < items.length; i += 1) {
      const item = items[i];
      const top = item.offsetTop;
      const bottom = top + item.clientHeight;
      if (top <= viewCenter && bottom > viewCenter) {
        if (currentIndex.value !== i) currentIndex.value = i;
        break;
      }
    }
  }

  function onImageLoaded() {
    loading.value = false;
    if (pageLoadStartMs.value > 0) {
      lastReadMs.value = Math.round(performance.now() - pageLoadStartMs.value);
    }
    prefetchNearbyPages();
  }

  async function onImageError() {
    loading.value = false;
    if (
      !archivePath.value ||
      currentIndex.value < 0 ||
      currentIndex.value >= pageCount.value
    ) {
      errorText.value = "页面读取失败，请检查归档路径或页码";
      return;
    }
    try {
      await invoke<string>("probe_archive_page", {
        archivePath: archivePath.value,
        pageIndex: currentIndex.value,
      });
      errorText.value = "页面读取失败，后端探测成功，请刷新重试";
    } catch (err) {
      const detail = String(err).trim();
      errorText.value = detail
        ? `页面读取失败: ${detail}`
        : "页面读取失败，请检查归档路径或页码";
    }
  }

  function handleMainClick() {
    if (didPan.value) {
      didPan.value = false;
      return;
    }
    if (uiVisible.value) {
      hideUi();
      return;
    }
    if (readMode.value === "single") nextPage();
  }

  return {
    archivePath,
    pages,
    currentIndex,
    pageSrc,
    loading,
    errorText,
    uiVisible,
    readMode,
    singlePageFit,
    viewLayout,
    snapAlign,
    readerRoot,
    scrollContainer,
    scale,
    translateX,
    translateY,
    isPanning,
    didPan,
    isTouchDevice,
    gestureHintVisible,
    pageCount,
    currentPageName,
    currentPage,
    displayTitle,
    isDoubleSpreadActive,
    spreadLeftPageIndex,
    progressWidth,
    zoomStyle,
    lastReadMs,
    toggleUi,
    hideUi,
    setGestureHintVisible,
    toggleFit,
    toggleLayout,
    toggleSnap,
    minimizeWindow,
    toggleMaximizeWindow,
    closeWindow,
    toggleFullscreenWindow,
    resetZoom,
    getImageUrl,
    toggleReadMode,
    chooseArchive,
    jumpToPage,
    nextPage,
    prevPage,
    handleScroll,
    onImageLoaded,
    onImageError,
    // HUD 呼吸系统
    isHudVisible,
    showHud,
    hideHud,
    toggleHud,
    handleMainClick,
  };
});
