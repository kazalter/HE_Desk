<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { Box, Calendar, ExternalLink, Radio, Search, Server, Sparkles, User, X } from 'lucide-vue-next'
import {
  api,
  type NavBookmarkItem,
  type NavServiceItem,
  type SearchResponse,
  type StackSummaryItem,
} from '../api/client'
import { useAppStore } from '../stores/app'
import OwnershipBadge from './OwnershipBadge.vue'

const app = useAppStore()
const router = useRouter()

const inputRef = ref<HTMLInputElement | null>(null)
const query = ref('')
const loading = ref(false)
const results = ref<SearchResponse | null>(null)
const quickServices = ref<NavServiceItem[]>([])
const quickBookmarks = ref<NavBookmarkItem[]>([])
const quickStacks = ref<StackSummaryItem[]>([])
let debounceTimer: ReturnType<typeof setTimeout> | null = null

const matchedQuickItems = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return []
  const items: Array<{ label: string; sub: string; href?: string; stackName?: string; kind: 'service' | 'bookmark' | 'stack' }> = []
  for (const s of quickServices.value) {
    if (s.name.toLowerCase().includes(q) || s.description.toLowerCase().includes(q)) {
      items.push({ label: s.name, sub: s.description || s.url, href: s.url, kind: 'service' })
    }
  }
  for (const b of quickBookmarks.value) {
    if (b.name.toLowerCase().includes(q) || b.abbr.toLowerCase().includes(q)) {
      items.push({ label: b.name, sub: b.group_name, href: b.url, kind: 'bookmark' })
    }
  }
  for (const st of quickStacks.value) {
    if (st.name.toLowerCase().includes(q)) {
      items.push({ label: st.name, sub: `Docker Stack (${st.running_count}/${st.total_count})`, stackName: st.name, kind: 'stack' })
    }
  }
  return items.slice(0, 6)
})

watch(
  () => app.commandPaletteOpen,
  async (open) => {
    if (open) {
      if (quickServices.value.length === 0) {
        void Promise.all([
          api.servicesList().then((r) => {
            quickServices.value = r.services
            quickBookmarks.value = r.bookmarks
          }).catch(() => {}),
          api.stacksList().then((r) => {
            quickStacks.value = r.stacks
          }).catch(() => {}),
        ])
      }
      await nextTick()
      inputRef.value?.focus()
      inputRef.value?.select()
    }
  },
)

watch(query, (q) => {
  if (debounceTimer) clearTimeout(debounceTimer)
  const trimmed = q.trim()
  if (!trimmed) {
    results.value = null
    return
  }
  debounceTimer = setTimeout(async () => {
    loading.value = true
    try {
      results.value = await api.search({ q: trimmed, limit: 12 })
    } catch {
      results.value = null
    } finally {
      loading.value = false
    }
  }, 160)
})

function close() {
  app.commandPaletteOpen = false
}

function goFullSearch() {
  const q = query.value.trim()
  close()
  void router.push({ name: 'search', query: q ? { q } : undefined })
}

function openAuthor(id: number) {
  close()
  void router.push({ name: 'author-detail', params: { id } })
}

function goAiAnalysis() {
  const q = query.value.trim()
  close()
  void router.push({ name: 'ai', query: q ? { q } : undefined })
}
function openStack(stackName: string) {
  close()
  void router.push({ path: '/services', query: { tab: 'stacks', stack: stackName } })
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="app.commandPaletteOpen"
      class="fixed inset-0 z-50 flex items-start justify-center pt-[10vh] px-4 bg-[#1f1d19]/30 backdrop-blur-xs"
      @click.self="close"
      @keydown.esc="close"
    >
      <div class="w-full max-w-2xl rounded-2xl bg-[#fffdfa] border border-[#d8d0c3] shadow-2xl overflow-hidden">
        <div class="flex items-center gap-3 px-4 py-3.5 border-b border-[#e5dfd3]">
          <Search class="w-4 h-4 text-[#274338] shrink-0" />
          <input
            ref="inputRef"
            v-model="query"
            type="text"
            placeholder="输入关键词搜索全生态（回车查看完整结果页）..."
            class="flex-1 bg-transparent text-sm text-[#1f1d19] placeholder-[#847d72] focus:outline-none"
            @keydown.enter="goFullSearch"
          />
          <span v-if="loading" class="text-xs text-[#847d72]">搜索中...</span>
          <button @click="close" class="p-1 rounded-lg text-[#847d72] hover:text-[#1f1d19] hover:bg-[#f1ede5] cursor-pointer">
            <X class="w-4 h-4" />
          </button>
        </div>

        <div class="max-h-[60vh] overflow-y-auto p-3 space-y-4">
          <div v-if="!query.trim()" class="py-8 text-center text-xs text-[#847d72]">
            同时检索自托管服务、Docker Stacks、书签、HE Manager 馆藏与 MangaFinder 资料库
          </div>

          <div v-if="matchedQuickItems.length" class="space-y-1">
            <div class="px-2 pb-1 text-[11px] font-semibold uppercase tracking-wider text-[#847d72]">
              快捷服务与 Stacks ({{ matchedQuickItems.length }})
            </div>
            <template v-for="(qi, idx) in matchedQuickItems" :key="idx">
              <button
                v-if="qi.stackName"
                @click="openStack(qi.stackName)"
                class="w-full flex items-center justify-between gap-3 px-3 py-2 rounded-xl hover:bg-[#f1ede5] text-left cursor-pointer"
              >
                <span class="flex items-center gap-2 min-w-0">
                  <Box class="w-4 h-4 text-[#274338] shrink-0" />
                  <span class="text-sm font-medium text-[#1f1d19] truncate">{{ qi.label }}</span>
                  <span class="text-xs text-[#847d72] truncate">{{ qi.sub }}</span>
                </span>
                <span class="text-xs text-[#274338] font-medium shrink-0">打开 Stack →</span>
              </button>
              <a
                v-else
                :href="qi.href"
                target="_blank"
                @click="close"
                class="w-full flex items-center justify-between gap-3 px-3 py-2 rounded-xl hover:bg-[#f1ede5] text-left"
              >
                <span class="flex items-center gap-2 min-w-0">
                  <Server class="w-4 h-4 text-[#274338] shrink-0" />
                  <span class="text-sm font-medium text-[#1f1d19] truncate">{{ qi.label }}</span>
                  <span class="text-xs text-[#847d72] truncate">{{ qi.sub }}</span>
                </span>
                <ExternalLink class="w-3.5 h-3.5 text-[#847d72] shrink-0" />
              </a>
            </template>
          </div>

          <template v-if="query.trim() && results">
            <!-- Authors -->
            <div v-if="results.authors.length">
              <div class="px-2 pb-1 text-[11px] font-semibold uppercase tracking-wider text-[#847d72]">
                作者 ({{ results.authors.length }})
              </div>
              <div class="space-y-1">
                <button
                  v-for="a in results.authors.slice(0, 5)"
                  :key="a.id"
                  @click="openAuthor(a.id)"
                  class="w-full flex items-center justify-between gap-3 px-3 py-2 rounded-xl hover:bg-[#f1ede5] text-left transition-colors cursor-pointer"
                >
                  <div class="flex items-center gap-2.5 min-w-0">
                    <img
                      v-if="a.proxy_avatar_url"
                      :src="a.proxy_avatar_url"
                      class="w-7 h-7 rounded-full object-cover bg-[#efeae0] shrink-0"
                    />
                    <div
                      v-else
                      class="w-7 h-7 rounded-full bg-[#efeae0] flex items-center justify-center text-[#847d72] shrink-0"
                    >
                      <User class="w-3.5 h-3.5" />
                    </div>
                    <div class="min-w-0">
                      <div class="text-sm font-medium text-[#1f1d19] truncate">{{ a.canonical_name }}</div>
                      <div v-if="a.x_handle" class="text-xs text-[#847d72]">@{{ a.x_handle }}</div>
                    </div>
                  </div>
                  <span class="text-xs text-[#274338] font-medium shrink-0">打开主页 →</span>
                </button>
              </div>
            </div>

            <!-- Collapsed Works -->
            <div v-if="results.works.length">
              <div class="px-2 pb-1 text-[11px] font-semibold uppercase tracking-wider text-[#847d72]">
                作品 ({{ results.works.length }})
              </div>
              <div class="space-y-1">
                <div
                  v-for="(w, idx) in results.works.slice(0, 8)"
                  :key="idx"
                  class="flex items-center justify-between gap-3 px-3 py-2 rounded-xl hover:bg-[#f1ede5]"
                >
                  <div class="flex items-center gap-3 min-w-0">
                    <img
                      v-if="w.proxy_cover_url"
                      :src="w.proxy_cover_url"
                      class="w-9 h-12 rounded-md object-cover bg-[#efeae0] shrink-0"
                    />
                    <div class="min-w-0">
                      <div class="text-sm font-medium text-[#1f1d19] truncate">{{ w.title }}</div>
                      <div class="flex items-center gap-2 mt-0.5 text-xs text-[#544f46]">
                        <span class="truncate">{{ w.author_names.join(', ') || '未知作者' }}</span>
                        <OwnershipBadge
                          :ownership="w.ownership"
                          :is-missing="w.he_media?.is_missing"
                        />
                      </div>
                    </div>
                  </div>
                  <div class="flex items-center gap-1.5 shrink-0">
                    <a
                      v-if="w.he_media?.deep_link"
                      :href="w.he_media.deep_link"
                      target="_blank"
                      class="px-2.5 py-1 rounded-lg bg-[#e9f2ee] text-[#274338] border border-[#c4ddd2] text-xs font-medium hover:bg-[#dcebe4]"
                    >
                      阅读
                    </a>
                    <a
                      v-if="w.mf_deep_link"
                      :href="w.mf_deep_link"
                      target="_blank"
                      class="p-1.5 rounded-lg bg-[#f1ede5] text-[#544f46] hover:text-[#1f1d19]"
                      title="在 MangaFinder 打开"
                    >
                      <ExternalLink class="w-3.5 h-3.5" />
                    </a>
                  </div>
                </div>
              </div>
            </div>

            <!-- Planned & Signals -->
            <div v-if="results.planned.length || results.signals.length" class="space-y-1">
              <div class="px-2 pb-1 text-[11px] font-semibold uppercase tracking-wider text-[#847d72]">
                新刊与情报
              </div>
              <a
                v-for="p in results.planned.slice(0, 4)"
                :key="'p' + p.id"
                :href="p.mf_deep_link"
                target="_blank"
                class="flex items-center gap-2.5 px-3 py-1.5 rounded-xl hover:bg-[#f1ede5] text-xs"
              >
                <Calendar class="w-3.5 h-3.5 text-[#2b5f7a] shrink-0" />
                <span class="text-[#1f1d19] truncate">{{ p.title }}</span>
                <span class="text-[#847d72] shrink-0">{{ p.author_name }}</span>
              </a>
              <a
                v-for="s in results.signals.slice(0, 4)"
                :key="'s' + s.id"
                :href="s.mf_deep_link"
                target="_blank"
                class="flex items-center gap-2.5 px-3 py-1.5 rounded-xl hover:bg-[#f1ede5] text-xs"
              >
                <Radio class="w-3.5 h-3.5 text-[#c2593a] shrink-0" />
                <span class="text-[#1f1d19] truncate">{{ s.title }}</span>
                <span class="text-[#847d72] shrink-0">{{ s.author_name }}</span>
              </a>
            </div>

            <div
              v-if="!matchedQuickItems.length && !results.authors.length && !results.works.length && !results.planned.length && !results.signals.length && !loading"
              class="py-8 text-center text-xs text-[#847d72]"
            >
              没有找到匹配结果
            </div>
          </template>
        </div>

        <div class="px-4 py-2.5 border-t border-[#e5dfd3] bg-[#f7f5f0] flex items-center justify-between gap-3 text-xs text-[#544f46]">
          <button
            v-if="query.trim()"
            @click="goAiAnalysis"
            class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[#e9f2ee] text-[#274338] border border-[#c4ddd2] font-medium hover:bg-[#dcebe4] transition-colors cursor-pointer truncate"
          >
            <Sparkles class="w-3.5 h-3.5 shrink-0" />
            <span class="truncate">交给 AI 跨项目分析「{{ query.trim() }}」→</span>
          </button>
          <span v-else>按 Enter 打开完整搜索视图</span>
          <button @click="goFullSearch" class="text-[#274338] font-medium hover:underline cursor-pointer shrink-0">
            查看全部结果 →
          </button>
        </div>
      </div>
    </div>
  </Teleport>
</template>
