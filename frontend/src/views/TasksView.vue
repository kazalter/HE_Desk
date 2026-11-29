<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { ExternalLink, FolderSearch, HardDrive, RefreshCw, ShieldAlert } from 'lucide-vue-next'
import { api, type TasksOverviewResponse } from '../api/client'
import { useAppStore } from '../stores/app'

withDefaults(
  defineProps<{
    embedded?: boolean
  }>(),
  { embedded: false },
)

const app = useAppStore()
const loading = ref(true)
const data = ref<TasksOverviewResponse | null>(null)
const busyAction = ref(false)

async function loadTasks() {
  loading.value = true
  try {
    data.value = await api.tasksOverview()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '加载任务状态失败', 'error')
  } finally {
    loading.value = false
  }
}

watch(
  () => app.dataRevision,
  () => {
    void loadTasks()
  },
)

onMounted(() => {
  void loadTasks()
})

function formatBytes(bytes?: number) {
  if (!bytes) return '0 B'
  const gb = bytes / (1024 * 1024 * 1024)
  if (gb >= 1) return `${gb.toFixed(1)} GB`
  const mb = bytes / (1024 * 1024)
  return `${mb.toFixed(1)} MB`
}

async function scanAllFolders() {
  busyAction.value = true
  try {
    await api.scanHeFolders()
    app.notify('已触发 HE Manager 全库文件夹扫盘', 'success')
    await loadTasks()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '触发扫盘失败', 'error')
  } finally {
    busyAction.value = false
  }
}

async function triggerAutoSync(sourceType: string, sourceId: number) {
  busyAction.value = true
  try {
    await api.triggerHeAutoSync(sourceType, sourceId)
    app.notify(`已触发 ${sourceType} #${sourceId} 自动同步`, 'success')
    await loadTasks()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '触发失败', 'error')
  } finally {
    busyAction.value = false
  }
}
</script>

<template>
  <div class="space-y-6">
    <div
      v-if="!embedded"
      class="flex flex-col md:flex-row md:items-end justify-between gap-4 pb-5 border-b border-[#e5dfd3]"
    >
      <div>
        <div class="text-[11px] font-semibold uppercase tracking-[0.18em] text-[#c2593a]">
          Cross-Project Task Pipeline
        </div>
        <h1 class="font-display text-2xl sm:text-3xl font-semibold text-[#1f1d19] tracking-tight mt-1">
          跨项目任务追踪
        </h1>
        <p class="text-xs text-[#847d72] mt-1">
          贯通「作品发现 → MangaFinder 下载队列 → HE 自动同步与扫盘 → 去重校验」全链路状态
        </p>
      </div>

      <button
        @click="loadTasks"
        class="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-[#fffdfa] hover:bg-[#f1ede5] border border-[#dcd5c7] text-xs font-medium text-[#1f1d19] cursor-pointer"
      >
        <RefreshCw class="w-3.5 h-3.5" />
        <span>刷新状态</span>
      </button>
    </div>

    <div v-else class="flex justify-end">
      <button
        @click="loadTasks"
        class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-[#fffdfa] hover:bg-[#f1ede5] border border-[#dcd5c7] text-xs font-medium text-[#1f1d19] cursor-pointer"
      >
        <RefreshCw class="w-3.5 h-3.5" />
        <span>刷新任务状态</span>
      </button>
    </div>

    <div v-if="loading" class="py-16 text-center text-sm text-[#847d72]">正在汇总任务管线...</div>

    <template v-else-if="data">
      <!-- 4-Stage Pipeline Bar -->
      <section class="grid grid-cols-2 lg:grid-cols-4 gap-3.5 tabular-nums">
        <div class="paper-card rounded-2xl p-4">
          <div class="text-[11px] text-[#847d72]">1. 待处理新发现</div>
          <div class="text-2xl font-semibold text-[#274338] mt-1">{{ data.pipeline.unread_discoveries }}</div>
          <div class="text-[11px] text-[#847d72] mt-1">MangaFinder 收件箱未读</div>
        </div>
        <div class="paper-card rounded-2xl p-4">
          <div class="text-[11px] text-[#847d72]">2. 抓取与下载队列</div>
          <div class="text-2xl font-semibold text-[#2b5f7a] mt-1">
            {{ data.pipeline.mf_active_jobs }}
            <span v-if="data.pipeline.mf_failed_downloads > 0" class="text-sm text-[#c2593a]">
              / {{ data.pipeline.mf_failed_downloads }} 失败
            </span>
          </div>
          <div class="text-[11px] text-[#847d72] mt-1">MangaFinder 后台任务</div>
        </div>
        <div class="paper-card rounded-2xl p-4">
          <div class="text-[11px] text-[#847d72]">3. 自动同步源</div>
          <div class="text-2xl font-semibold text-[#1f1d19] mt-1">{{ data.pipeline.he_auto_sync_sources }}</div>
          <div class="text-[11px] text-[#847d72] mt-1">HE Manager 外部收藏源</div>
        </div>
        <div class="paper-card rounded-2xl p-4">
          <div class="text-[11px] text-[#847d72]">4. 去重待审 / 文件丢失</div>
          <div class="text-2xl font-semibold text-[#986317] mt-1">
            {{ data.pipeline.he_dedup_pending }} / {{ data.pipeline.he_missing_files }}
          </div>
          <div class="text-[11px] text-[#847d72] mt-1">HE Manager 校验队列</div>
        </div>
      </section>

      <div class="grid grid-cols-1 lg:grid-cols-2 gap-6">
        <!-- MangaFinder Jobs & Storage -->
        <section class="paper-card rounded-2xl p-5 space-y-4">
          <div class="flex items-center justify-between">
            <h2 class="font-display text-base font-semibold text-[#1f1d19]">MangaFinder 任务与存储</h2>
            <a :href="data.public_urls.mangafinder" target="_blank" class="inline-flex items-center gap-1 text-xs text-[#274338] hover:underline">
              <span>打开 MangaFinder</span>
              <ExternalLink class="w-3 h-3" />
            </a>
          </div>

          <div
            v-if="data.mangafinder.storage && data.mangafinder.storage.byte_size !== undefined"
            class="p-3.5 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3] text-xs space-y-1.5"
          >
            <div class="flex items-center justify-between text-[#544f46]">
              <span class="inline-flex items-center gap-1.5 font-medium">
                <HardDrive class="w-3.5 h-3.5 text-[#274338]" />
                下载缓存占用 ({{ data.mangafinder.storage.file_count || 0 }} 文件)
              </span>
              <span class="tabular-nums font-semibold text-[#1f1d19]">
                {{ formatBytes(data.mangafinder.storage.byte_size) }}
              </span>
            </div>
          </div>

          <div class="space-y-2 max-h-96 overflow-y-auto">
            <div
              v-for="job in (data.mangafinder.jobs || []).slice(0, 20)"
              :key="job.id"
              class="p-3 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3] text-xs flex items-center justify-between gap-3"
            >
              <div class="min-w-0">
                <div class="font-medium text-[#1f1d19] truncate">{{ job.kind }} #{{ job.id }}</div>
                <div v-if="job.error" class="text-[#c2593a] truncate mt-0.5">{{ job.error }}</div>
                <div v-else class="text-[#847d72] mt-0.5 tabular-nums">{{ job.created_at?.slice(0, 16).replace('T', ' ') }}</div>
              </div>
              <span
                class="px-2 py-0.5 rounded-md text-[11px] font-medium shrink-0"
                :class="
                  job.status === 'succeeded'
                    ? 'bg-[#e9f2ee] text-[#274338]'
                    : job.status === 'failed'
                      ? 'bg-[#faeae4] text-[#c2593a]'
                      : 'bg-[#fbf2dd] text-[#986317]'
                "
              >
                {{ job.status }}
              </span>
            </div>
            <div v-if="!data.mangafinder.jobs?.length" class="py-6 text-center text-xs text-[#847d72]">
              暂无 MangaFinder 任务记录
            </div>
          </div>
        </section>

        <!-- HE Manager Auto-Sync & Folders -->
        <section class="paper-card rounded-2xl p-5 space-y-4">
          <div class="flex items-center justify-between gap-2">
            <h2 class="font-display text-base font-semibold text-[#1f1d19]">HE Manager 自动同步与扫盘</h2>
            <div class="flex items-center gap-2">
              <button
                v-if="data.writes.he_manager_enabled"
                @click="scanAllFolders"
                :disabled="busyAction"
                class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#e9f2ee] hover:bg-[#dcebe4] text-[#274338] text-xs font-medium cursor-pointer disabled:opacity-50"
              >
                <FolderSearch class="w-3.5 h-3.5" />
                <span>全部扫盘</span>
              </button>
              <a :href="`${data.public_urls.he_manager}/#/dedup`" target="_blank" class="inline-flex items-center gap-1 text-xs text-[#274338] hover:underline">
                <span>去重中心</span>
                <ExternalLink class="w-3 h-3" />
              </a>
            </div>
          </div>

          <!-- Auto-sync sources -->
          <div v-if="data.he_manager.auto_sync_status?.sources?.length" class="space-y-2">
            <div
              v-for="src in data.he_manager.auto_sync_status.sources"
              :key="`${src.source_type}-${src.source_id}`"
              class="p-3 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3] text-xs flex items-center justify-between gap-3"
            >
              <div class="min-w-0">
                <div class="font-medium text-[#1f1d19] truncate">
                  {{ src.source_name }} ({{ src.source_type }})
                </div>
                <div class="text-[#847d72] mt-0.5 truncate">{{ src.last_message || src.last_status || '空闲' }}</div>
              </div>
              <button
                v-if="data.writes.he_manager_enabled"
                @click="triggerAutoSync(src.source_type, src.source_id)"
                :disabled="busyAction"
                class="px-2.5 py-1 rounded-lg bg-[#fffdfa] hover:bg-[#ebe5d9] border border-[#dcd5c7] text-xs text-[#1f1d19] shrink-0 cursor-pointer"
              >
                立即同步
              </button>
            </div>
          </div>

          <!-- Recent Auto-Sync Logs -->
          <div class="space-y-2 max-h-80 overflow-y-auto">
            <div
              v-for="l in data.he_manager.auto_sync_logs.slice(0, 15)"
              :key="l.id"
              class="p-2.5 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3] text-xs flex items-center justify-between gap-2"
            >
              <div class="min-w-0">
                <div class="font-medium text-[#1f1d19] truncate">{{ l.source_type }} · {{ l.action }}</div>
                <div class="text-[#847d72] truncate">同步 {{ l.synced_count }} · 下载 {{ l.downloaded_count }} · {{ l.message }}</div>
              </div>
              <span
                class="px-2 py-0.5 rounded-md text-[10px] shrink-0"
                :class="l.status === 'error' ? 'bg-[#faeae4] text-[#c2593a]' : 'bg-[#e9f2ee] text-[#274338]'"
              >
                {{ l.status }}
              </span>
            </div>
            <div v-if="!data.he_manager.auto_sync_logs?.length" class="py-6 text-center text-xs text-[#847d72]">
              暂无 HE Manager 自动同步日志
            </div>
          </div>
        </section>
      </div>

      <!-- Dedup Candidates Preview -->
      <section v-if="data.he_manager.dedup_candidates?.items?.length" class="paper-card rounded-2xl p-5 space-y-3">
        <div class="flex items-center justify-between">
          <h2 class="font-display text-base font-semibold text-[#1f1d19] flex items-center gap-2">
            <ShieldAlert class="w-4 h-4 text-[#986317]" />
            <span>HE Manager 待处理去重候选（{{ data.he_manager.dedup_candidates.total }}）</span>
          </h2>
          <a :href="`${data.public_urls.he_manager}/#/dedup`" target="_blank" class="text-xs text-[#274338] font-medium hover:underline">
            前往 HE Manager 处理 →
          </a>
        </div>
        <div class="grid grid-cols-1 md:grid-cols-2 gap-3 text-xs">
          <div
            v-for="pair in data.he_manager.dedup_candidates.items.slice(0, 8)"
            :key="pair.id"
            class="p-3 rounded-xl bg-[#fbf2dd]/50 border border-[#e7d09c] space-y-1"
          >
            <div class="flex items-center justify-between">
              <span class="font-semibold text-[#986317]">{{ pair.level }} · {{ Math.round((pair.similarity || 0) * 100) }}%</span>
              <span class="text-[#847d72]">{{ pair.status }}</span>
            </div>
            <div class="text-[#1f1d19] truncate">保留: {{ pair.existing?.title }}</div>
            <div class="text-[#544f46] truncate">候选: {{ pair.candidate?.title }}</div>
          </div>
        </div>
      </section>
    </template>
  </div>
</template>
