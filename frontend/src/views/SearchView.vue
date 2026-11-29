<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { Calendar, LayoutGrid, List, Radio, Search, User } from 'lucide-vue-next'
import { api, type SearchResponse, type SearchWorkResult } from '../api/client'
import EvidenceDrawer, { type DrawerPayload } from '../components/EvidenceDrawer.vue'
import WorkCard from '../components/WorkCard.vue'
import WorkEditDrawer, { type EditDrawerPayload } from '../components/WorkEditDrawer.vue'
import { useAppStore } from '../stores/app'

const route = useRoute()
const router = useRouter()
const app = useAppStore()

const q = ref(typeof route.query.q === 'string' ? route.query.q : '')
const scope = ref('all')
const ownership = ref('all')
const mediaType = ref('all')
const viewMode = ref<'grid' | 'list'>('grid')
const loading = ref(false)
const data = ref<SearchResponse | null>(null)
const drawerItem = ref<DrawerPayload | null>(null)
const editItem = ref<EditDrawerPayload | null>(null)

async function runSearch() {
  const trimmed = q.value.trim()
  if (!trimmed) {
    data.value = null
    return
  }
  loading.value = true
  try {
    data.value = await api.search({
      q: trimmed,
      scope: scope.value,
      ownership: ownership.value,
      media_type: mediaType.value,
      limit: 60,
    })
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '搜索失败', 'error')
  } finally {
    loading.value = false
  }
}

function submitSearch() {
  void router.replace({ name: 'search', query: q.value.trim() ? { q: q.value.trim() } : undefined })
  void runSearch()
}

watch([scope, ownership, mediaType], () => {
  if (q.value.trim()) void runSearch()
})

watch(
  () => route.query.q,
  (newQ) => {
    const val = typeof newQ === 'string' ? newQ : ''
    if (val !== q.value) {
      q.value = val
      void runSearch()
    }
  },
)

onMounted(() => {
  if (q.value.trim()) void runSearch()
})

function openEvidence(w: SearchWorkResult) {
  if (!w.he_media || !w.he_media.link_id) return
  drawerItem.value = {
    kind: 'work',
    linkId: w.he_media.link_id,
    title: w.title,
    status: w.he_media.link_status || w.ownership,
    confidence: w.he_media.confidence,
    evidence: w.he_media.evidence || [],
    leftLabel: w.title,
    rightLabel: w.he_media.title || `HE Media #${w.he_media.id}`,
    rightLink: w.he_media.deep_link,
  }
}

function openEdit(w: SearchWorkResult) {
  editItem.value = {
    title: w.title,
    coverUrl: w.proxy_cover_url,
    ownership: w.ownership,
    heMedia: w.he_media?.id
      ? {
          id: w.he_media.id,
          title: w.he_media.title || w.title,
          favorite: Boolean(w.he_media.favorite),
          rating: w.he_media.rating ?? 0,
          view_status: w.he_media.view_status || 'unviewed',
          tags: w.he_media.tags || [],
          deep_link: w.he_media.deep_link,
        }
      : null,
    mfGroup: w.mf_group_id
      ? {
          group_id: w.mf_group_id,
          providers: w.providers,
          edition_count: w.edition_count,
          deep_link: w.mf_deep_link,
        }
      : null,
  }
}

async function toggleFav(id: number, current: boolean) {
  try {
    await api.patchHeMedia(id, { favorite: !current })
    app.notify(!current ? '已加入收藏' : '已取消收藏', 'success')
    await runSearch()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '操作失败', 'error')
  }
}
</script>

<template>
  <div class="space-y-6">
    <div class="pb-4 border-b border-[#e5dfd3]">
      <div class="text-[11px] font-semibold uppercase tracking-[0.18em] text-[#c2593a]">
        Unified Search
      </div>
      <h1 class="font-display text-2xl sm:text-3xl font-semibold text-[#1f1d19] tracking-tight mt-1">
        全生态检索
      </h1>
    </div>

    <!-- Search Bar + Filters -->
    <div class="paper-card rounded-2xl p-4 sm:p-5 space-y-3.5">
      <form @submit.prevent="submitSearch" class="flex gap-2.5">
        <div class="flex-1 relative">
          <Search class="w-4 h-4 text-[#847d72] absolute left-3.5 top-1/2 -translate-y-1/2" />
          <input
            v-model="q"
            type="text"
            placeholder="搜索作品标题、作者名、社团、标签、Provider ID (wnacg / nhentai)..."
            class="w-full pl-10 pr-4 py-2.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-sm text-[#1f1d19] placeholder-[#847d72] focus:outline-none focus:border-[#274338] focus:bg-[#fffdfa] transition-colors"
          />
        </div>
        <button
          type="submit"
          class="px-5 py-2.5 rounded-xl bg-[#274338] hover:bg-[#1d332a] text-sm font-medium text-[#fffdfa] cursor-pointer transition-colors"
        >
          搜索
        </button>
      </form>

      <div class="flex flex-wrap items-center justify-between gap-3 text-xs">
        <div class="flex flex-wrap items-center gap-2.5">
          <div class="flex items-center gap-1 bg-[#f1ede5] p-1 rounded-xl border border-[#e5dfd3]">
            <button
              v-for="s in [
                { k: 'all', l: '全部' },
                { k: 'authors', l: '作者' },
                { k: 'works', l: '作品' },
                { k: 'planned', l: '待发售' },
                { k: 'signals', l: '信号' },
              ]"
              :key="s.k"
              @click="scope = s.k"
              class="px-3 py-1 rounded-lg cursor-pointer transition-colors"
              :class="
                scope === s.k
                  ? 'bg-[#fffdfa] text-[#1f1d19] font-medium shadow-xs border border-[#e5dfd3]'
                  : 'text-[#544f46] hover:text-[#1f1d19]'
              "
            >
              {{ s.l }}
            </button>
          </div>

          <select
            v-model="ownership"
            class="px-3 py-1.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19]"
          >
            <option value="all">拥有状态：全部</option>
            <option value="owned">已拥有</option>
            <option value="probable">待确认匹配</option>
            <option value="missing">缺失</option>
          </select>

          <select
            v-model="mediaType"
            class="px-3 py-1.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19]"
          >
            <option value="all">媒体类型：全部</option>
            <option value="manga">漫画</option>
            <option value="video">视频</option>
            <option value="image">图片</option>
            <option value="audio">音频</option>
          </select>
        </div>

        <!-- Gallery | List Switcher -->
        <div class="flex items-center gap-1 bg-[#f1ede5] p-1 rounded-xl border border-[#e5dfd3]">
          <button
            @click="viewMode = 'grid'"
            class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg cursor-pointer transition-colors"
            :class="
              viewMode === 'grid'
                ? 'bg-[#fffdfa] text-[#274338] font-medium shadow-xs'
                : 'text-[#544f46] hover:text-[#1f1d19]'
            "
          >
            <LayoutGrid class="w-3.5 h-3.5" />
            <span>画廊</span>
          </button>
          <button
            @click="viewMode = 'list'"
            class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg cursor-pointer transition-colors"
            :class="
              viewMode === 'list'
                ? 'bg-[#fffdfa] text-[#274338] font-medium shadow-xs'
                : 'text-[#544f46] hover:text-[#1f1d19]'
            "
          >
            <List class="w-3.5 h-3.5" />
            <span>列表</span>
          </button>
        </div>
      </div>
    </div>

    <div v-if="loading" class="py-12 text-center text-sm text-[#847d72]">正在检索统一索引...</div>

    <div v-else-if="!data" class="paper-card rounded-2xl py-16 text-center text-sm text-[#847d72]">
      输入关键词开始跨库检索（同一部作品将自动折叠为单张聚合卡）
    </div>

    <div v-else class="space-y-7">
      <!-- Authors -->
      <section v-if="data.authors.length" class="space-y-3">
        <h3 class="text-xs font-semibold uppercase tracking-wider text-[#847d72]">
          匹配作者 ({{ data.authors.length }})
        </h3>
        <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3.5">
          <RouterLink
            v-for="a in data.authors"
            :key="a.id"
            :to="`/authors/${a.id}`"
            class="paper-card paper-card-hover flex items-center gap-3 p-3.5 rounded-2xl"
          >
            <img
              v-if="a.proxy_avatar_url"
              :src="a.proxy_avatar_url"
              class="w-11 h-11 rounded-full object-cover bg-[#efeae0] border border-[#e5dfd3] shrink-0"
            />
            <div v-else class="w-11 h-11 rounded-full bg-[#efeae0] flex items-center justify-center text-[#847d72] shrink-0">
              <User class="w-4 h-4" />
            </div>
            <div class="min-w-0">
              <div class="text-sm font-semibold text-[#1f1d19] truncate">{{ a.canonical_name }}</div>
              <div class="text-xs text-[#847d72] truncate mt-0.5">
                <span v-if="a.x_handle">@{{ a.x_handle }} · </span>
                <span>{{ a.linked_he_count > 0 ? '跨库已关联' : '单一来源' }}</span>
              </div>
            </div>
          </RouterLink>
        </div>
      </section>

      <!-- Works -->
      <section v-if="data.works.length" class="space-y-3">
        <h3 class="text-xs font-semibold uppercase tracking-wider text-[#847d72]">
          作品与馆藏 ({{ data.works.length }})
        </h3>

        <div
          :class="
            viewMode === 'grid'
              ? 'grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-4'
              : 'grid grid-cols-1 md:grid-cols-2 gap-3'
          "
        >
          <WorkCard
            v-for="(w, idx) in data.works"
            :key="idx"
            :mode="viewMode"
            :title="w.title"
            :author-name="w.author_names.join(', ') || '未知作者'"
            :subtitle="
              [
                w.providers.length ? w.providers.join(', ') : null,
                w.he_media?.page_count ? `${w.he_media.page_count} 页` : null,
              ]
                .filter(Boolean)
                .join(' · ')
            "
            :cover-url="w.proxy_cover_url"
            :ownership="w.ownership"
            :is-missing="w.he_media?.is_missing"
            :duplicate-status="w.he_media?.duplicate_status"
            :media-badge="w.media_type !== 'manga' ? w.media_type : undefined"
            :primary-href="w.he_media?.deep_link || null"
            primary-label="在 HE 打开"
            :secondary-href="w.mf_deep_link"
            :has-evidence="Boolean(w.he_media?.link_id)"
            :editable="Boolean(w.he_media?.id)"
            :show-favorite="Boolean(w.he_media?.id && app.writes.he_manager_enabled)"
            :favorite="Boolean(w.he_media?.favorite)"
            @evidence="openEvidence(w)"
            @edit="openEdit(w)"
            @toggle-favorite="w.he_media?.id && toggleFav(w.he_media.id, Boolean(w.he_media.favorite))"
          />
        </div>
      </section>

      <!-- Planned & Signals -->
      <section v-if="data.planned.length || data.signals.length" class="grid grid-cols-1 md:grid-cols-2 gap-4">
        <div v-if="data.planned.length" class="space-y-2.5">
          <h3 class="text-xs font-semibold uppercase tracking-wider text-[#847d72]">
            待发布企划 ({{ data.planned.length }})
          </h3>
          <a
            v-for="p in data.planned"
            :key="p.id"
            :href="p.mf_deep_link"
            target="_blank"
            class="paper-card paper-card-hover flex items-center justify-between gap-2 p-3.5 rounded-xl text-xs"
          >
            <div class="flex items-center gap-2 min-w-0">
              <Calendar class="w-4 h-4 text-[#2b5f7a] shrink-0" />
              <span class="font-medium text-[#1f1d19] truncate">{{ p.title }}</span>
            </div>
            <span class="text-[#847d72] shrink-0">{{ p.author_name }} · {{ p.release_date || p.status }}</span>
          </a>
        </div>

        <div v-if="data.signals.length" class="space-y-2.5">
          <h3 class="text-xs font-semibold uppercase tracking-wider text-[#847d72]">
            新刊信号 ({{ data.signals.length }})
          </h3>
          <a
            v-for="s in data.signals"
            :key="s.id"
            :href="s.mf_deep_link"
            target="_blank"
            class="paper-card paper-card-hover flex items-center justify-between gap-2 p-3.5 rounded-xl text-xs"
          >
            <div class="flex items-center gap-2 min-w-0">
              <Radio class="w-4 h-4 text-[#c2593a] shrink-0" />
              <span class="font-medium text-[#1f1d19] truncate">{{ s.title }}</span>
            </div>
            <span class="text-[#847d72] shrink-0">{{ s.author_name }} · {{ s.status }}</span>
          </a>
        </div>
      </section>

      <div
        v-if="!data.authors.length && !data.works.length && !data.planned.length && !data.signals.length"
        class="paper-card rounded-2xl py-16 text-center text-sm text-[#847d72]"
      >
        没有找到符合条件的结果
      </div>
    </div>

    <EvidenceDrawer :item="drawerItem" @close="drawerItem = null" @updated="runSearch" />
    <WorkEditDrawer :item="editItem" @close="editItem = null" @updated="runSearch" />
  </div>
</template>
