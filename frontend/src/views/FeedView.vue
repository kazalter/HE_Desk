<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { Bookmark, Check, ChevronDown, ChevronRight, ExternalLink, EyeOff, X } from 'lucide-vue-next'
import { api, type FeedItem } from '../api/client'
import { useAppStore } from '../stores/app'

const route = useRoute()
const app = useAppStore()

const source = ref('all')
const kind = ref(typeof route.query.kind === 'string' ? route.query.kind : 'all')
const importance = ref('all')
const unreadOnly = ref(route.query.unread === '1')
const loading = ref(true)
const items = ref<FeedItem[]>([])
const total = ref(0)
const unreadCount = ref(0)
const expandedBatches = ref<Record<string, boolean>>({})

async function loadFeed() {
  loading.value = true
  try {
    const res = await api.feed({
      source: source.value,
      kind: kind.value,
      importance: importance.value,
      unread_only: unreadOnly.value,
      limit: 80,
    })
    items.value = res.items
    total.value = res.total
    unreadCount.value = res.unread_count
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '加载动态流失败', 'error')
  } finally {
    loading.value = false
  }
}

watch([source, kind, importance, unreadOnly, () => app.dataRevision], () => {
  void loadFeed()
})

onMounted(() => {
  void loadFeed()
})

function toggleBatch(id: string) {
  expandedBatches.value[id] = !expandedBatches.value[id]
}

function batchItems(f: FeedItem): Array<{ id: number; title: string; media_type: string; proxy_cover_url: string | null; deep_link: string }> {
  const arr = f.metadata?.items
  return Array.isArray(arr) ? arr : []
}

async function markDiscovery(upstreamId: string | null, state: 'read' | 'interested' | 'ignored') {
  if (!upstreamId) return
  try {
    await api.patchMfDiscovery(Number(upstreamId), state)
    app.notify('已更新发现状态', 'success')
    await loadFeed()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '操作失败', 'error')
  }
}

async function reviewSignal(upstreamId: string | null, decision: 'confirm' | 'reject') {
  if (!upstreamId) return
  try {
    await api.reviewMfSignal(Number(upstreamId), decision)
    app.notify('已审核信号', 'success')
    await loadFeed()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '操作失败', 'error')
  }
}

async function markActivityRead(upstreamId: string | null) {
  if (!upstreamId) return
  try {
    await api.markMfActivityRead(Number(upstreamId))
    app.notify('已标记已读', 'success')
    await loadFeed()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '操作失败', 'error')
  }
}

async function markAllDiscoveriesRead() {
  try {
    await api.bulkMfDiscovery('read')
    app.notify('已将全部未读发现标为已读', 'success')
    await loadFeed()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '批量操作失败', 'error')
  }
}
</script>

<template>
  <div class="space-y-6">
    <div class="flex flex-col md:flex-row md:items-end justify-between gap-4 pb-5 border-b border-[#e5dfd3]">
      <div>
        <div class="text-[11px] font-semibold uppercase tracking-[0.18em] text-[#c2593a]">
          Activity Timeline
        </div>
        <h1 class="font-display text-2xl sm:text-3xl font-semibold text-[#1f1d19] tracking-tight mt-1">
          统一动态流
        </h1>
        <p class="text-xs text-[#847d72] mt-1 tabular-nums">
          共 {{ total }} 条事件 · 未读 {{ unreadCount }} 条（HE 批量入库按 10 分钟窗口折叠）
        </p>
      </div>

      <div class="flex flex-wrap items-center gap-2 text-xs">
        <select v-model="source" class="px-3 py-2 rounded-xl bg-[#fffdfa] border border-[#dcd5c7] text-[#1f1d19]">
          <option value="all">全部来源</option>
          <option value="mangafinder">MangaFinder</option>
          <option value="he_manager">HE Manager</option>
        </select>

        <select v-model="kind" class="px-3 py-2 rounded-xl bg-[#fffdfa] border border-[#dcd5c7] text-[#1f1d19]">
          <option value="all">全部类型</option>
          <option value="discovery">作品发现</option>
          <option value="signal">新刊信号</option>
          <option value="social_activity">作者动态</option>
          <option value="ingest_batch">馆藏入库</option>
          <option value="sync_log">自动同步日志</option>
        </select>

        <select v-model="importance" class="px-3 py-2 rounded-xl bg-[#fffdfa] border border-[#dcd5c7] text-[#1f1d19]">
          <option value="all">全部重要度</option>
          <option value="high">高优先级</option>
          <option value="normal">普通</option>
          <option value="low">低优先级</option>
        </select>

        <label class="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl bg-[#fffdfa] border border-[#dcd5c7] text-[#544f46] cursor-pointer">
          <input type="checkbox" v-model="unreadOnly" class="accent-[#274338]" />
          <span>仅看未读</span>
        </label>

        <button
          v-if="app.writes.mangafinder_enabled"
          @click="markAllDiscoveriesRead"
          class="inline-flex items-center gap-1 px-3 py-2 rounded-xl bg-[#e9f2ee] hover:bg-[#dcebe4] border border-[#c4ddd2] text-[#274338] font-medium cursor-pointer"
        >
          <Check class="w-3.5 h-3.5" />
          <span>未读发现全标已读</span>
        </button>
      </div>
    </div>

    <div v-if="loading" class="py-14 text-center text-sm text-[#847d72]">正在加载动态流...</div>

    <div v-else-if="!items.length" class="paper-card rounded-2xl py-14 text-center text-sm text-[#847d72]">
      暂无符合条件的动态
    </div>

    <div v-else class="space-y-3">
      <div
        v-for="f in items"
        :key="f.id"
        class="paper-card rounded-2xl p-4 transition-colors"
        :class="!f.is_read ? 'border-l-4 border-l-[#c2593a]' : ''"
      >
        <div class="flex items-start gap-3.5">
          <img
            v-if="f.proxy_cover_url"
            :src="f.proxy_cover_url"
            loading="lazy"
            class="w-12 h-16 rounded-lg object-cover bg-[#efeae0] shrink-0"
          />

          <div class="flex-1 min-w-0">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div class="flex flex-wrap items-center gap-2 min-w-0">
                <span
                  class="px-2 py-0.5 rounded-md text-[10px] font-semibold uppercase shrink-0 border"
                  :class="
                    f.source === 'he_manager'
                      ? 'bg-[#e9f2ee] text-[#274338] border-[#c4ddd2]'
                      : 'bg-[#faeae4] text-[#c2593a] border-[#ecc3b6]'
                  "
                >
                  {{ f.source === 'he_manager' ? 'HE' : 'MF' }} · {{ f.kind }}
                </span>
                <span
                  v-if="f.importance === 'high'"
                  class="px-2 py-0.5 rounded-md text-[10px] font-medium bg-[#fbf2dd] text-[#986317] border border-[#e7d09c]"
                >
                  重要
                </span>
                <span class="text-sm font-semibold text-[#1f1d19] truncate">{{ f.title }}</span>
              </div>
              <span class="text-[11px] text-[#847d72] tabular-nums shrink-0">{{ f.occurred_at.slice(0, 16).replace('T', ' ') }}</span>
            </div>

            <div class="text-xs text-[#544f46] mt-1.5 leading-relaxed">{{ f.summary }}</div>

            <div class="flex flex-wrap items-center gap-2 mt-2.5 text-xs">
              <RouterLink
                v-if="f.unified_author_id"
                :to="`/authors/${f.unified_author_id}`"
                class="text-[#274338] font-medium hover:underline"
              >
                作者主页
              </RouterLink>
              <a
                v-if="f.deep_link"
                :href="f.deep_link"
                target="_blank"
                class="inline-flex items-center gap-1 text-[#544f46] hover:text-[#1f1d19]"
              >
                <span>源站打开</span>
                <ExternalLink class="w-3 h-3" />
              </a>

              <button
                v-if="f.kind === 'ingest_batch' && batchItems(f).length > 1"
                @click="toggleBatch(f.id)"
                class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#f1ede5] hover:bg-[#ebe5d9] text-[#544f46] cursor-pointer"
              >
                <ChevronDown v-if="expandedBatches[f.id]" class="w-3 h-3" />
                <ChevronRight v-else class="w-3 h-3" />
                <span>展开 {{ batchItems(f).length }} 项明细</span>
              </button>

              <!-- Authorized actions -->
              <template v-if="app.writes.mangafinder_enabled">
                <template v-if="f.kind === 'discovery'">
                  <button @click="markDiscovery(f.upstream_id, 'interested')" class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#f1ede5] hover:bg-[#e9f2f7] text-[#544f46] hover:text-[#2b5f7a] cursor-pointer">
                    <Bookmark class="w-3 h-3" /> 感兴趣
                  </button>
                  <button @click="markDiscovery(f.upstream_id, 'read')" class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#f1ede5] hover:bg-[#e9f2ee] text-[#544f46] hover:text-[#274338] cursor-pointer">
                    <Check class="w-3 h-3" /> 已读
                  </button>
                  <button @click="markDiscovery(f.upstream_id, 'ignored')" class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#f1ede5] hover:bg-[#faeae4] text-[#544f46] hover:text-[#c2593a] cursor-pointer">
                    <EyeOff class="w-3 h-3" /> 忽略
                  </button>
                </template>
                <template v-else-if="f.kind === 'signal'">
                  <button @click="reviewSignal(f.upstream_id, 'confirm')" class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#e9f2ee] text-[#274338] cursor-pointer">
                    <Check class="w-3 h-3" /> 确认信号
                  </button>
                  <button @click="reviewSignal(f.upstream_id, 'reject')" class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#faeae4] text-[#c2593a] cursor-pointer">
                    <X class="w-3 h-3" /> 驳回
                  </button>
                </template>
                <template v-else-if="f.kind === 'social_activity' && !f.is_read">
                  <button @click="markActivityRead(f.upstream_id)" class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#f1ede5] hover:bg-[#e9f2ee] text-[#544f46] hover:text-[#274338] cursor-pointer">
                    <Check class="w-3 h-3" /> 标记已读
                  </button>
                </template>
              </template>
            </div>

            <!-- Expanded collapsed batch items -->
            <div v-if="f.kind === 'ingest_batch' && expandedBatches[f.id]" class="mt-3 grid grid-cols-1 sm:grid-cols-2 gap-2 pt-3 border-t border-[#efeae0]">
              <a
                v-for="sub in batchItems(f)"
                :key="sub.id"
                :href="sub.deep_link"
                target="_blank"
                class="flex items-center gap-2.5 p-2 rounded-xl bg-[#f7f5f0] hover:bg-[#ebe5d9] border border-[#e5dfd3] text-xs transition-colors"
              >
                <img v-if="sub.proxy_cover_url" :src="sub.proxy_cover_url" class="w-8 h-11 rounded object-cover shrink-0" />
                <span class="truncate font-medium text-[#1f1d19]">{{ sub.title }}</span>
              </a>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
