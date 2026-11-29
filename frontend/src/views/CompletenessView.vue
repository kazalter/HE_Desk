<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import { AlertTriangle, CheckCircle2, LayoutGrid, Link2, List, Search, X } from 'lucide-vue-next'
import {
  api,
  type CompletenessOverviewResponse,
  type CompletenessWorkItem,
  type HeMediaPickerItem,
} from '../api/client'
import EvidenceDrawer, { type DrawerPayload } from '../components/EvidenceDrawer.vue'
import WorkCard from '../components/WorkCard.vue'
import WorkEditDrawer, { type EditDrawerPayload } from '../components/WorkEditDrawer.vue'
import { useAppStore } from '../stores/app'

const app = useAppStore()
const loading = ref(true)
const overview = ref<CompletenessOverviewResponse | null>(null)
const activeTab = ref<'missing' | 'probable' | 'owned' | 'disk_missing' | 'duplicate'>('missing')
const selectedAuthorId = ref<number | undefined>(undefined)
const q = ref('')
const viewMode = ref<'grid' | 'list'>('grid')
const works = ref<CompletenessWorkItem[]>([])
const worksTotal = ref(0)
const loadingWorks = ref(false)

const drawerItem = ref<DrawerPayload | null>(null)
const editItem = ref<EditDrawerPayload | null>(null)

// Manual work link modal
const linkingWork = ref<CompletenessWorkItem | null>(null)
const mediaSearchQuery = ref('')
const mediaSearchResults = ref<HeMediaPickerItem[]>([])

async function loadOverview() {
  try {
    overview.value = await api.completenessOverview()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '加载完整度统计失败', 'error')
  } finally {
    loading.value = false
  }
}

async function loadWorks() {
  loadingWorks.value = true
  try {
    const res = await api.completenessWorks({
      status: activeTab.value,
      author_id: selectedAuthorId.value,
      q: q.value.trim() || undefined,
      limit: 60,
    })
    works.value = res.items
    worksTotal.value = res.total
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '加载作品列表失败', 'error')
  } finally {
    loadingWorks.value = false
  }
}

let timer: ReturnType<typeof setTimeout> | null = null
watch(q, () => {
  if (timer) clearTimeout(timer)
  timer = setTimeout(() => void loadWorks(), 180)
})

watch([activeTab, selectedAuthorId], () => {
  void loadWorks()
})

watch(
  () => app.dataRevision,
  () => {
    void loadOverview()
    void loadWorks()
  },
)

onMounted(() => {
  void loadOverview()
  void loadWorks()
})

function openEvidence(w: CompletenessWorkItem) {
  if (!w.he_media?.link_id) return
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

function openEdit(w: CompletenessWorkItem) {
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
          first_work_id: w.first_work_id,
          first_provider: w.first_provider,
          providers: w.providers,
          edition_count: w.edition_count,
          deep_link: w.mf_deep_link,
        }
      : null,
  }
}

async function openManualLinker(w: CompletenessWorkItem) {
  linkingWork.value = w
  mediaSearchQuery.value = w.title.slice(0, 20)
  const res = await api.heMediaSearchPicker(mediaSearchQuery.value)
  mediaSearchResults.value = res.items
}

async function searchHeMedia() {
  const res = await api.heMediaSearchPicker(mediaSearchQuery.value)
  mediaSearchResults.value = res.items
}

async function bindHeMedia(heMediaId: number) {
  if (!linkingWork.value?.mf_group_id) return
  try {
    await api.manualWorkLink(linkingWork.value.mf_group_id, heMediaId)
    app.notify('已手动关联馆藏作品', 'success')
    linkingWork.value = null
    await Promise.all([loadOverview(), loadWorks()])
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '关联失败', 'error')
  }
}

async function toggleFav(id: number, current: boolean) {
  try {
    await api.patchHeMedia(id, { favorite: !current })
    app.notify(!current ? '已加入收藏' : '已取消收藏', 'success')
    await loadWorks()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '操作失败', 'error')
  }
}
</script>

<template>
  <div class="space-y-6">
    <!-- Header -->
    <div class="flex flex-col md:flex-row md:items-end justify-between gap-4 pb-5 border-b border-[#e5dfd3]">
      <div>
        <div class="text-[11px] font-semibold uppercase tracking-[0.18em] text-[#c2593a]">
          Collection Completeness & Health
        </div>
        <h1 class="font-display text-2xl sm:text-3xl font-semibold text-[#1f1d19] tracking-tight mt-1">
          收藏完整度与馆藏健康
        </h1>
        <p class="text-xs text-[#847d72] mt-1">
          按作者识别已拥有、待确认、缺失作品，并交叉巡检磁盘丢失与疑似重复项
        </p>
      </div>

      <div v-if="overview" class="flex flex-wrap items-center gap-2 text-xs tabular-nums">
        <span class="px-3 py-1.5 rounded-full bg-[#e9f2ee] border border-[#c4ddd2] text-[#274338] font-medium">
          完整度 {{ Math.round(overview.summary.ratio * 100) }}%（{{ overview.summary.owned_exact }}/{{ overview.summary.total_mf_groups }}）
        </span>
        <span class="px-3 py-1.5 rounded-full bg-[#faeae4] border border-[#ecc3b6] text-[#c2593a] font-medium">
          缺失 {{ overview.summary.missing }}
        </span>
        <span
          v-if="overview.summary.he_missing_files + overview.summary.he_suspected_duplicates > 0"
          class="inline-flex items-center gap-1 px-3 py-1.5 rounded-full bg-[#fbf2dd] border border-[#e7d09c] text-[#986317]"
        >
          <AlertTriangle class="w-3.5 h-3.5" />
          <span>丢失 {{ overview.summary.he_missing_files }} · 重复 {{ overview.summary.he_suspected_duplicates }}</span>
        </span>
      </div>
    </div>

    <div v-if="loading" class="py-16 text-center text-sm text-[#847d72]">正在统计收藏完整度...</div>

    <template v-else-if="overview">
      <!-- Author Completeness Leaderboard -->
      <section class="space-y-3">
        <div class="flex items-center justify-between">
          <h2 class="font-display text-base font-semibold text-[#1f1d19] flex items-center gap-2">
            <CheckCircle2 class="w-4 h-4 text-[#274338]" />
            <span>作者补全进度（点击筛选）</span>
          </h2>
          <button
            v-if="selectedAuthorId !== undefined"
            @click="selectedAuthorId = undefined"
            class="text-xs text-[#c2593a] hover:underline cursor-pointer"
          >
            清除作者筛选
          </button>
        </div>

        <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
          <button
            v-for="a in overview.authors"
            :key="a.mf_author_id"
            @click="selectedAuthorId = selectedAuthorId === a.mf_author_id ? undefined : a.mf_author_id"
            class="paper-card rounded-2xl p-3.5 text-left transition-all cursor-pointer"
            :class="
              selectedAuthorId === a.mf_author_id
                ? 'border-[#274338] ring-2 ring-[#274338]/15'
                : 'hover:border-[#d3cab9]'
            "
          >
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-2.5 min-w-0">
                <img
                  v-if="a.proxy_avatar_url"
                  :src="a.proxy_avatar_url"
                  class="w-9 h-9 rounded-full object-cover bg-[#efeae0] shrink-0"
                />
                <div class="min-w-0">
                  <div class="text-sm font-semibold text-[#1f1d19] truncate">{{ a.name }}</div>
                  <div class="text-[11px] text-[#847d72] tabular-nums">
                    已拥有 {{ a.owned_exact }} · 缺失 <span class="text-[#c2593a] font-medium">{{ a.missing }}</span>
                  </div>
                </div>
              </div>
              <span class="text-xs font-semibold text-[#274338] tabular-nums">
                {{ Math.round(a.ratio * 100) }}%
              </span>
            </div>
            <div class="h-1.5 rounded-full bg-[#ebe5d9] overflow-hidden mt-3">
              <div class="h-full bg-[#274338] rounded-full" :style="{ width: `${Math.round(a.ratio * 100)}%` }"></div>
            </div>
            <div v-if="a.unified_author_id" class="mt-2 flex justify-end">
              <RouterLink
                :to="`/authors/${a.unified_author_id}`"
                @click.stop
                class="text-[11px] text-[#274338] hover:underline"
              >
                打开作者主页 →
              </RouterLink>
            </div>
          </button>
        </div>
      </section>

      <!-- Works Filter Bar -->
      <section class="space-y-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div class="flex flex-wrap items-center gap-1 bg-[#f1ede5] p-1 rounded-xl border border-[#e5dfd3] text-xs">
            <button
              v-for="t in [
                { k: 'missing', l: `缺失作品 (${overview.summary.missing})` },
                { k: 'probable', l: `待确认匹配 (${overview.summary.owned_probable})` },
                { k: 'owned', l: `已拥有 (${overview.summary.owned_exact})` },
                { k: 'disk_missing', l: `磁盘丢失 (${overview.summary.he_missing_files})` },
                { k: 'duplicate', l: `疑似重复 (${overview.summary.he_suspected_duplicates})` },
              ]"
              :key="t.k"
              @click="activeTab = t.k as typeof activeTab"
              class="px-3 py-1.5 rounded-lg transition-colors cursor-pointer"
              :class="
                activeTab === t.k
                  ? 'bg-[#fffdfa] text-[#274338] font-semibold shadow-xs border border-[#e5dfd3]'
                  : 'text-[#544f46] hover:text-[#1f1d19]'
              "
            >
              {{ t.l }}
            </button>
          </div>

          <div class="flex items-center gap-2">
            <div class="relative">
              <Search class="w-3.5 h-3.5 text-[#847d72] absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                v-model="q"
                placeholder="筛选标题或作者..."
                class="pl-8 pr-3 py-1.5 rounded-xl bg-[#fffdfa] border border-[#dcd5c7] text-xs text-[#1f1d19]"
              />
            </div>

            <div class="flex items-center gap-1 bg-[#f1ede5] p-1 rounded-xl border border-[#e5dfd3] text-xs">
              <button
                @click="viewMode = 'grid'"
                class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg cursor-pointer"
                :class="viewMode === 'grid' ? 'bg-[#fffdfa] text-[#274338] font-medium shadow-xs' : 'text-[#544f46]'"
              >
                <LayoutGrid class="w-3.5 h-3.5" />
                <span>画廊</span>
              </button>
              <button
                @click="viewMode = 'list'"
                class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg cursor-pointer"
                :class="viewMode === 'list' ? 'bg-[#fffdfa] text-[#274338] font-medium shadow-xs' : 'text-[#544f46]'"
              >
                <List class="w-3.5 h-3.5" />
                <span>列表</span>
              </button>
            </div>
          </div>
        </div>

        <div class="text-xs text-[#847d72] tabular-nums">
          当前筛选共 {{ worksTotal }} 项（展示前 {{ works.length }} 项）
        </div>

        <div v-if="loadingWorks" class="py-12 text-center text-sm text-[#847d72]">正在加载作品...</div>

        <div
          v-else-if="!works.length"
          class="paper-card rounded-2xl py-12 text-center text-xs text-[#847d72]"
        >
          该分类下暂无作品
        </div>

        <div
          v-else
          :class="
            viewMode === 'grid'
              ? 'grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-4'
              : 'grid grid-cols-1 md:grid-cols-2 gap-3'
          "
        >
          <div v-for="(w, idx) in works" :key="idx" class="flex flex-col gap-1.5">
            <WorkCard
              :mode="viewMode"
              :title="w.title"
              :author-name="w.author_names.join(', ') || undefined"
              :subtitle="w.providers.join(', ')"
              :cover-url="w.proxy_cover_url"
              :ownership="w.ownership"
              :is-missing="w.he_media?.is_missing"
              :duplicate-status="w.he_media?.duplicate_status"
              :primary-href="w.he_media?.deep_link || null"
              primary-label="在 HE 打开"
              :secondary-href="w.mf_deep_link || null"
              :has-evidence="Boolean(w.he_media?.link_id)"
              :editable="true"
              :show-favorite="Boolean(w.he_media?.id && app.writes.he_manager_enabled)"
              :favorite="Boolean(w.he_media?.favorite)"
              @evidence="openEvidence(w)"
              @edit="openEdit(w)"
              @toggle-favorite="w.he_media?.id && toggleFav(w.he_media.id, Boolean(w.he_media.favorite))"
            />
            <button
              v-if="w.mf_group_id && w.ownership === 'missing'"
              @click="openManualLinker(w)"
              class="inline-flex items-center justify-center gap-1 py-1 rounded-lg bg-[#f1ede5] hover:bg-[#ebe5d9] border border-[#e5dfd3] text-[11px] text-[#544f46] cursor-pointer"
            >
              <Link2 class="w-3 h-3" />
              <span>关联已有 HE 馆藏</span>
            </button>
          </div>
        </div>
      </section>
    </template>

    <!-- Manual Work Link Modal -->
    <Teleport to="body">
      <div
        v-if="linkingWork"
        class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-[#1f1d19]/30 backdrop-blur-xs"
        @click.self="linkingWork = null"
      >
        <div class="w-full max-w-xl paper-card rounded-2xl overflow-hidden shadow-2xl">
          <div class="px-5 py-4 border-b border-[#e5dfd3] flex items-center justify-between bg-[#faf8f4]">
            <div class="min-w-0 pr-3">
              <div class="text-[11px] text-[#847d72]">手动关联已有馆藏</div>
              <div class="font-display text-base font-semibold text-[#1f1d19] truncate">{{ linkingWork.title }}</div>
            </div>
            <button @click="linkingWork = null" class="p-1 rounded-lg text-[#847d72] hover:text-[#1f1d19] cursor-pointer">
              <X class="w-4 h-4" />
            </button>
          </div>
          <div class="p-4 space-y-3">
            <form @submit.prevent="searchHeMedia" class="flex gap-2">
              <input
                v-model="mediaSearchQuery"
                placeholder="搜索 HE Manager 本地馆藏标题或作者..."
                class="flex-1 px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-xs text-[#1f1d19]"
              />
              <button type="submit" class="px-4 py-2 rounded-xl bg-[#274338] text-white text-xs cursor-pointer">
                搜索
              </button>
            </form>
            <div class="max-h-80 overflow-y-auto space-y-2">
              <div
                v-for="m in mediaSearchResults"
                :key="m.id"
                class="flex items-center justify-between gap-3 p-2.5 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3] text-xs"
              >
                <div class="flex items-center gap-2.5 min-w-0">
                  <img v-if="m.proxy_cover_url" :src="m.proxy_cover_url" class="w-9 h-12 rounded object-cover shrink-0" />
                  <div class="min-w-0">
                    <div class="font-medium text-[#1f1d19] truncate">{{ m.title }}</div>
                    <div class="text-[#847d72]">{{ m.media_type }} · {{ m.artist || '未知' }} · {{ m.page_count || '-' }} 页</div>
                  </div>
                </div>
                <button
                  @click="bindHeMedia(m.id)"
                  class="px-3 py-1.5 rounded-lg bg-[#274338] text-white text-xs shrink-0 cursor-pointer"
                >
                  绑定
                </button>
              </div>
              <div v-if="!mediaSearchResults.length" class="py-6 text-center text-xs text-[#847d72]">
                无匹配 HE 馆藏
              </div>
            </div>
          </div>
        </div>
      </div>
    </Teleport>

    <EvidenceDrawer :item="drawerItem" @close="drawerItem = null" @updated="() => { loadOverview(); loadWorks(); }" />
    <WorkEditDrawer :item="editItem" @close="editItem = null" @updated="() => { loadOverview(); loadWorks(); }" />
  </div>
</template>
