<script setup lang="ts">
import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { readFile, writeFile } from "@tauri-apps/plugin-fs";

type PageDescriptor = {
  index: number;
  fileName: string;
};

type ArchiveIndexResponse = {
  archivePath: string;
  pageCount: number;
  pages: PageDescriptor[];
};

const archivePath = ref("");
const pages = ref<PageDescriptor[]>([]);
const currentIndex = ref(0);
const pageSrc = ref("");
const loading = ref(false);
const errorText = ref("");
const lastReadMs = ref(0);
const pageLoadStartMs = ref(0);
const prefetchedPages = ref(new Set<number>());

const pageCount = computed(() => pages.value.length);
const currentPageName = computed(() => pages.value[currentIndex.value]?.fileName ?? "");

function inferExtension(pathLike: string): string {
  const lower = pathLike.toLowerCase();
  if (lower.includes(".cbz")) return "cbz";
  if (lower.includes(".zip")) return "zip";
  if (lower.includes(".pdf")) return "pdf";
  return "bin";
}

async function materializeContentUri(contentUri: string): Promise<string> {
  const bytes = await readFile(contentUri);
  const ext = inferExtension(contentUri);
  const fileName = `import_${Date.now()}.${ext}`;
  const targetPath = await invoke<string>("allocate_import_path", { fileName });
  await writeFile(targetPath, bytes);
  return targetPath;
}

function resetState() {
  pages.value = [];
  currentIndex.value = 0;
  pageSrc.value = "";
  errorText.value = "";
  lastReadMs.value = 0;
  pageLoadStartMs.value = 0;
  prefetchedPages.value = new Set<number>();
}

function getImageUrl(index: number): string {
  const encodedPath = encodeURIComponent(archivePath.value);
  return `http://yuhaku.localhost/read?path=${encodedPath}&page=${index}`;
}

async function chooseArchive() {
  errorText.value = "";

  const selected = await open({
    multiple: false,
    directory: false,
    filters: [
      { name: "Comic Files", extensions: ["cbz", "zip", "pdf"] },
      { name: "All Files", extensions: ["*"] },
    ],
  });

  if (!selected || Array.isArray(selected)) {
    return;
  }

  const resolvedPath = selected.startsWith("content://")
    ? await materializeContentUri(selected)
    : selected;

  archivePath.value = resolvedPath;
  resetState();

  const start = performance.now();
  try {
    const indexData = await invoke<ArchiveIndexResponse>("build_archive_index", {
      archivePath: archivePath.value,
    });

    pages.value = indexData.pages;
    lastReadMs.value = Math.round(performance.now() - start);

    if (indexData.pageCount > 0) {
      loadPage(0);
    }
  } catch (err) {
    errorText.value = String(err);
  }
}

function loadPage(index: number) {
  if (!archivePath.value || index < 0 || index >= pages.value.length) {
    return;
  }

  currentIndex.value = index;
  pageSrc.value = getImageUrl(index);
  pageLoadStartMs.value = performance.now();
  loading.value = true;
  errorText.value = "";
}

function prefetchNextPage() {
  const nextIndex = currentIndex.value + 1;
  if (nextIndex >= pageCount.value) {
    return;
  }

  if (prefetchedPages.value.has(nextIndex)) {
    return;
  }

  const img = new Image();
  img.src = getImageUrl(nextIndex);
  prefetchedPages.value.add(nextIndex);
}

function onImageLoaded() {
  loading.value = false;
  if (pageLoadStartMs.value > 0) {
    lastReadMs.value = Math.round(performance.now() - pageLoadStartMs.value);
  }
  prefetchNextPage();
}

async function onImageError() {
  loading.value = false;
  if (!archivePath.value || currentIndex.value < 0 || currentIndex.value >= pageCount.value) {
    errorText.value = "页面读取失败，请检查归档路径或页码";
    return;
  }

  try {
    await invoke<string>("probe_archive_page", {
      archivePath: archivePath.value,
      pageIndex: currentIndex.value,
    });
    errorText.value = "页面读取失败，后端探测成功，请刷新重试";
    return;
  } catch (err) {
    const detail = String(err).trim();
    errorText.value = detail ? `页面读取失败: ${detail}` : "页面读取失败，请检查归档路径或页码";
    return;
  }
}

function prevPage() {
  void loadPage(currentIndex.value - 1);
}

function nextPage() {
  void loadPage(currentIndex.value + 1);
}
</script>

<template>
  <main class="app-shell">
    <header class="hero">
      <p class="badge">Yuhaku Core</p>
      <h1>流式漫画读取</h1>
      <p class="subtitle">只索引一次，只解压你当前要看的那一页。</p>
      <button class="primary" @click="chooseArchive">选择 .cbz / .zip / .pdf 文件</button>
    </header>

    <section class="status" v-if="archivePath">
      <p><strong>归档：</strong>{{ archivePath }}</p>
      <p><strong>总页数：</strong>{{ pageCount }}</p>
      <p><strong>当前页：</strong>{{ currentIndex + 1 }} / {{ pageCount }}（{{ currentPageName }}）</p>
      <p><strong>本次读取：</strong>{{ lastReadMs }} ms（协议流模式）</p>
    </section>

    <section class="viewer" v-if="pageSrc">
      <div class="toolbar">
        <button :disabled="loading || currentIndex <= 0" @click="prevPage">上一页</button>
        <button :disabled="loading || currentIndex >= pageCount - 1" @click="nextPage">下一页</button>
      </div>
      <div class="canvas-wrap" :class="{ loading }">
        <img :src="pageSrc" alt="Comic Page" @load="onImageLoaded" @error="onImageError" />
      </div>
    </section>

    <p class="error" v-if="errorText">{{ errorText }}</p>
  </main>
</template>

<style scoped>
:global(:root) {
  color-scheme: light;
  font-family: "Noto Sans SC", "Segoe UI", sans-serif;
  background: radial-gradient(circle at 15% 20%, #ffe9c8 0%, #f9f6ef 45%, #efe8d5 100%);
  color: #232018;
}

.app-shell {
  max-width: 980px;
  margin: 0 auto;
  padding: 28px 16px 40px;
}

.hero {
  background: linear-gradient(130deg, #fff9ea 0%, #f4ebd7 55%, #eadfc2 100%);
  border: 1px solid #dccfb2;
  border-radius: 16px;
  padding: 20px;
  box-shadow: 0 16px 26px rgba(87, 68, 37, 0.14);
}

.badge {
  margin: 0;
  display: inline-block;
  font-size: 12px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  background: #2d1f0f;
  color: #fbe8bb;
  padding: 2px 8px;
  border-radius: 999px;
}

h1 {
  margin: 12px 0 4px;
  font-size: clamp(28px, 5vw, 42px);
  line-height: 1.1;
}

.subtitle {
  margin: 0 0 18px;
  color: #584d3b;
}

button {
  border: 1px solid #8a7655;
  border-radius: 10px;
  background: #fff8e8;
  color: #332b1d;
  padding: 10px 14px;
  cursor: pointer;
  font-size: 15px;
}

button:hover {
  background: #f8ecd1;
}

button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.primary {
  background: #2d1f0f;
  color: #fbe8bb;
  border-color: #2d1f0f;
}

.primary:hover {
  background: #3a2814;
}

.status {
  margin-top: 14px;
  border: 1px solid #d9ccb2;
  border-radius: 12px;
  padding: 14px;
  background: #fffdf7cc;
}

.status p {
  margin: 6px 0;
  overflow-wrap: anywhere;
}

.viewer {
  margin-top: 14px;
}

.toolbar {
  display: flex;
  gap: 8px;
  margin-bottom: 10px;
}

.canvas-wrap {
  border: 1px solid #cab999;
  border-radius: 14px;
  background: linear-gradient(145deg, #fffdf7, #f8f1e2);
  min-height: 300px;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: opacity 0.2s ease;
}

.canvas-wrap.loading {
  opacity: 0.6;
}

img {
  display: block;
  max-width: 100%;
  max-height: 76vh;
  object-fit: contain;
  border-radius: 10px;
}

.error {
  margin-top: 10px;
  color: #b01717;
  font-weight: 600;
}

@media (max-width: 768px) {
  .app-shell {
    padding: 14px 10px 24px;
  }

  .hero,
  .status,
  .canvas-wrap {
    border-radius: 12px;
  }

  .toolbar {
    display: grid;
    grid-template-columns: 1fr 1fr;
  }
}
</style>