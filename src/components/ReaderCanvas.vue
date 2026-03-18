<script setup lang="ts">
import type { ComponentPublicInstance } from "vue";
import { useReaderCore } from "../composables/useReaderCore";
import VirtualPage from "./VirtualPage.vue";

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
    getImageUrl,
    onImageLoaded,
    onImageError,
    handleScroll,
} = useReaderCore();

function bindScrollContainer(el: Element | ComponentPublicInstance | null) {
    scrollContainer.value = el as HTMLElement | null;
}
</script>

<template>
    <div v-if="readMode === 'single'" class="custom-scrollbar absolute inset-0 z-0"
        :class="singlePageFit === 'width' ? 'overflow-y-auto overflow-x-hidden' : 'overflow-hidden'">
        <div v-if="!pageSrc"
            class="mx-auto flex min-h-full w-full max-w-3xl flex-col items-center justify-center gap-6 px-10 py-14 text-center">
            <p class="text-xs uppercase tracking-[0.35em] text-neutral-500">Yuhaku Reader</p>
            <h1 class="text-3xl tracking-[0.2em] text-neutral-200 md:text-5xl">余白</h1>
            <p class="max-w-xl text-sm leading-7 text-neutral-500 md:text-base">
                <template v-if="isTouchDevice">
                    点按屏幕呼出菜单，左右滑动翻页。
                </template>
                <template v-else>
                    按 O 打开归档。右键呼出控制台，M 切换单页与长卷，F 切换单页适配方式。
                </template>
            </p>
        </div>

        <div v-else class="relative flex w-full justify-center"
            :class="singlePageFit === 'width' ? 'items-start' : 'h-full items-center px-6 py-10'" :style="zoomStyle">
            <transition enter-active-class="transition-opacity duration-300 ease-out"
                leave-active-class="transition-opacity duration-500 ease-in" enter-from-class="opacity-0"
                enter-to-class="opacity-100" leave-from-class="opacity-100" leave-to-class="opacity-0">
                <div v-show="loading" class="absolute inset-0 z-20 flex flex-col items-center justify-center gap-4">
                    <div
                        class="h-10 w-10 animate-spin rounded-full border-[3px] border-neutral-800 border-t-neutral-400">
                    </div>
                    <span class="font-serif text-xs tracking-[0.3em] text-neutral-600">墨迹凝结中</span>
                </div>
            </transition>

            <div v-if="isDoubleSpreadActive"
                class="flex h-full w-full items-center justify-center overflow-hidden px-6 py-10">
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

            <img v-show="!loading" v-else :src="pageSrc" :alt="currentPageName || 'Manga Page'" :class="singlePageFit === 'contain'
                ? 'block max-h-full max-w-full object-contain drop-shadow-[0_0_15px_rgba(0,0,0,0.8)]'
                : 'block h-auto w-full object-cover'
                " @load="onImageLoaded" @error="onImageError" />
        </div>
    </div>

    <div v-else :ref="bindScrollContainer"
        class="custom-scrollbar absolute inset-0 z-0 snap-y snap-proximity overflow-x-hidden overflow-y-auto scroll-smooth"
        @scroll.passive="handleScroll">
        <div class="mx-auto flex w-full max-w-6xl flex-col items-center gap-0 px-0 py-0">
            <VirtualPage v-for="page in pageCount" :key="page" :page-index="page - 1" :src="getImageUrl(page - 1)"
                :alt="`Page ${page}`" :snap-class="snapAlign === 'start' ? 'snap-start' : 'snap-center'" />
        </div>
    </div>

    <div v-if="loading && readMode === 'single'"
        class="pointer-events-none absolute inset-x-0 bottom-6 text-center text-xs tracking-[0.35em] text-neutral-500">
        页面渲染中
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
</style>