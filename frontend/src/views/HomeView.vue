<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import {
  AlertTriangle,
  Calendar,
  ExternalLink,
  Film,
  Image as ImageIcon,
  Play,
  Radio,
  Sparkles,
} from 'lucide-vue-next'
import { api, type DiscoveryItem, type HomeResponse, type IngestItem } from '../api/client'
import EvidenceDrawer, { type DrawerPayload } from '../components/EvidenceDrawer.vue'
import WorkCard from '../components/WorkCard.vue'
import WorkEditDrawer, { type EditDrawerPayload } from '../components/WorkEditDrawer.vue'
import { useAppStore } from '../stores/app'

const app = useAppStore()
const loading = ref(true)
const home = ref<HomeResponse | null>(null)
const drawerItem = ref<DrawerPayload | null>(null)
const editItem = ref<EditDrawerPayload | null>(null)

async function loadHome() {
  try {
    home.value = await api.home()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '加载首页失败', 'error')
  } finally {
    loading.value = false
  }
}

watch(
  () => app.dataRevision,
  () => {
    void loadHome()
  },
)

onMounted(() => {
  void loadHome()
})

const pendingMatches = computed(() => {
  if (!home.value) return 0
  return home.value.attention.pending_work_suggestions + home.value.attention.pending_author_suggestions
})

const healthIssues = computed(() => {
  if (!home.value) return 0
  return home.value.attention.he_dedup_pending + home.value.attention.he_missing_count
})

function formatProgress(item: { media_type: string; progress: number; duration: number | null; page_count: number | null }) {
  if (item.media_type === 'video') {
    const m = Math.floor(item.progress / 60)
    const s = item.progress % 60
    return `${m}:${String(s).padStart(2, '0')}`
  }
  if (item.media_type === 'manga') {
    return item.page_count ? `${item.progress + 1} / ${item.page_count} 页` : `第 ${item.progress + 1} 页`
  }
  return item.media_type
}

function openEvidence(d: DiscoveryItem) {
  if (!d.match_info) return
  drawerItem.value = {
    kind: 'work',
    linkId: d.match_info.link_id,
    title: d.title,
    status: d.match_info.status || d.ownership,
    confidence: d.match_info.confidence,
    evidence: d.match_info.evidence || [],
    leftLabel: `${d.title} (${d.provider}:${d.external_id})`,
    rightLabel: d.match_info.he_title || `HE Media #${d.match_info.he_media_id}`,
    rightLink: d.match_info.he_deep_link,
  }
}

function openEditDiscovery(d: DiscoveryItem) {
  editItem.value = {
    title: d.title,
    coverUrl: d.proxy_cover_url,
    ownership: d.ownership,
    heMedia: d.match_info?.he_media_id
      ? {
          id: d.match_info.he_media_id,
          title: d.match_info.he_title || d.title,
          favorite: Boolean(d.match_info.he_favorite),
          rating: d.match_info.he_rating ?? 0,
          view_status: d.match_info.he_view_status || 'unviewed',
          tags: d.match_info.he_tags || [],
          deep_link: d.match_info.he_deep_link,
        }
      : null,
    mfGroup: d.group_id
      ? {
          group_id: d.group_id,
          first_work_id: d.work_id,
          first_provider: d.provider,
          providers: [d.provider],
          deep_link: d.mf_deep_link,
        }
      : null,
  }
}

function openEditIngest(m: IngestItem) {
  editItem.value = {
    title: m.title,
    coverUrl: m.proxy_cover_url,
    ownership: 'owned_exact',
    heMedia: {
      id: m.id,
      title: m.title,
      favorite: m.favorite,
      rating: m.rating,
      view_status: m.view_status,
      tags: m.tags || [],
      deep_link: m.deep_link,
    },
    mfGroup: null,
  }
}

async function markDiscovery(id: number, state: 'read' | 'interested' | 'ignored') {
  try {
    await api.patchMfDiscovery(id, state)
    app.notify('已更新发现状态', 'success')
    await loadHome()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '操作失败（请检查写操作授权）', 'error')
  }
}

async function toggleFavorite(id: number, current: boolean) {
  try {
    await api.patchHeMedia(id, { favorite: !current })
    app.notify(!current ? '已加入收藏' : '已取消收藏', 'success')
    await loadHome()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '操作失败（请检查写操作授权）', 'error')
  }
}
</script>

<template>
  <div class="space-y-7">
    <!-- Editorial Header + Lightweight Attention Pills -->
    <section class="flex flex-col lg:flex-row lg:items-end justify-between gap-4 pb-5 border-b border-[#e5dfd3]">
      <div>
        <div class="text-[11px] font-semibold uppercase tracking-[0.18em] text-[#c2593a]">
          Personal Media Command Center
        </div>
        <h1 class="font-display text-2xl sm:text-3xl font-semibold text-[#1f1d19] tracking-tight mt-1">
          今日工作台
        </h1>
      </div>

      <div v-if="home" class="flex flex-wrap items-center gap-2 text-xs tabular-nums">
        <RouterLink
          to="/feed?kind=discovery&unread=1"
          class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#fffdfa] border border-[#e5dfd3] hover:border-[#274338]/50 text-[#544f46] transition-colors"
        >
          <span>未读发现</span>
          <strong class="text-[#274338]">{{ home.attention.unread_discoveries }}</strong>
        </RouterLink>

        <RouterLink
          to="/feed?kind=signal"
          class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#fffdfa] border border-[#e5dfd3] hover:border-[#c2593a]/50 text-[#544f46] transition-colors"
        >
          <span>待审信号</span>
          <strong class="text-[#c2593a]">{{ home.attention.pending_signals }}</strong>
        </RouterLink>

        <RouterLink
          to="/authors"
          class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#fffdfa] border border-[#e5dfd3] hover:border-[#2b5f7a]/50 text-[#544f46] transition-colors"
        >
          <span>即将发售</span>
          <strong class="text-[#2b5f7a]">{{ home.attention.upcoming_releases }}</strong>
        </RouterLink>

        <RouterLink
          to="/settings#suggestions"
          class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#fffdfa] border border-[#e5dfd3] hover:border-[#986317]/50 text-[#544f46] transition-colors"
        >
          <span>待确认匹配</span>
          <strong class="text-[#986317]">{{ pendingMatches }}</strong>
        </RouterLink>

        <RouterLink
          to="/ai"
          class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#e9f2ee] border border-[#c4ddd2] hover:bg-[#dcebe4] text-[#274338] font-medium transition-colors"
        >
          <Sparkles class="w-3.5 h-3.5" />
          <span>统一 AI 入口</span>
        </RouterLink>

        <span class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#f1ede5] border border-[#e5dfd3] text-[#544f46]">
          <span>HE 馆藏</span>
          <strong class="text-[#1f1d19]">{{ home.attention.he_total_media }}</strong>
        </span>

        <span
          v-if="healthIssues > 0"
          class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#fbf2dd] border border-[#e7d09c] text-[#986317]"
        >
          <AlertTriangle class="w-3.5 h-3.5" />
          <span>去重 {{ home.attention.he_dedup_pending }} / 丢失 {{ home.attention.he_missing_count }}</span>
        </span>
      </div>
    </section>

    <div v-if="loading" class="py-20 text-center text-sm text-[#847d72]">正在加载工作台简报...</div>

    <!-- Main Asymmetric Briefing Workbench (2/3 Gallery + 1/3 Briefing Rail) -->
    <div v-else-if="home" class="grid grid-cols-1 xl:grid-cols-12 gap-7 items-start">
      <!-- Left 2/3 Main Visual Gallery -->
      <div class="xl:col-span-8 space-y-8">
        <!-- Continue Reading / Watching -->
        <section v-if="home.continue_items.length" class="space-y-3.5">
          <div class="flex items-center justify-between">
            <h2 class="font-display text-lg font-semibold text-[#1f1d19] flex items-center gap-2">
              <Play class="w-4 h-4 text-[#274338]" />
              <span>继续阅读 / 继续观看</span>
            </h2>
            <a
              :href="home.public_urls.he_manager"
              target="_blank"
              class="text-xs text-[#544f46] hover:text-[#274338] inline-flex items-center gap-1"
            >
              <span>打开 HE Manager</span>
              <ExternalLink class="w-3 h-3" />
            </a>
          </div>

          <div class="grid grid-cols-2 sm:grid-cols-3 2xl:grid-cols-4 gap-4">
            <a
              v-for="item in home.continue_items.slice(0, 8)"
              :key="item.id"
              :href="item.deep_link"
              target="_blank"
              class="group paper-card paper-card-hover rounded-2xl overflow-hidden flex flex-col"
            >
              <div class="relative aspect-[3/4] bg-[#efeae0] overflow-hidden">
                <img
                  v-if="item.proxy_cover_url"
                  :src="item.proxy_cover_url"
                  loading="lazy"
                  class="w-full h-full object-cover group-hover:scale-[1.03] transition-transform duration-300"
                />
                <div v-else class="w-full h-full flex items-center justify-center text-[#a39b8e]">
                  <Film v-if="item.media_type === 'video'" class="w-8 h-8" />
                  <ImageIcon v-else class="w-8 h-8" />
                </div>
                <span class="absolute top-2.5 left-2.5 px-2 py-0.5 rounded-md text-[10px] font-semibold uppercase bg-[#fffdfa]/92 text-[#1f1d19] border border-[#e5dfd3]">
                  {{ item.media_type }}
                </span>
                <div
                  v-if="item.progress_percent !== null"
                  class="absolute inset-x-0 bottom-0 h-1.5 bg-[#e5dfd3]/90"
                >
                  <div
                    class="h-full bg-[#274338]"
                    :style="{ width: `${Math.round(item.progress_percent)}%` }"
                  ></div>
                </div>
              </div>
              <div class="p-3 flex-1 flex flex-col justify-between gap-1">
                <div class="text-xs font-semibold text-[#1f1d19] line-clamp-2 leading-snug">
                  {{ item.title }}
                </div>
                <div class="flex items-center justify-between gap-2 text-[11px] text-[#847d72] tabular-nums pt-0.5">
                  <span class="truncate">{{ formatProgress(item) }}</span>
                  <span class="text-[#274338] font-medium opacity-0 group-hover:opacity-100 transition-opacity shrink-0">继续 →</span>
                </div>
              </div>
            </a>
          </div>
        </section>

        <!-- Recent Discoveries Gallery -->
        <section class="space-y-3.5">
          <div class="flex items-center justify-between">
            <h2 class="font-display text-lg font-semibold text-[#1f1d19] flex items-center gap-2">
              <Sparkles class="w-4 h-4 text-[#c2593a]" />
              <span>最近发现 · MangaFinder</span>
            </h2>
            <RouterLink to="/feed?kind=discovery" class="text-xs text-[#544f46] hover:text-[#274338] font-medium">
              查看全部 →
            </RouterLink>
          </div>

          <div
            v-if="!home.recent_discoveries.length"
            class="paper-card rounded-2xl py-12 text-center text-xs text-[#847d72]"
          >
            暂无发现记录，等待首次同步
          </div>

          <div v-else class="grid grid-cols-2 sm:grid-cols-3 2xl:grid-cols-4 gap-4">
            <WorkCard
              v-for="d in home.recent_discoveries.slice(0, 8)"
              :key="d.id"
              mode="grid"
              :title="d.title"
              :author-name="d.author_name"
              :author-link-to="d.unified_author_id ? `/authors/${d.unified_author_id}` : null"
              :subtitle="`${d.provider}:${d.external_id}`"
              :cover-url="d.proxy_cover_url"
              :ownership="d.ownership"
              :is-missing="d.match_info?.he_is_missing"
              :primary-href="d.match_info?.he_deep_link || null"
              primary-label="在 HE 打开"
              :secondary-href="d.mf_deep_link"
              :has-evidence="Boolean(d.match_info)"
              :editable="true"
              :show-discovery-actions="home.writes.mangafinder_enabled"
              @evidence="openEvidence(d)"
              @edit="openEditDiscovery(d)"
              @discovery-action="(st) => markDiscovery(d.id, st)"
            />
          </div>
        </section>

        <!-- Recent Ingests Gallery -->
        <section class="space-y-3.5">
          <div class="flex items-center justify-between">
            <h2 class="font-display text-lg font-semibold text-[#1f1d19] flex items-center gap-2">
              <Film class="w-4 h-4 text-[#274338]" />
              <span>最近入库 · HE Manager</span>
            </h2>
            <a
              :href="home.public_urls.he_manager"
              target="_blank"
              class="text-xs text-[#544f46] hover:text-[#274338] font-medium inline-flex items-center gap-1"
            >
              <span>打开馆藏</span>
              <ExternalLink class="w-3 h-3" />
            </a>
          </div>

          <div
            v-if="!home.recent_ingests.length"
            class="paper-card rounded-2xl py-12 text-center text-xs text-[#847d72]"
          >
            尚未同步 HE Manager 馆藏（请在「设置」配置账号或触发同步）
          </div>

          <div v-else class="grid grid-cols-2 sm:grid-cols-3 2xl:grid-cols-4 gap-4">
            <WorkCard
              v-for="m in home.recent_ingests.slice(0, 8)"
              :key="m.id"
              mode="grid"
              :title="m.title"
              :author-name="m.artist || undefined"
              :subtitle="
                [
                  m.page_count ? `${m.page_count} 页` : null,
                  m.source_site || null,
                ]
                  .filter(Boolean)
                  .join(' · ')
              "
              :cover-url="m.proxy_cover_url"
              :media-badge="m.media_type"
              :is-missing="m.is_missing"
              :duplicate-status="m.duplicate_status"
              :primary-href="m.deep_link"
              primary-label="立即打开"
              :editable="true"
              :show-favorite="home.writes.he_manager_enabled"
              :favorite="m.favorite"
              @edit="openEditIngest(m)"
              @toggle-favorite="toggleFavorite(m.id, m.favorite)"
            />
          </div>
        </section>
      </div>

      <!-- Right 1/3 Briefing Rail -->
      <aside class="xl:col-span-4 space-y-5">
        <!-- Upcoming Releases -->
        <section class="paper-card rounded-2xl p-5 space-y-3.5">
          <div class="flex items-center justify-between">
            <h2 class="font-display text-base font-semibold text-[#1f1d19] flex items-center gap-2">
              <Calendar class="w-4 h-4 text-[#2b5f7a]" />
              <span>即将发售 / 展会日程</span>
            </h2>
            <RouterLink to="/authors" class="text-xs text-[#847d72] hover:text-[#274338]">
              作者表 →
            </RouterLink>
          </div>

          <div v-if="!home.upcoming_releases.length" class="py-6 text-center text-xs text-[#847d72]">
            暂无即将发售企划
          </div>

          <div v-else class="divide-y divide-[#efeae0]">
            <div
              v-for="pr in home.upcoming_releases.slice(0, 7)"
              :key="pr.id"
              class="py-2.5 first:pt-0 last:pb-0 flex items-start justify-between gap-3 text-xs"
            >
              <div class="min-w-0">
                <div class="font-medium text-[#1f1d19] line-clamp-1">{{ pr.title }}</div>
                <div class="text-[#847d72] mt-0.5 truncate">
                  <RouterLink
                    v-if="pr.unified_author_id"
                    :to="`/authors/${pr.unified_author_id}`"
                    class="text-[#274338] font-medium hover:underline"
                  >
                    {{ pr.author_name }}
                  </RouterLink>
                  <span v-else>{{ pr.author_name }}</span>
                  <span v-if="pr.event_code"> · {{ pr.event_code }}</span>
                  <span v-if="pr.booth"> · {{ pr.booth }}</span>
                </div>
              </div>
              <span class="px-2 py-0.5 rounded-md bg-[#e9f2f7] text-[#2b5f7a] font-medium tabular-nums shrink-0 text-[11px]">
                {{ pr.release_date || '待定' }}
              </span>
            </div>
          </div>
        </section>

        <!-- Important Feed -->
        <section class="paper-card rounded-2xl p-5 space-y-3.5">
          <div class="flex items-center justify-between">
            <h2 class="font-display text-base font-semibold text-[#1f1d19] flex items-center gap-2">
              <Radio class="w-4 h-4 text-[#c2593a]" />
              <span>重要动态</span>
            </h2>
            <RouterLink to="/feed" class="text-xs text-[#274338] font-medium hover:underline">
              全部动态 →
            </RouterLink>
          </div>

          <div v-if="!home.important_feed.length" class="py-6 text-center text-xs text-[#847d72]">
            暂无动态
          </div>

          <div v-else class="divide-y divide-[#efeae0]">
            <div
              v-for="f in home.important_feed.slice(0, 7)"
              :key="f.id"
              class="py-2.5 first:pt-0 last:pb-0 space-y-1 text-xs"
            >
              <div class="flex items-center justify-between gap-2">
                <span class="font-medium text-[#1f1d19] line-clamp-1">{{ f.title }}</span>
                <span
                  class="px-1.5 py-0.5 rounded text-[10px] font-medium shrink-0"
                  :class="
                    f.source === 'he_manager'
                      ? 'bg-[#e9f2ee] text-[#274338]'
                      : 'bg-[#faeae4] text-[#c2593a]'
                  "
                >
                  {{ f.source === 'he_manager' ? 'HE' : 'MF' }}
                </span>
              </div>
              <div class="text-[#847d72] line-clamp-2 leading-relaxed">{{ f.summary }}</div>
            </div>
          </div>
        </section>

        <!-- Source Sync Summary -->
        <section class="rounded-2xl bg-[#f1ede5]/75 border border-[#e5dfd3] p-4 space-y-2.5 text-xs">
          <div class="flex items-center justify-between">
            <span class="font-semibold text-[#544f46]">数据同步状态</span>
            <RouterLink to="/settings" class="text-[#274338] hover:underline">管理设置</RouterLink>
          </div>
          <div v-for="s in home.sources" :key="s.source" class="flex items-center justify-between text-[#544f46]">
            <span>{{ s.source === 'he_manager' ? 'HE Manager' : 'MangaFinder' }}</span>
            <span class="tabular-nums text-[#847d72]">
              {{ s.last_success_at ? s.last_success_at.slice(5, 16).replace('T', ' ') : s.status }}
            </span>
          </div>
        </section>
      </aside>
    </div>

    <EvidenceDrawer :item="drawerItem" @close="drawerItem = null" @updated="loadHome" />
    <WorkEditDrawer :item="editItem" @close="editItem = null" @updated="loadHome" />
  </div>
</template>
