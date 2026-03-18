<script setup lang="ts">
import { ref, watch } from "vue";
import { useReaderCore } from "../composables/useReaderCore";

const {
    uiVisible,
    currentIndex,
    readMode,
    isTouchDevice,
    snapAlign,
    viewLayout,
    singlePageFit,
    currentPage,
    pageCount,
    progressWidth,
    currentPageName,
    lastReadMs,
    errorText,
    gestureHintVisible,
    toggleReadMode,
    toggleSnap,
    toggleLayout,
    toggleFit,
    chooseArchive,
    jumpToPage,
    toggleFullscreenWindow,
    minimizeWindow,
    toggleMaximizeWindow,
    closeWindow,
    displayTitle,
} = useReaderCore();

// ─── 滑动条状态（拖拽位置与实际页码解耦） ───────────────
const isDragging = ref(false);
const slideIndex = ref(0);

// 非拖拽时同步滑块位置
watch(currentIndex, (val) => {
    if (!isDragging.value) slideIndex.value = val;
}, { immediate: true });

// 拖拽中：只更新悬浮 UI，不触发底层翻页
function onSliderInput(e: Event) {
    isDragging.value = true;
    slideIndex.value = parseInt((e.target as HTMLInputElement).value, 10);
}

// 松手瞬间：执行真正的跳转
function onSliderChange(e: Event) {
    isDragging.value = false;
    const target = parseInt((e.target as HTMLInputElement).value, 10);
    jumpToPage(target);
}
</script>

<template>
    <!-- ═══ 全局 HUD 叠加层 ═══ -->
    <transition enter-active-class="transition duration-500 ease-out" enter-from-class="opacity-0"
        enter-to-class="opacity-100" leave-active-class="transition duration-700 ease-in" leave-from-class="opacity-100"
        leave-to-class="opacity-0">
        <div v-show="uiVisible" class="pointer-events-none fixed inset-0 z-50">
            <!-- ─── 左上：竖排标题 ─── -->
            <div class="pointer-events-auto absolute left-3 top-3 cursor-default rounded-lg bg-black/30 px-2 py-3 text-xl tracking-[0.3em] text-neutral-300 shadow-lg backdrop-blur-md ring-1 ring-white/5 transition-all duration-500 md:left-10 md:top-10 md:bg-transparent md:px-0 md:py-0 md:shadow-none md:backdrop-blur-none md:ring-0 md:blur-xs md:opacity-40 md:hover:blur-none md:hover:opacity-100"
                style="writing-mode: vertical-rl; text-orientation: upright">
                {{ displayTitle }}
            </div>

            <!-- ─── 桌面端：右侧控制面板 ─── -->
            <div v-if="!isTouchDevice"
                class="pointer-events-auto absolute right-10 top-10 flex flex-col items-end gap-5 text-sm tracking-widest text-neutral-300 transition-all duration-500 blur-xs opacity-30 hover:blur-none hover:opacity-100"
                @click.stop>
                <button type="button"
                    class="rounded-lg px-3 py-1.5 transition-all hover:bg-white/10 hover:text-white active:scale-95 active:bg-white/15"
                    @click="toggleReadMode">
                    {{ readMode === 'single' ? '切换长卷 (M)' : '切换单页 (M)' }}
                </button>

                <button v-if="readMode === 'scroll'" type="button"
                    class="rounded-lg px-3 py-1.5 transition-all hover:bg-white/10 hover:text-white active:scale-95 active:bg-white/15"
                    @click="toggleSnap">
                    {{ snapAlign === 'start' ? '吸附顶部 (S)' : '吸附中心 (S)' }}
                </button>

                <button v-if="readMode === 'single'" type="button"
                    class="rounded-lg px-3 py-1.5 transition-all hover:bg-white/10 hover:text-white active:scale-95 active:bg-white/15"
                    @click="toggleLayout">
                    {{ viewLayout === 'single' ? '双页模式 (D)' : '单页模式 (D)' }}
                </button>

                <button v-if="readMode === 'single'" type="button"
                    class="rounded-lg px-3 py-1.5 transition-all hover:bg-white/10 hover:text-white active:scale-95 active:bg-white/15"
                    @click="toggleFit">
                    {{ singlePageFit === 'contain' ? '适应宽度 (F)' : '适应屏幕 (F)' }}
                </button>

                <button type="button"
                    class="rounded-lg px-3 py-1.5 transition-all hover:bg-white/10 hover:text-white active:scale-95 active:bg-white/15"
                    @click="chooseArchive">
                    打开归档 (O)
                </button>

                <button type="button"
                    class="rounded-lg px-3 py-1.5 transition-all hover:bg-white/10 hover:text-white active:scale-95 active:bg-white/15"
                    @click="toggleFullscreenWindow">
                    真全屏 (F11)
                </button>

                <div class="mt-3 flex gap-4 font-sans font-light">
                    <button type="button"
                        class="flex h-7 w-7 items-center justify-center rounded-md transition-all hover:bg-white/10 hover:text-white active:scale-90"
                        @click="minimizeWindow">—</button>
                    <button type="button"
                        class="flex h-7 w-7 items-center justify-center rounded-md transition-all hover:bg-white/10 hover:text-white active:scale-90"
                        @click="toggleMaximizeWindow">口</button>
                    <button type="button"
                        class="flex h-7 w-7 items-center justify-center rounded-md text-red-400 transition-all hover:bg-red-500/20 hover:text-red-500 active:scale-90"
                        @click="closeWindow">✕</button>
                </div>
            </div>

            <!-- ─── 移动端：底部毛玻璃控制条 + 滑动条 ─── -->
            <div v-if="isTouchDevice"
                class="pointer-events-auto fixed inset-x-0 bottom-0 z-50 flex flex-col items-center justify-end"
                style="padding-bottom: env(safe-area-inset-bottom)">

                <!-- 悬浮页码胶囊（拖拽时浮现） -->
                <transition enter-active-class="transition duration-200 ease-out"
                    enter-from-class="opacity-0 translate-y-2 scale-95"
                    enter-to-class="opacity-100 translate-y-0 scale-100"
                    leave-active-class="transition duration-150 ease-in"
                    leave-from-class="opacity-100 translate-y-0 scale-100"
                    leave-to-class="opacity-0 translate-y-2 scale-95">
                    <div v-if="isDragging"
                        class="mb-3 flex items-center justify-center rounded-full bg-black/70 px-5 py-1.5 text-sm font-bold tracking-widest text-white shadow-lg backdrop-blur-md ring-1 ring-white/20">
                        PAGE {{ slideIndex + 1 }}
                    </div>
                </transition>

                <div
                    class="mx-3 mb-3 flex w-full max-w-md flex-col rounded-3xl bg-black/40 px-5 py-3.5 shadow-2xl backdrop-blur-xl ring-1 ring-white/10">

                    <!-- 上排：模式切换 + 页码 + 打开归档 -->
                    <div class="flex w-full items-center justify-between">
                        <!-- 左：阅读模式切换 -->
                        <button type="button"
                            class="flex h-11 w-11 shrink-0 items-center justify-center rounded-full transition-all active:scale-90 active:bg-white/20"
                            @click="toggleReadMode">
                            <svg v-if="readMode === 'single'" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"
                                fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"
                                stroke-linejoin="round" class="h-5 w-5 text-neutral-300">
                                <path d="M4 6h16M4 12h16M4 18h10" />
                            </svg>
                            <svg v-else xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"
                                stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"
                                class="h-5 w-5 text-neutral-300">
                                <rect x="3" y="3" width="18" height="18" rx="2" />
                                <path d="M3 9h18" />
                            </svg>
                        </button>

                        <!-- 中：页码（拖拽时显示 slideIndex，否则显示实际页码） -->
                        <div class="flex flex-col items-center">
                            <span class="text-[10px] font-medium tracking-[0.25em] text-neutral-500">PAGE</span>
                            <span class="text-lg font-bold tabular-nums tracking-tight text-white">
                                {{ isDragging ? slideIndex + 1 : currentPage }}
                                <span class="text-sm font-normal text-neutral-500">/ {{ pageCount }}</span>
                            </span>
                        </div>

                        <!-- 右：打开归档 -->
                        <button type="button"
                            class="flex h-11 w-11 shrink-0 items-center justify-center rounded-full transition-all active:scale-90 active:bg-white/20"
                            @click="chooseArchive">
                            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"
                                stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"
                                class="h-5 w-5 text-neutral-300">
                                <path
                                    d="M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.93a2 2 0 0 1-1.66-.9l-.82-1.2A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13c0 1.1.9 2 2 2Z" />
                                <line x1="12" y1="10" x2="12" y2="16" />
                                <line x1="9" y1="13" x2="15" y2="13" />
                            </svg>
                        </button>
                    </div>

                    <!-- 下排：滑动条（仅在有页数时显示） -->
                    <div v-if="pageCount > 1" class="mt-2.5 w-full px-1">
                        <input type="range" min="0" :max="pageCount - 1" :value="slideIndex" @input="onSliderInput"
                            @change="onSliderChange"
                            class="h-1 w-full cursor-pointer appearance-none rounded-full bg-white/15 accent-white outline-none" />
                    </div>
                </div>
            </div>

            <!-- ─── 底部：进度条 + 文件信息（桌面端或移动端辅助） ─── -->
            <div :class="[
                'pointer-events-auto absolute bottom-0 left-0 transition-all duration-500',
                isTouchDevice
                    ? 'bottom-20 left-3 w-[calc(100%-1.5rem)]'
                    : 'bottom-10 left-8 w-[min(32rem,45vw)] blur-xs opacity-30 hover:blur-none hover:opacity-80',
            ]">
                <div class="relative h-px w-full bg-neutral-800/60">
                    <div class="absolute left-0 top-0 h-full bg-neutral-300 shadow-[0_0_6px_rgba(255,255,255,0.25)] transition-all duration-300 ease-out"
                        :style="{ width: progressWidth }"></div>
                </div>
                <div class="mt-2.5 flex items-center justify-between text-[11px] tracking-[0.2em] text-neutral-500">
                    <span class="truncate">{{ currentPageName || '等待载入归档' }}</span>
                    <span>{{ lastReadMs }} ms</span>
                </div>
            </div>
        </div>
    </transition>

    <!-- ═══ 错误提示 ═══ -->
    <div v-if="errorText"
        class="absolute left-1/2 top-20 z-20 w-[min(42rem,80vw)] -translate-x-1/2 rounded-xl border border-red-500/20 bg-black/70 px-5 py-3 text-sm text-red-200 shadow-[0_10px_40px_rgba(0,0,0,0.5)] backdrop-blur-md">
        {{ errorText }}
    </div>

    <!-- ═══ 手势提示 ═══ -->
    <transition enter-active-class="transition duration-500 ease-out" enter-from-class="opacity-0 scale-95"
        enter-to-class="opacity-100 scale-100" leave-active-class="transition duration-500 ease-in"
        leave-from-class="opacity-100 scale-100" leave-to-class="opacity-0 scale-95">
        <div v-if="gestureHintVisible"
            class="pointer-events-none absolute inset-0 z-30 flex items-center justify-center px-6">
            <div
                class="rounded-2xl border border-white/15 bg-black/50 px-6 py-4 text-center text-sm tracking-[0.18em] text-neutral-200 shadow-2xl backdrop-blur-md">
                左右滑动翻页 · 轻触屏幕呼出菜单
            </div>
        </div>
    </transition>
</template>