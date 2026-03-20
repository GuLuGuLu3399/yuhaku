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
    toggleHud,
    hideHud,
} = useReaderCore();

function bindScrollContainer(el: Element | ComponentPublicInstance | null) {
    scrollContainer.value = el as HTMLElement | null;
}

// 🌟 三合一高级手势引擎：长按唤出菜单 + 纯滑动翻页 + 双指缩放
// 核心状态
const imageScale = ref(1);
let baseScale = 1;

// 触控坐标记录
let touchStartX = 0;
let touchStartY = 0;
let initialPinchDistance = 0;

// 计时器与锁
let longPressTimer: ReturnType<typeof setTimeout> | null = null;
let isLongPressTriggered = false;
let isPinching = false;

// 🌟 1. 按下的瞬间 (Touch Start)
const onTouchStart = (e: TouchEvent) => {
    if (e.touches.length === 1) {
        // 💥 单指触摸：准备长按或滑动
        touchStartX = e.touches[0].screenX;
        touchStartY = e.touches[0].screenY;
        isLongPressTriggered = false;
        isPinching = false;

        // 开启长按定时器（500毫秒）
        longPressTimer = setTimeout(() => {
            isLongPressTriggered = true;
            toggleHud(); // 500ms 没动，呼出/隐藏菜单
            // 💡 震动反馈
            if (navigator.vibrate) navigator.vibrate(50);
        }, 500);
    } else if (e.touches.length === 2) {
        // 💥 双指触摸：进入缩放模式！
        isPinching = true;
        if (longPressTimer) clearTimeout(longPressTimer); // 打断长按

        // 计算两根手指的初始直线距离 (勾股定理)
        const dx = e.touches[0].screenX - e.touches[1].screenX;
        const dy = e.touches[0].screenY - e.touches[1].screenY;
        initialPinchDistance = Math.hypot(dx, dy);
    }
};

// 🌟 2. 移动的瞬间 (Touch Move)
const onTouchMove = (e: TouchEvent) => {
    if (e.touches.length === 1) {
        // 单指移动：如果滑动超过 10 像素，立刻取消长按判定
        const dx = e.touches[0].screenX - touchStartX;
        const dy = e.touches[0].screenY - touchStartY;
        if (Math.abs(dx) > 10 || Math.abs(dy) > 10) {
            if (longPressTimer) clearTimeout(longPressTimer);
        }
    } else if (e.touches.length === 2 && isPinching && initialPinchDistance > 0) {
        // 💥 双指移动：计算缩放比例
        const dx = e.touches[0].screenX - e.touches[1].screenX;
        const dy = e.touches[0].screenY - e.touches[1].screenY;
        const currentDistance = Math.hypot(dx, dy);

        // 计算新的缩放值 = 之前的缩放值 * 距离变化率
        let newScale = baseScale * (currentDistance / initialPinchDistance);

        // 限制缩放范围 (最小 1 倍，最大 4 倍)
        imageScale.value = Math.max(1, Math.min(newScale, 4));
    }
};

// 🌟 3. 抬起的瞬间 (Touch End)
const onTouchEnd = (e: TouchEvent) => {
    if (longPressTimer) clearTimeout(longPressTimer); // 抬手立刻清理定时器

    if (e.touches.length === 0 && e.changedTouches.length === 1) {
        // 💥 单指抬起：判定是否需要滑动翻页
        if (!isLongPressTriggered && !isPinching && imageScale.value === 1) {
            const deltaX = e.changedTouches[0].screenX - touchStartX;
            const deltaY = e.changedTouches[0].screenY - touchStartY;

            // 滑动距离超过 50 像素，且横向位移大于纵向位移
            if (Math.abs(deltaX) > 50 && Math.abs(deltaX) > Math.abs(deltaY)) {
                if (deltaX < 0) {
                    nextPage();
                } else {
                    prevPage();
                }
                hideHud(); // 翻页时沉浸
            }
        }
    } else if (e.touches.length < 2) {
        // 💥 双指抬起（结束缩放）
        baseScale = imageScale.value;

        // 如果缩放比例小于 1.15，松手时自动弹回 1 倍大小
        if (baseScale < 1.15) {
            baseScale = 1;
            imageScale.value = 1;
        }

        // 延迟解除 pinching 状态，防止双指刚松开时误触单指滑动
        setTimeout(() => {
            isPinching = false;
        }, 100);
    }
};

// 🌟 桌面端保留鼠标点击支持
const handleTapZone = (e: MouseEvent) => {
    // 如果没有加载漫画，不处理手势
    if (!pageSrc.value) return;

    const screenWidth = window.innerWidth;
    const clickX = e.clientX;
    const ratio = clickX / screenWidth;

    if (ratio < 0.3) {
        prevPage();
        hideHud();
    } else if (ratio > 0.7) {
        nextPage();
        hideHud();
    } else {
        toggleHud();
    }
};

// 🌟 滚动打断：只要用户在长卷里一滑动，HUD 瞬间消失
const handleScrollWithHide = () => {
    hideHud();
    handleScroll();
};

// 🌟 计算缩放样式（响应式）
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
