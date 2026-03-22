import { onMounted, onUnmounted } from "vue";
import { useSwipe } from "@vueuse/core";
import { useReaderCore } from "./useReaderCore";

let gestureHintTimer: number | null = null;
let panStartX = 0;
let panStartY = 0;

export function useReaderInput() {
  const {
    readerRoot,
    readMode,
    scrollContainer,
    uiVisible,
    scale,
    isPanning,
    didPan,
    translateX,
    translateY,
    isTouchDevice,
    hideUi,
    chooseArchive,
    toggleReadMode,
    toggleFit,
    toggleLayout,
    toggleSnap,
    toggleFullscreenWindow,
    nextPage,
    prevPage,
    resetZoom,
    setGestureHintVisible,
  } = useReaderCore();

  function handleWheel(e: WheelEvent) {
    if (readMode.value === "scroll" || !e.ctrlKey) return;
    e.preventDefault();
    const delta = e.deltaY > 0 ? -0.15 : 0.15;
    scale.value = Math.max(1, Math.min(scale.value + delta, 4));
    if (scale.value === 1) {
      resetZoom();
    }
  }

  function onPanStart(e: MouseEvent) {
    if (readMode.value === "scroll" || scale.value <= 1) return;
    isPanning.value = true;
    didPan.value = false;
    panStartX = e.clientX - translateX.value;
    panStartY = e.clientY - translateY.value;
  }

  function onPanMove(e: MouseEvent) {
    if (!isPanning.value) return;
    didPan.value = true;
    translateX.value = e.clientX - panStartX;
    translateY.value = e.clientY - panStartY;
  }

  function onPanEnd() {
    isPanning.value = false;
  }

  function handleKeyDown(event: KeyboardEvent) {
    if (event.key === "F11") {
      event.preventDefault();
      void toggleFullscreenWindow();
      return;
    }

    if (event.key === "Escape") {
      hideUi();
      return;
    }

    if (event.key.toLowerCase() === "o") {
      event.preventDefault();
      void chooseArchive();
      return;
    }

    if (event.key.toLowerCase() === "m") {
      event.preventDefault();
      void toggleReadMode();
      return;
    }

    if (event.key.toLowerCase() === "f") {
      event.preventDefault();
      toggleFit();
      return;
    }

    if (event.key.toLowerCase() === "d") {
      event.preventDefault();
      toggleLayout();
      return;
    }

    if (event.key.toLowerCase() === "s") {
      event.preventDefault();
      toggleSnap();
      return;
    }

    if (
      event.key === "ArrowRight" ||
      event.key === "PageDown" ||
      event.key === " "
    ) {
      event.preventDefault();
      nextPage();
      return;
    }

    if (event.key === "ArrowLeft" || event.key === "PageUp") {
      event.preventDefault();
      prevPage();
    }
  }

  function showGestureHintOnce() {
    if (!isTouchDevice.value) {
      return;
    }

    setGestureHintVisible(true);
    if (gestureHintTimer !== null) {
      window.clearTimeout(gestureHintTimer);
    }
    gestureHintTimer = window.setTimeout(() => {
      setGestureHintVisible(false);
      gestureHintTimer = null;
    }, 3000);
  }

  function clearGestureHintTimer() {
    if (gestureHintTimer !== null) {
      window.clearTimeout(gestureHintTimer);
      gestureHintTimer = null;
    }
  }

  // 🌟 useSwipe 阈值与 ReaderCanvas.vue 的手势判定保持一致
  useSwipe(readerRoot, {
    threshold: 80, // 从 40 提高到 80，减少误触
    onSwipeEnd(_event, direction) {
      if (readMode.value !== "single") {
        return;
      }

      if (uiVisible.value) {
        hideUi();
        return;
      }

      if (scale.value > 1 || isPanning.value) {
        return;
      }

      if (direction === "left") {
        nextPage();
      } else if (direction === "right") {
        prevPage();
      }
    },
  });

  // 音量键翻页处理（由 Android 原生层注入 yuhaku-volume 事件）
  function handleVolumeKey(direction: "up" | "down") {
    if (readMode.value === "scroll") {
      if (scrollContainer.value) {
        const scrollAmount = window.innerHeight * 0.8;
        scrollContainer.value.scrollBy({
          top: direction === "down" ? scrollAmount : -scrollAmount,
          behavior: "smooth",
        });
      }
    } else {
      if (direction === "down") {
        nextPage();
      } else {
        prevPage();
      }
    }
  }

  function onVolumeKey(e: Event) {
    handleVolumeKey((e as CustomEvent<"up" | "down">).detail);
  }

  onMounted(() => {
    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("wheel", handleWheel, { passive: false });
    window.addEventListener("yuhaku-volume", onVolumeKey);
    showGestureHintOnce();
  });

  onUnmounted(() => {
    window.removeEventListener("keydown", handleKeyDown);
    window.removeEventListener("wheel", handleWheel);
    window.removeEventListener("yuhaku-volume", onVolumeKey);
    clearGestureHintTimer();
  });

  return {
    onPanStart,
    onPanMove,
    onPanEnd,
  };
}
