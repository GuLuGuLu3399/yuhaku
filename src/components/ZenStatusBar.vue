<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'

const currentTime = ref('')
const batteryLevel = ref<number | null>(null)
const isCharging = ref(false)

let timeInterval: ReturnType<typeof setInterval>

// 🌟 1. 极简时间格式化 (例如: 23:45)
const updateTime = () => {
    const now = new Date()
    currentTime.value = now.toLocaleTimeString([], {
        hour: '2-digit',
        minute: '2-digit',
        hour12: false
    })
}

// 🌟 2. 现代浏览器电池 API 探测
const initBattery = async () => {
    if ('getBattery' in navigator) {
        try {
            // @ts-ignore (TypeScript 默认可能不包含 getBattery 签名)
            const battery = await navigator.getBattery()

            batteryLevel.value = Math.round(battery.level * 100)
            isCharging.value = battery.charging

            // 监听电量和充电状态变化
            battery.addEventListener('levelchange', () => {
                batteryLevel.value = Math.round(battery.level * 100)
            })
            battery.addEventListener('chargingchange', () => {
                isCharging.value = battery.charging
            })
        } catch (e) {
            console.debug('电池 API 无法访问，降级为仅显示时间')
        }
    }
}

onMounted(() => {
    updateTime()
    // 每分钟更新一次时间就够了，极其省电
    timeInterval = setInterval(updateTime, 1000 * 60)
    initBattery()
})

onUnmounted(() => {
    clearInterval(timeInterval)
})
</script>

<template>
    <div class="pointer-events-none fixed right-0 top-0 z-[100] px-4 py-1 mix-blend-difference"
        style="padding-top: max(env(safe-area-inset-top), 8px);">
        <div class="flex items-center gap-2 text-[10px] font-bold tracking-widest text-white/40">
            <span>{{ currentTime }}</span>

            <span v-if="batteryLevel !== null" class="flex items-center gap-1">
                <span class="opacity-30">|</span>
                <span class="text-[9px]">{{ isCharging ? '⚡' : '🔋' }}</span>
                <span>{{ batteryLevel }}%</span>
            </span>
        </div>
    </div>
</template>