<script setup lang="ts">
import type { ComponentPublicInstance } from "vue";
import { computed, ref } from "vue";
import { useReaderCore } from "../composables/useReaderCore";
import VirtualPage from "./VirtualPage.vue";
import ZenStatusBar from "./ZenStatusBar.vue";

const {
    pageSrc,
    readMode,
    singlePageFit,
    pageCount,
    loading,
    isTouchDevice,
    zoomStyle,
    isDoubleSpreadActive,
    spreadLeftPageIndex,
    currentPageName,
    scrollContainer,
    snapAlign,
    currentIndex,
    getImageUrl,
    onImageLoaded,
    onImageError,
    handleScroll,
    // HUD 呼吸系统与翻页
    prevPage,
    nextPage,
    showHud,
    hideHud,
    isHudVisible,
} = useReaderCore();

function bindScrollContainer(el: Element | ComponentPublicInstance | null) {
    scrollContainer.value = el as HTMLElement | null;
}

/**
 * 手势配置常量 - 集中管理便于调优
 */
const GESTURE_CONFIG = {
    // 滑动翻页参数
    swipeThreshold: 80,      // 滑动距离阈值 (px)
    swipeMaxTime: 400,       // 最大滑动时间 (ms)
    swipeCooldown: 300,      // 翻页冷却时间 (ms)
    angleThreshold: 50,      // 水平角度阈值 (度)

    // 长按参数
    longPressDelay: 500,     // 长按触发延迟 (ms)
    longPressCooldown: 800,  // 长按冷却时间 (ms)
    longPressMoveTolerance: 10, // 长按移动容差 (px)

    // 缩放参数
    minScale: 1,             // 最小缩放比例
    maxScale: 4,             // 最大缩放比例
    snapBackThreshold: 1.15, // 自动回弹阈值
    pinchEndDelay: 100,      // 双指抬起后延迟 (ms)
} as const;

/**
 * 手势状态 - 集中管理所有触摸相关状态
 */
const imageScale = ref(1);

const gestureState = {
    // 缩放基础值
    baseScale: 1,
    // 触控坐标
    touchStartX: 0,
    touchStartY: 0,
    touchStartTime: 0,
    initialPinchDistance: 0,
    // 计时器与锁
    longPressTimer: null as ReturnType<typeof setTimeout> | null,
    isLongPressTriggered: false,
    isPinching: false,
    // 冷却时间戳
    lastSwipeTime: 0,
    lastLongPressTime: 0,
};

/** 触摸开始处理 */
const onTouchStart = (e: TouchEvent) => {
    const { longPressDelay, longPressCooldown } = GESTURE_CONFIG;

    if (e.touches.length === 1) {
        // 单指触摸：准备长按或滑动
        gestureState.touchStartX = e.touches[0].screenX;
        gestureState.touchStartY = e.touches[0].screenY;
        gestureState.touchStartTime = Date.now();
        gestureState.isLongPressTriggered = false;
        gestureState.isPinching = false;

        // 开启长按定时器
        gestureState.longPressTimer = setTimeout(() => {
            const now = Date.now();
            // 冷却检查
            if (now - gestureState.lastLongPressTime < longPressCooldown) {
                return;
            }

            // 长按只负责显示 HUD，不会关闭已显示的 HUD
            if (!isHudVisible.value) {
                gestureState.isLongPressTriggered = true;
                showHud();
                if (navigator.vibrate) navigator.vibrate(50);
                gestureState.lastLongPressTime = now;
            }
        }, longPressDelay);
    } else if (e.touches.length === 2) {
        // 双指触摸：进入缩放模式
        gestureState.isPinching = true;
        if (gestureState.longPressTimer) {
            clearTimeout(gestureState.longPressTimer);
        }

        // 计算两根手指的初始距离
        const dx = e.touches[0].screenX - e.touches[1].screenX;
        const dy = e.touches[0].screenY - e.touches[1].screenY;
        gestureState.initialPinchDistance = Math.hypot(dx, dy);
    }
};

/** 触摸移动处理 */
const onTouchMove = (e: TouchEvent) => {
    const { longPressMoveTolerance, minScale, maxScale } = GESTURE_CONFIG;

    if (e.touches.length === 1) {
        // 单指移动：超过容差则取消长按
        const dx = e.touches[0].screenX - gestureState.touchStartX;
        const dy = e.touches[0].screenY - gestureState.touchStartY;
        if (Math.abs(dx) > longPressMoveTolerance || Math.abs(dy) > longPressMoveTolerance) {
            if (gestureState.longPressTimer) {
                clearTimeout(gestureState.longPressTimer);
            }
        }
    } else if (e.touches.length === 2 && gestureState.isPinching && gestureState.initialPinchDistance > 0) {
        // 双指移动：计算缩放比例
        const dx = e.touches[0].screenX - e.touches[1].screenX;
        const dy = e.touches[0].screenY - e.touches[1].screenY;
        const currentDistance = Math.hypot(dx, dy);

        const newScale = gestureState.baseScale * (currentDistance / gestureState.initialPinchDistance);
        imageScale.value = Math.max(minScale, Math.min(newScale, maxScale));
    }
};

/** 触摸结束处理 */
const onTouchEnd = (e: TouchEvent) => {
    const { swipeThreshold, swipeMaxTime, swipeCooldown, angleThreshold, snapBackThreshold, pinchEndDelay } = GESTURE_CONFIG;

    if (gestureState.longPressTimer) {
        clearTimeout(gestureState.longPressTimer);
    }

    if (e.touches.length === 0 && e.changedTouches.length === 1) {
        // 单指抬起：判定是否需要滑动翻页
        if (!gestureState.isLongPressTriggered && !gestureState.isPinching && imageScale.value === 1) {
            const deltaX = e.changedTouches[0].screenX - gestureState.touchStartX;
            const deltaY = e.changedTouches[0].screenY - gestureState.touchStartY;
            const deltaTime = Date.now() - gestureState.touchStartTime;
            const now = Date.now();

            // 增强型滑动判定（四重保险防误触）
            const checks = {
                cooldown: now - gestureState.lastSwipeTime >= swipeCooldown,
                distance: Math.abs(deltaX) >= swipeThreshold,
                speed: deltaTime <= swipeMaxTime,
                angle: Math.abs(Math.atan2(deltaY, deltaX) * 180 / Math.PI) <= angleThreshold,
            };

            if (checks.cooldown && checks.distance && checks.speed && checks.angle) {
                gestureState.lastSwipeTime = now;
                if (deltaX < 0) {
                    nextPage();
                } else {
                    prevPage();
                }
                hideHud();
            }
        }
    } else if (e.touches.length < 2) {
        // 双指抬起（结束缩放）
        gestureState.baseScale = imageScale.value;

        // 缩放比例过小时自动回弹
        if (gestureState.baseScale < snapBackThreshold) {
            gestureState.baseScale = 1;
            imageScale.value = 1;
        }

        // 延迟解除 pinching 状态，防止误触
        setTimeout(() => {
            gestureState.isPinching = false;
        }, pinchEndDelay);
    }
};

/** 桌面端鼠标点击支持 */
const handleTapZone = (e: MouseEvent) => {
    if (!pageSrc.value) return;

    const ratio = e.clientX / window.innerWidth;

    if (ratio < 0.3) {
        prevPage();
        hideHud();
    } else if (ratio > 0.7) {
        nextPage();
        hideHud();
    } else {
        isHudVisible.value ? hideHud() : showHud();
    }
};

/** 滚动时隐藏 HUD */
const handleScrollWithHide = () => {
    hideHud();
    handleScroll();
};

/** 缩放样式计算 */
const pinchZoomStyle = computed(() => ({
    transform: `scale(${imageScale.value})`,
}));
</script>

<template>
    <!-- 最外层容器：绑定三合一高级手势引擎 -->
    <!-- 🌟 CSS 触控守卫：单/双页禁止原生手势，长卷仅允许上下滚动 -->
    <div class="relative h-screen w-screen overflow-hidden bg-black"
        :class="readMode === 'scroll' ? 'touch-pan-y' : 'touch-none'" @click="handleTapZone" @touchstart="onTouchStart"
        @touchmove="onTouchMove" @touchend="onTouchEnd">
        <!-- 🌟 禅意状态栏：mix-blend-difference 自动反色 -->
        <ZenStatusBar />

        <div v-if="readMode === 'single'" class="custom-scrollbar absolute inset-0 z-0"
            :class="singlePageFit === 'width' ? 'overflow-y-auto overflow-x-hidden' : 'overflow-hidden'">
            <div v-if="!pageSrc"
                class="mx-auto flex min-h-full w-full max-w-3xl flex-col items-center justify-center gap-6 px-10 py-14 text-center">
                <p class="text-xs uppercase tracking-[0.35em] text-neutral-500">Yuhaku Reader</p>
                <h1 class="text-3xl tracking-[0.2em] text-neutral-200 md:text-5xl">余白</h1>
                <p class="max-w-xl text-sm leading-7 text-neutral-500 md:text-base">
                    <template v-if="isTouchDevice">
                        长按呼出菜单，左右滑动翻页，双指缩放细节。
                    </template>
                    <template v-else>
                        按 O 打开归档。右键呼出控制台，M 切换单页与长卷，F 切换单页适配方式。
                    </template>
                </p>
            </div>

            <!-- 🌟 物理级翻页动画：Transition 包裹内容区域 -->
            <Transition mode="out-in" leave-active-class="manga-page-transition"
                leave-to-class="opacity-0 -translate-x-8" enter-active-class="manga-page-transition"
                enter-from-class="opacity-0 translate-x-8" enter-to-class="opacity-100 translate-x-0">
                <div v-if="pageSrc" :key="currentIndex" class="relative flex w-full justify-center"
                    :class="singlePageFit === 'width' ? 'items-start' : 'h-full items-center px-6 py-10'"
                    :style="zoomStyle">
                    <!-- Loading 指示器 -->
                    <transition enter-active-class="transition-opacity duration-300 ease-out"
                        leave-active-class="transition-opacity duration-500 ease-in" enter-from-class="opacity-0"
                        enter-to-class="opacity-100" leave-from-class="opacity-100" leave-to-class="opacity-0">
                        <div v-show="loading"
                            class="absolute inset-0 z-20 flex flex-col items-center justify-center gap-4">
                            <div
                                class="h-10 w-10 animate-spin rounded-full border-[3px] border-neutral-800 border-t-neutral-400">
                            </div>
                            <span class="font-serif text-xs tracking-[0.3em] text-neutral-600">墨迹凝结中</span>
                        </div>
                    </transition>

                    <!-- 双页展开模式 -->
                    <div v-if="isDoubleSpreadActive"
                        class="flex h-full w-full items-center justify-center overflow-hidden px-6 py-10">
                        <div class="flex h-full w-full items-center justify-center transition-transform duration-100 ease-out"
                            :style="pinchZoomStyle">
                            <div class="flex h-full w-1/2 items-center justify-end">
                                <img v-if="spreadLeftPageIndex !== null" :src="getImageUrl(spreadLeftPageIndex)"
                                    :alt="`Page ${spreadLeftPageIndex + 1}`"
                                    class="block max-h-screen max-w-full object-contain object-right" />
                            </div>
                            <div class="flex h-full w-1/2 items-center justify-start">
                                <img v-show="!loading" :src="pageSrc" :alt="currentPageName || 'Manga Page'"
                                    class="z-10 block max-h-screen max-w-full object-contain object-left shadow-[-5px_0_15px_rgba(0,0,0,0.5)]"
                                    @load="onImageLoaded" @error="onImageError" />
                            </div>
                        </div>
                    </div>

                    <!-- 单页模式 -->
                    <img v-show="!loading" v-else :src="pageSrc" :alt="currentPageName || 'Manga Page'" :class="singlePageFit === 'contain'
                        ? 'block max-h-full max-w-full object-contain drop-shadow-[0_0_15px_rgba(0,0,0,0.8)] transition-transform duration-100 ease-out'
                        : 'block h-auto w-full object-cover transition-transform duration-100 ease-out'"
                        :style="pinchZoomStyle" @load="onImageLoaded" @error="onImageError" />
                </div>
            </Transition>
        </div>

        <div v-else :ref="bindScrollContainer"
            class="custom-scrollbar absolute inset-0 z-0 snap-y snap-proximity overflow-x-hidden overflow-y-auto scroll-smooth"
            @scroll.passive="handleScrollWithHide">
            <div class="mx-auto flex w-full max-w-6xl flex-col items-center gap-0 px-0 py-0">
                <VirtualPage v-for="page in pageCount" :key="page" :page-index="page - 1" :src="getImageUrl(page - 1)"
                    :alt="`Page ${page}`" :snap-class="snapAlign === 'start' ? 'snap-start' : 'snap-center'" />
            </div>
        </div>

        <div v-if="loading && readMode === 'single'"
            class="pointer-events-none absolute inset-x-0 bottom-6 text-center text-xs tracking-[0.35em] text-neutral-500">
            页面渲染中
        </div>
    </div>
</template>

<style scoped>
.custom-scrollbar {
    scrollbar-width: none;
    -ms-overflow-style: none;
}

.custom-scrollbar::-webkit-scrollbar {
    display: none;
}

/* 🌟 CSS 触控守卫 */
.touch-none {
    touch-action: none;
}

.touch-pan-y {
    touch-action: pan-y;
}
</style>
