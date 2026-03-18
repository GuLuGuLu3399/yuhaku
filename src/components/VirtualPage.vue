<script setup lang="ts">
import { ref, shallowRef, onMounted, onUnmounted, watch } from "vue";

const props = defineProps<{
    pageIndex: number;
    src: string;
    alt: string;
    snapClass: string;
}>();

const containerRef = shallowRef<HTMLElement | null>(null);
const shouldRender = ref(false);
const knownHeight = ref<number | null>(null);
const blobUrl = ref<string | null>(null);
const fetchFailed = ref(false);

let observer: IntersectionObserver | null = null;
let abortController: AbortController | null = null;

/** 终止当前 fetch 并释放 blob URL */
function cleanup() {
    if (abortController) {
        abortController.abort();
        abortController = null;
    }
    if (blobUrl.value) {
        URL.revokeObjectURL(blobUrl.value);
        blobUrl.value = null;
    }
    fetchFailed.value = false;
}

/** 用 fetch + AbortController 获取图片，转为 blob URL 渲染 */
async function fetchImage() {
    cleanup();

    abortController = new AbortController();
    const { signal } = abortController;

    try {
        const response = await fetch(props.src, { signal });

        if (!response.ok) {
            fetchFailed.value = true;
            return;
        }

        const blob = await response.blob();
        // fetch 可能在 blob() 阶段被 abort
        if (signal.aborted) return;

        const url = URL.createObjectURL(blob);
        if (signal.aborted) {
            URL.revokeObjectURL(url);
            return;
        }

        blobUrl.value = url;
        fetchFailed.value = false;
    } catch {
        if (!signal.aborted) {
            fetchFailed.value = true;
        }
    }
}

function onImageLoad(e: Event) {
    const img = e.target as HTMLImageElement;
    knownHeight.value = img.getBoundingClientRect().height;
}

onMounted(() => {
    observer = new IntersectionObserver(
        ([entry]) => {
            if (entry.isIntersecting) {
                if (!shouldRender.value) {
                    shouldRender.value = true;
                    fetchImage();
                }
            } else if (knownHeight.value !== null) {
                shouldRender.value = false;
                cleanup();
            }
        },
        {
            rootMargin: "2500px 0px 2500px 0px",
        },
    );

    if (containerRef.value) {
        observer.observe(containerRef.value);
    }
});

// src 变化时（切换归档）重新拉取
watch(
    () => props.src,
    () => {
        if (shouldRender.value) {
            fetchImage();
        }
    },
);

onUnmounted(() => {
    observer?.disconnect();
    cleanup();
});
</script>

<template>
    <div ref="containerRef" class="manga-page flex w-full items-center justify-center transition-all"
        :class="[snapClass]" :style="{
            minHeight: knownHeight ? `${knownHeight}px` : '60vh',
        }" :data-page-index="pageIndex">
        <img v-if="shouldRender && blobUrl" :src="blobUrl" :alt="alt" class="block h-auto w-full max-w-5xl object-cover"
            @load="onImageLoad" />

        <div v-else-if="knownHeight" class="flex h-full w-full items-center justify-center text-neutral-800">
            <span class="text-xs tracking-widest opacity-20">PAGE {{ pageIndex + 1 }}</span>
        </div>
    </div>
</template>