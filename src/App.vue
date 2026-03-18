<script setup lang="ts">
import ReaderCanvas from "./components/ReaderCanvas.vue";
import ReaderHUD from "./components/ReaderHUD.vue";
import { useReaderCore } from "./composables/useReaderCore";
import { useReaderInput } from "./composables/useReaderInput";

const reader = useReaderCore();
const {
    scale,
    isPanning,
    toggleUi,
    handleMainClick,
} = reader;

const { onPanStart, onPanMove, onPanEnd } = useReaderInput();
</script>

<template>
    <div :ref="reader.readerRoot"
        class="relative h-screen w-screen select-none overflow-hidden bg-black font-serif text-neutral-300"
        :class="{ 'cursor-grab': scale > 1 && !isPanning, 'cursor-grabbing': isPanning }"
        @contextmenu.prevent="toggleUi" @click.left="handleMainClick" @mousedown.left="onPanStart"
        @mousemove="onPanMove" @mouseup="onPanEnd" @mouseleave="onPanEnd">
        <div class="absolute inset-0 bg-[radial-gradient(circle_at_top,rgba(255,255,255,0.03),transparent_36%)]"></div>
        <div data-tauri-drag-region class="fixed left-0 top-0 z-60 hidden h-8 w-full cursor-move md:block" @click.stop>
        </div>

        <ReaderCanvas />
        <ReaderHUD />
    </div>
</template>
