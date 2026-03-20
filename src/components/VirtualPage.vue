<script setup lang="ts">
import { ref, shallowRef, onMounted, onUnmounted } from "vue";

defineProps<{
    pageIndex: number;
    src: string;
    alt: string;
    snapClass: string;
}>();

const containerRef = shallowRef<HTMLElement | null>(null);
const shouldRender = ref(false);
const knownHeight = ref<number | null>(null);

let observer: IntersectionObserver | null = null;

function onImageLoad(e: Event) {
    const img = e.target as HTMLImageElement;
    knownHeight.value = img.getBoundingClientRect().height;
}

onMounted(() => {
    observer = new IntersectionObserver(
        ([entry]) => {
            if (entry.isIntersecting) {
                shouldRender.value = true;
            } else if (knownHeight.value !== null) {
                shouldRender.value = false;
            }
        },
        {
            rootMargin: "200% 0px 200% 0px",
        },
    );

    if (containerRef.value) {
        observer.observe(containerRef.value);
    }
});

onUnmounted(() => {
    observer?.disconnect();
});
</script>

<template>
    <div ref="containerRef" class="manga-page flex w-full items-center justify-center transition-all"
        :class="[snapClass]" :style="{
            minHeight: knownHeight ? `${knownHeight}px` : '60vh',
        }" :data-page-index="pageIndex">
        <img v-if="shouldRender" :src="src" :alt="alt" class="block h-auto w-full max-w-5xl object-cover"
            @load="onImageLoad" />

        <div v-else-if="knownHeight" class="flex h-full w-full items-center justify-center text-neutral-800">
            <span class="text-xs tracking-widest opacity-20">PAGE {{ pageIndex + 1 }}</span>
        </div>
    </div>
</template>