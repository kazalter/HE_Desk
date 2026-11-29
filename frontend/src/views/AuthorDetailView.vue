<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import {
  ArrowLeft,
  Check,
  ExternalLink,
  LayoutGrid,
  Link2,
  List,
  Pencil,
  Radio,
  RefreshCw,
  Sparkles,
  User,
  X,
} from 'lucide-vue-next'
import { api, type AuthorDetailResponse, type AuthorWorkGroupItem } from '../api/client'
import EvidenceDrawer, { type DrawerPayload } from '../components/EvidenceDrawer.vue'
import WorkCard from '../components/WorkCard.vue'
import WorkEditDrawer, { type EditDrawerPayload } from '../components/WorkEditDrawer.vue'
import { useAppStore } from '../stores/app'

const route = useRoute()
const app = useAppStore()

const loading = ref(true)
const detail = ref<AuthorDetailResponse | null>(null)
const activeTab = ref<'all' | 'owned' | 'probable' | 'missing' | 'planned' | 'he_other'>('all')
const viewMode = ref<'grid' | 'list'>('grid')
const drawerItem = ref<DrawerPayload | null>(null)
const editItem = ref<EditDrawerPayload | null>(null)

// Inline Author Profile Editor
const showEditAuthor = ref(false)
const editAliasesText = ref('')
const editCirclesText = ref('')
const editIdentityNote = ref('')
const savingAuthor = ref(false)

// Manual link picker
const showManualLink = ref(false)
const creatorQuery = ref('')
const creatorOptions = ref<
  Array<{ creator_key: string; kind: string; screen_name: string | null; display_name: string | null; media_count: number }>
>([])
const selectedCreatorKey = ref('')

const authorId = computed(() => Number(route.params.id))

async function loadDetail() {
  loading.value = true
  try {
    detail.value = await api.authorDetail(authorId.value)
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '加载作者档案失败', 'error')
  } finally {
    loading.value = false
  }
}

watch([authorId, () => app.dataRevision], () => {
  void loadDetail()
})

onMounted(() => {
  void loadDetail()
})

const filteredWorks = computed(() => {
  if (!detail.value) return []
  return detail.value.works.filter((w) => {
    if (activeTab.value === 'owned') return w.ownership === 'owned_exact'
    if (activeTab.value === 'probable') return w.ownership === 'owned_probable'
    if (activeTab.value === 'missing') return w.ownership === 'missing'
    return true
  })
})

function openWorkEvidence(w: AuthorWorkGroupItem) {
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

function openWorkEdit(w: AuthorWorkGroupItem) {
  const firstSrc = w.sources?.[0]
  editItem.value = {
    title: w.title,
    coverUrl: w.proxy_cover_url,
    ownership: w.ownership,
    heMedia: w.he_media?.id
      ? {
          id: w.he_media.id,
          title: w.he_media.title || w.title,
          favorite: Boolean(w.he_media.he_favorite ?? w.he_media.favorite),
          rating: w.he_media.he_rating ?? w.he_media.rating ?? 0,
          view_status: w.he_media.he_view_status || w.he_media.view_status || 'unviewed',
          tags: w.he_media.tags || [],
          deep_link: w.he_media.he_deep_link || w.he_media.deep_link,
        }
      : null,
    mfGroup: {
      group_id: w.mf_group_id,
      first_work_id: firstSrc?.work_id ?? null,
      first_provider: firstSrc?.provider ?? null,
      providers: w.providers,
      edition_count: w.edition_count,
      deep_link: w.mf_deep_link,
    },
  }
}

function openAuthorProfileEditor() {
  if (!detail.value) return
  editAliasesText.value = detail.value.author.aliases.join(', ')
  editCirclesText.value = detail.value.author.circle_names.join(', ')
  editIdentityNote.value = detail.value.author.identity_note || ''
  showEditAuthor.value = !showEditAuthor.value
}

async function saveAuthorProfile() {
  if (!detail.value?.author.mf_author_id) return
  savingAuthor.value = true
  try {
    const aliases = editAliasesText.value
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean)
    const circle_names = editCirclesText.value
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean)
    await api.patchMfAuthor(detail.value.author.mf_author_id, {
      aliases,
      circle_names,
      identity_note: editIdentityNote.value.trim(),
    })
    app.notify('已更新作者资料', 'success')
    showEditAuthor.value = false
    await loadDetail()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '更新作者资料失败', 'error')
  } finally {
    savingAuthor.value = false
  }
}

async function handleAuthorLinkDecision(linkId: number, decision: 'confirm' | 'reject') {
  try {
    if (decision === 'confirm') await api.confirmAuthorLink(linkId)
    else await api.rejectAuthorLink(linkId)
    app.notify(decision === 'confirm' ? '已确认作者关联' : '已解除作者关联', 'success')
    await loadDetail()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '操作失败', 'error')
  }
}

async function openManualLinker() {
  showManualLink.value = !showManualLink.value
  if (showManualLink.value) {
    const res = await api.heCreatorsPicker(creatorQuery.value)
    creatorOptions.value = res.creators
  }
}

async function searchCreators() {
  const res = await api.heCreatorsPicker(creatorQuery.value)
  creatorOptions.value = res.creators
}

async function submitManualLink() {
  if (!selectedCreatorKey.value || !detail.value) return
  try {
    await api.manualAuthorLink(detail.value.author.id, selectedCreatorKey.value)
    app.notify('已建立手动关联并重算匹配', 'success')
    showManualLink.value = false
    selectedCreatorKey.value = ''
    await loadDetail()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '手动关联失败', 'error')
  }
}

async function triggerRefresh() {
  if (!detail.value?.author.mf_author_id) return
  try {
    await api.refreshMfAuthor(detail.value.author.mf_author_id)
    app.notify('已提交 MangaFinder 作品抓取任务', 'success')
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '刷新失败（请检查写操作授权）', 'error')
  }
}

async function toggleFav(id: number, current: boolean) {
  try {
    await api.patchHeMedia(id, { favorite: !current })
    app.notify(!current ? '已收藏' : '已取消收藏', 'success')
    await loadDetail()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '操作失败', 'error')
  }
}

async function reviewSignal(id: number, decision: 'confirm' | 'reject') {
  try {
    await api.reviewMfSignal(id, decision)
    app.notify('已审核新刊信号', 'success')
    await loadDetail()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '操作失败', 'error')
  }
}
</script>

<template>
  <div class="space-y-6">
    <div>
      <RouterLink to="/authors" class="inline-flex items-center gap-1.5 text-xs text-[#544f46] hover:text-[#274338] font-medium">
        <ArrowLeft class="w-3.5 h-3.5" />
        <span>返回作者目录</span>
      </RouterLink>
    </div>

    <div v-if="loading" class="py-16 text-center text-sm text-[#847d72]">正在加载作者统一档案...</div>

    <template v-else-if="detail">
      <!-- Author Hero Card -->
      <section class="paper-card rounded-2xl p-6 flex flex-col lg:flex-row lg:items-center justify-between gap-6">
        <div class="flex items-start gap-4">
          <img
            v-if="detail.author.proxy_avatar_url"
            :src="detail.author.proxy_avatar_url"
            class="w-18 h-18 rounded-full object-cover bg-[#efeae0] border border-[#e5dfd3] shrink-0"
          />
          <div v-else class="w-18 h-18 rounded-full bg-[#efeae0] flex items-center justify-center text-[#847d72] shrink-0">
            <User class="w-7 h-7" />
          </div>

          <div class="space-y-2 min-w-0">
            <div class="flex flex-wrap items-center gap-2.5">
              <h1 class="font-display text-2xl font-semibold text-[#1f1d19]">{{ detail.author.canonical_name }}</h1>
              <span v-if="detail.author.x_handle" class="text-xs px-2.5 py-0.5 rounded-full bg-[#e9f2f7] text-[#2b5f7a] border border-[#c5dce8]">
                @{{ detail.author.x_handle }}
              </span>
            </div>

            <div class="flex flex-wrap items-center gap-2 text-xs text-[#847d72]">
              <span v-if="detail.author.aliases.length">别名: {{ detail.author.aliases.join(' / ') }}</span>
              <span v-if="detail.author.circle_names.length">· 社团: {{ detail.author.circle_names.join(' / ') }}</span>
            </div>

            <div class="flex flex-wrap items-center gap-2 pt-1">
              <a
                v-if="detail.author.mf_deep_link"
                :href="detail.author.mf_deep_link"
                target="_blank"
                class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#f1ede5] hover:bg-[#ebe5d9] text-xs font-medium text-[#1f1d19] border border-[#e0d9cb]"
              >
                <span>在 MangaFinder 查看</span>
                <ExternalLink class="w-3 h-3" />
              </a>
              <button
                v-if="detail.author.mf_author_id && app.writes.mangafinder_enabled"
                @click="triggerRefresh"
                class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#e9f2ee] hover:bg-[#dcebe4] text-xs font-medium text-[#274338] border border-[#c4ddd2] cursor-pointer"
              >
                <RefreshCw class="w-3 h-3" />
                <span>刷新抓取</span>
              </button>
              <button
                @click="openManualLinker"
                class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#fffdfa] hover:bg-[#f1ede5] text-xs text-[#544f46] border border-[#dcd5c7] cursor-pointer"
              >
                <Link2 class="w-3 h-3" />
                <span>关联 HE 创作者</span>
              </button>
              <button
                v-if="detail.author.mf_author_id && app.writes.mangafinder_enabled"
                @click="openAuthorProfileEditor"
                class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#fffdfa] hover:bg-[#f1ede5] text-xs text-[#544f46] border border-[#dcd5c7] cursor-pointer"
              >
                <Pencil class="w-3 h-3" />
                <span>编辑作者资料</span>
              </button>
            </div>
          </div>
        </div>

        <!-- Completeness Stats -->
        <div class="grid grid-cols-4 gap-4 bg-[#f4f0e8] border border-[#e5dfd3] rounded-2xl p-4 text-center shrink-0 tabular-nums">
          <div>
            <div class="text-[11px] text-[#847d72]">已知作品</div>
            <div class="text-xl font-semibold text-[#1f1d19] mt-0.5">{{ detail.completeness.total_mf_groups }}</div>
          </div>
          <div>
            <div class="text-[11px] text-[#847d72]">已拥有</div>
            <div class="text-xl font-semibold text-[#274338] mt-0.5">{{ detail.completeness.owned_exact }}</div>
          </div>
          <div>
            <div class="text-[11px] text-[#847d72]">缺失</div>
            <div class="text-xl font-semibold text-[#c2593a] mt-0.5">{{ detail.completeness.missing }}</div>
          </div>
          <div>
            <div class="text-[11px] text-[#847d72]">完整度</div>
            <div class="text-xl font-semibold text-[#274338] mt-0.5">{{ Math.round(detail.completeness.ratio * 100) }}%</div>
          </div>
        </div>
      </section>

      <!-- Manual Author Link Panel -->
      <section v-if="showManualLink" class="paper-card rounded-2xl border-[#274338]/40 p-4 space-y-3">
        <div class="text-xs font-semibold text-[#274338]">手动绑定 HE Manager 创作者到 {{ detail.author.canonical_name }}</div>
        <div class="flex flex-wrap gap-2">
          <input
            v-model="creatorQuery"
            @input="searchCreators"
            placeholder="搜索 HE Creator Key / 名称..."
            class="px-3 py-1.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-xs text-[#1f1d19]"
          />
          <select
            v-model="selectedCreatorKey"
            class="flex-1 min-w-52 px-3 py-1.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-xs text-[#1f1d19]"
          >
            <option value="">选择 HE Manager 创作者...</option>
            <option v-for="c in creatorOptions" :key="c.creator_key" :value="c.creator_key">
              {{ c.creator_key }} — {{ c.display_name || c.screen_name }} ({{ c.media_count }} 项)
            </option>
          </select>
          <button
            @click="submitManualLink"
            :disabled="!selectedCreatorKey"
            class="px-4 py-1.5 rounded-xl bg-[#274338] hover:bg-[#1d332a] disabled:opacity-50 text-xs font-medium text-white cursor-pointer"
          >
            确认关联
          </button>
        </div>
      </section>

      <!-- Inline Author Profile Editor -->
      <section v-if="showEditAuthor" class="paper-card rounded-2xl border-[#274338]/40 p-4 space-y-3">
        <div class="text-xs font-semibold text-[#274338]">编辑 MangaFinder 作者资料（逗号分隔多个别名/社团）</div>
        <div class="grid grid-cols-1 md:grid-cols-2 gap-3 text-xs">
          <div>
            <label class="block text-[#544f46] mb-1">别名</label>
            <input v-model="editAliasesText" class="w-full px-3 py-1.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
          </div>
          <div>
            <label class="block text-[#544f46] mb-1">社团名</label>
            <input v-model="editCirclesText" class="w-full px-3 py-1.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
          </div>
        </div>
        <div class="text-xs">
          <label class="block text-[#544f46] mb-1">身份备注</label>
          <input v-model="editIdentityNote" class="w-full px-3 py-1.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
        </div>
        <div class="flex justify-end gap-2">
          <button @click="showEditAuthor = false" class="px-3 py-1.5 rounded-xl bg-[#f1ede5] text-xs text-[#544f46] cursor-pointer">取消</button>
          <button @click="saveAuthorProfile" :disabled="savingAuthor" class="px-4 py-1.5 rounded-xl bg-[#274338] text-white text-xs font-medium cursor-pointer">
            {{ savingAuthor ? '保存中...' : '保存资料' }}
          </button>
        </div>
      </section>

      <!-- Author Cross-Links & Evidence -->
      <section v-if="detail.links.length" class="paper-card rounded-2xl p-4 space-y-2.5">
        <div class="text-xs font-semibold text-[#544f46]">跨项目身份关联 ({{ detail.links.length }})</div>
        <div class="flex flex-wrap gap-2">
          <div
            v-for="l in detail.links"
            :key="l.id"
            class="flex items-center gap-2.5 px-3 py-2 rounded-xl border text-xs"
            :class="
              l.status === 'suggested'
                ? 'bg-[#fbf2dd]/70 border-[#e7d09c]'
                : l.status === 'manual_rejected'
                  ? 'bg-[#f7f5f0] border-[#e5dfd3] opacity-55'
                  : 'bg-[#e9f2ee]/70 border-[#c4ddd2]'
            "
          >
            <a :href="l.he_deep_link" target="_blank" class="font-semibold text-[#1f1d19] hover:text-[#274338]">
              {{ l.he_creator_key }} ({{ l.media_count }})
            </a>
            <span class="text-[#544f46]">· {{ l.match_method }} · {{ Math.round(l.confidence * 100) }}%</span>
            <span class="px-1.5 py-0.5 rounded bg-[#fffdfa] border border-[#e5dfd3] text-[10px] text-[#544f46]">{{ l.status }}</span>
            <button
              v-if="l.status === 'suggested'"
              @click="handleAuthorLinkDecision(l.id, 'confirm')"
              class="p-1 rounded bg-[#274338] text-white cursor-pointer"
              title="确认"
            >
              <Check class="w-3 h-3" />
            </button>
            <button
              v-if="l.status !== 'manual_rejected'"
              @click="handleAuthorLinkDecision(l.id, 'reject')"
              class="p-1 rounded bg-[#faeae4] text-[#c2593a] border border-[#ecc3b6] cursor-pointer"
              title="拆开/拒绝"
            >
              <X class="w-3 h-3" />
            </button>
          </div>
        </div>
      </section>

      <!-- Works & Tabs -->
      <section class="space-y-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div class="flex flex-wrap items-center gap-1 bg-[#f1ede5] p-1 rounded-xl border border-[#e5dfd3] text-xs">
            <button
              v-for="t in [
                { k: 'all', l: `已知漫画 (${detail.works.length})` },
                { k: 'owned', l: `已拥有 (${detail.completeness.owned_exact})` },
                { k: 'probable', l: `待确认 (${detail.completeness.owned_probable})` },
                { k: 'missing', l: `缺失 (${detail.completeness.missing})` },
                { k: 'planned', l: `待发布 (${detail.planned_releases.length})` },
                { k: 'he_other', l: `HE 其他媒体 (${detail.he_other_media.length})` },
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

          <!-- Gallery | List Switcher -->
          <div
            v-if="activeTab !== 'planned'"
            class="flex items-center gap-1 bg-[#f1ede5] p-1 rounded-xl border border-[#e5dfd3] text-xs"
          >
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

        <!-- Planned Tab -->
        <div v-if="activeTab === 'planned'" class="grid grid-cols-1 md:grid-cols-2 gap-3">
          <div
            v-for="p in detail.planned_releases"
            :key="p.id"
            class="paper-card rounded-xl p-4 flex items-center justify-between gap-3 text-xs"
          >
            <div>
              <div class="font-semibold text-[#1f1d19]">{{ p.title }}</div>
              <div class="text-[#847d72] mt-1">
                <span v-if="p.event_code">{{ p.event_code }}</span>
                <span v-if="p.booth"> · {{ p.booth }}</span>
                <span> · {{ p.status }}</span>
              </div>
            </div>
            <span class="px-2.5 py-1 rounded-lg bg-[#e9f2f7] text-[#2b5f7a] font-medium tabular-nums shrink-0">
              {{ p.release_date || '待定' }}
            </span>
          </div>
          <div v-if="!detail.planned_releases.length" class="col-span-full paper-card rounded-2xl py-10 text-center text-xs text-[#847d72]">
            暂无待发布企划
          </div>
        </div>

        <!-- HE Other Media Tab -->
        <div
          v-else-if="activeTab === 'he_other'"
          :class="
            viewMode === 'grid'
              ? 'grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-4'
              : 'grid grid-cols-1 md:grid-cols-2 gap-3'
          "
        >
          <WorkCard
            v-for="m in detail.he_other_media"
            :key="m.id"
            :mode="viewMode"
            :title="m.title"
            :subtitle="`${m.media_type} · ${m.view_status}`"
            :cover-url="m.proxy_cover_url"
            :media-badge="m.media_type"
            :is-missing="m.is_missing"
            :duplicate-status="m.duplicate_status"
            :primary-href="m.deep_link"
            primary-label="立即打开"
            :show-favorite="app.writes.he_manager_enabled"
            :favorite="m.favorite"
            @toggle-favorite="toggleFav(m.id, m.favorite)"
          />
          <div v-if="!detail.he_other_media.length" class="col-span-full paper-card rounded-2xl py-10 text-center text-xs text-[#847d72]">
            暂无未配对的 HE Manager 其他馆藏
          </div>
        </div>

        <!-- Unified Works Matrix -->
        <div
          v-else
          :class="
            viewMode === 'grid'
              ? 'grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-4'
              : 'grid grid-cols-1 md:grid-cols-2 gap-3'
          "
        >
          <WorkCard
            v-for="w in filteredWorks"
            :key="w.mf_group_id"
            :mode="viewMode"
            :title="w.title"
            :subtitle="
              [
                w.providers.join(', '),
                `${w.edition_count} 版本`,
                w.he_media?.he_page_count || w.he_media?.page_count
                  ? `${w.he_media?.he_page_count || w.he_media?.page_count} 页`
                  : null,
              ]
                .filter(Boolean)
                .join(' · ')
            "
            :cover-url="w.proxy_cover_url"
            :ownership="w.ownership"
            :is-missing="w.he_media?.is_missing"
            :duplicate-status="w.he_media?.duplicate_status"
            :primary-href="w.he_media?.he_deep_link || w.he_media?.deep_link || null"
            primary-label="在 HE 阅读"
            :secondary-href="w.mf_deep_link"
            :has-evidence="Boolean(w.he_media?.link_id)"
            :editable="true"
            :show-favorite="Boolean(w.he_media?.id && app.writes.he_manager_enabled)"
            :favorite="Boolean(w.he_media?.he_favorite ?? w.he_media?.favorite)"
            @evidence="openWorkEvidence(w)"
            @edit="openWorkEdit(w)"
            @toggle-favorite="
              w.he_media?.id &&
              toggleFav(w.he_media.id, Boolean(w.he_media.he_favorite ?? w.he_media.favorite))
            "
          />
          <div v-if="!filteredWorks.length" class="col-span-full paper-card rounded-2xl py-10 text-center text-xs text-[#847d72]">
            该分类下暂无作品
          </div>
        </div>
      </section>

      <!-- Social Digest, Signals & Activities -->
      <div class="grid grid-cols-1 lg:grid-cols-2 gap-6">
        <section class="paper-card rounded-2xl p-5 space-y-3.5">
          <h2 class="font-display text-base font-semibold text-[#1f1d19] flex items-center gap-2">
            <Sparkles class="w-4 h-4 text-[#c2593a]" />
            <span>作者动态摘要与新刊信号</span>
          </h2>
          <div v-if="detail.social_digest?.summary" class="p-3.5 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3] text-xs text-[#544f46] leading-relaxed">
            {{ detail.social_digest.summary }}
          </div>
          <div v-if="detail.social_signals.length" class="space-y-2">
            <div
              v-for="s in detail.social_signals.slice(0, 6)"
              :key="s.id"
              class="p-3 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3] text-xs flex items-start justify-between gap-2"
            >
              <div>
                <div class="font-medium text-[#1f1d19]">{{ s.title }}</div>
                <div class="text-[#847d72] mt-0.5">{{ s.kind }} · {{ s.status }} · {{ s.release_date || s.event_code || '' }}</div>
              </div>
              <div v-if="app.writes.mangafinder_enabled && s.status === 'pending'" class="flex gap-1 shrink-0">
                <button @click="reviewSignal(s.id, 'confirm')" class="p-1.5 rounded-lg bg-[#e9f2ee] text-[#274338] cursor-pointer">
                  <Check class="w-3 h-3" />
                </button>
                <button @click="reviewSignal(s.id, 'reject')" class="p-1.5 rounded-lg bg-[#faeae4] text-[#c2593a] cursor-pointer">
                  <X class="w-3 h-3" />
                </button>
              </div>
            </div>
          </div>
          <div v-if="!detail.social_digest?.summary && !detail.social_signals.length" class="py-6 text-center text-xs text-[#847d72]">
            暂无社交摘要或信号
          </div>
        </section>

        <section class="paper-card rounded-2xl p-5 space-y-3.5">
          <h2 class="font-display text-base font-semibold text-[#1f1d19] flex items-center gap-2">
            <Radio class="w-4 h-4 text-[#274338]" />
            <span>最近作者动态</span>
          </h2>
          <div v-if="!detail.social_activities.length" class="py-6 text-center text-xs text-[#847d72]">
            暂无作者动态记录
          </div>
          <div v-else class="divide-y divide-[#efeae0]">
            <div
              v-for="act in detail.social_activities.slice(0, 8)"
              :key="act.id"
              class="py-2.5 first:pt-0 last:pb-0 text-xs"
            >
              <div class="flex items-center justify-between gap-2">
                <span class="font-medium text-[#1f1d19]">{{ act.headline }}</span>
                <span class="text-[11px] text-[#847d72] tabular-nums shrink-0">{{ act.ended_at.slice(0, 10) }}</span>
              </div>
              <div class="text-[#544f46] mt-1 line-clamp-2 leading-relaxed">{{ act.summary }}</div>
            </div>
          </div>
        </section>
      </div>
    </template>

    <EvidenceDrawer :item="drawerItem" @close="drawerItem = null" @updated="loadDetail" />
    <WorkEditDrawer :item="editItem" @close="editItem = null" @updated="loadDetail" />
  </div>
</template>
