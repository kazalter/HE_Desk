<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
import {
  Bot,
  Check,
  Compass,
  ExternalLink,
  Layers,
  MessageSquarePlus,
  Pencil,
  Send,
  ShieldAlert,
  Sparkles,
  Square,
  Trash2,
  Wand2,
  X,
} from 'lucide-vue-next'
import {
  api,
  type AiStatusResponse,
  type CrossQueryItem,
  type CrossQueryResponse,
  type HeAssistantMessage,
  type HeAssistantProposal,
  type HeAssistantRun,
  type HeAssistantSession,
  type HeRecommendItem,
  type HeRecommendResponse,
  type MfAssistantMessage,
  type MfAssistantProposal,
} from '../api/client'
import OwnershipBadge from '../components/OwnershipBadge.vue'
import WorkEditDrawer, { type EditDrawerPayload } from '../components/WorkEditDrawer.vue'
import { useAppStore } from '../stores/app'

type TabKey = 'cross' | 'recommend' | 'he-assistant' | 'mf-assistant'

const route = useRoute()
const app = useAppStore()

const activeTab = ref<TabKey>('cross')
const statusLoading = ref(true)
const aiStatus = ref<AiStatusResponse | null>(null)
const editItem = ref<EditDrawerPayload | null>(null)

// Tab 1: Cross-Project Advisor
const crossQueryInput = ref('')
const crossLoading = ref(false)
const crossResult = ref<CrossQueryResponse | null>(null)

// Tab 2: HE Manager Recommend
const recQuery = ref('画风精致、评分高的未读漫画')
const recPreferredTags = ref('')
const recAvoidTags = ref('')
const recLimit = ref(12)
const recLoading = ref(false)
const recResult = ref<HeRecommendResponse | null>(null)

// Tab 3: HE Manager Hermes Assistant
const heSessions = ref<HeAssistantSession[]>([])
const heActiveSessionId = ref<string | null>(null)
const heMessages = ref<HeAssistantMessage[]>([])
const heProposals = ref<HeAssistantProposal[]>([])
const heApprovals = ref<HeAssistantProposal[]>([])
const heShowApprovals = ref(false)
const heInput = ref('')
const heActiveRun = ref<HeAssistantRun | null>(null)
const heLoading = ref(false)
const heActionBusy = ref(false)
let pollTimer: ReturnType<typeof setInterval> | null = null

// Tab 4: MangaFinder Assistant
const mfMessages = ref<MfAssistantMessage[]>([])
const mfCitations = ref<Array<{ label: string; url: string }>>([])
const mfProposal = ref<MfAssistantProposal | null>(null)
const mfModelName = ref<string>('')
const mfInput = ref('')
const mfLoading = ref(false)
const mfConfirming = ref(false)

const crossPresets = [
  { label: '缺失作品补全建议', query: '哪些作者缺失作品最多？', intent: 'missing_summary' },
  { label: '今晚读什么（未读高分）', query: '今晚适合读什么未读高分漫画？', intent: 'recommend_tonight' },
  { label: '近期新刊发售简报', query: '近期有哪些待发售新刊？', intent: 'upcoming_releases' },
  { label: '跨项目馆藏健康巡检', query: '做一次跨项目馆藏健康巡检', intent: 'library_health' },
]

const mfStarterPrompts = [
  '总结最近未读的新刊情报与作者动态',
  '哪些关注的作者最近有 X/社交活动更新？',
  '目前有哪些待确认的发布日程？',
]

function stopRunPolling() {
  if (pollTimer) {
    clearInterval(pollTimer)
    pollTimer = null
  }
}

onBeforeUnmount(() => {
  stopRunPolling()
})

async function loadStatus() {
  statusLoading.value = true
  try {
    aiStatus.value = await api.aiStatus()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '加载 AI 状态失败', 'error')
  } finally {
    statusLoading.value = false
  }
}

async function runCrossQuery(overrideQuery?: string, intent?: string) {
  const q = (overrideQuery ?? crossQueryInput.value).trim()
  if (overrideQuery !== undefined) {
    crossQueryInput.value = q
  }
  crossLoading.value = true
  try {
    crossResult.value = await api.aiCrossQuery(q, intent)
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '跨项目分析失败', 'error')
  } finally {
    crossLoading.value = false
  }
}

async function runHeRecommend() {
  recLoading.value = true
  try {
    const splitTags = (raw: string) =>
      raw
        .split(/[,，\s]+/)
        .map((s) => s.trim())
        .filter(Boolean)
    recResult.value = await api.aiHeRecommend({
      query: recQuery.value.trim(),
      limit: recLimit.value,
      preferred_tags: splitTags(recPreferredTags.value),
      avoid_tags: splitTags(recAvoidTags.value),
    })
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : 'HE Manager 推荐失败', 'error')
  } finally {
    recLoading.value = false
  }
}

async function loadHeSessions(selectFirst = false) {
  if (!aiStatus.value?.he_manager.configured) return
  try {
    const res = await api.aiHeSessions()
    heSessions.value = res.items || []
    if ((selectFirst || !heActiveSessionId.value) && heSessions.value.length > 0) {
      await selectHeSession(heSessions.value[0].id)
    }
    const appRes = await api.aiHeApprovals('pending')
    heApprovals.value = appRes.items || []
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '读取 HE Assistant 会话失败', 'error')
  }
}

async function selectHeSession(id: string) {
  heActiveSessionId.value = id
  heLoading.value = true
  try {
    const [msgRes, propRes] = await Promise.all([
      api.aiHeSessionMessages(id),
      api.aiHeSessionProposals(id),
    ])
    heMessages.value = msgRes.items || []
    heProposals.value = propRes.items || []
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '加载对话记录失败', 'error')
  } finally {
    heLoading.value = false
  }
}

async function createHeSession() {
  try {
    const session = await api.aiHeCreateSession('He Desk 对话')
    await loadHeSessions(false)
    await selectHeSession(session.id)
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '创建新对话失败', 'error')
  }
}

async function deleteHeSession(id: string) {
  try {
    await api.aiHeDeleteSession(id)
    if (heActiveSessionId.value === id) {
      heActiveSessionId.value = null
      heMessages.value = []
      heProposals.value = []
    }
    await loadHeSessions(true)
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '删除对话失败', 'error')
  }
}

async function sendHeMessage() {
  const input = heInput.value.trim()
  if (!input || heActionBusy.value) return
  heActionBusy.value = true
  try {
    let sid = heActiveSessionId.value
    if (!sid) {
      const created = await api.aiHeCreateSession(input.slice(0, 24))
      sid = created.id
      heActiveSessionId.value = sid
    }
    heInput.value = ''
    const run = await api.aiHeSubmitRun(sid, input)
    heActiveRun.value = run
    await selectHeSession(sid)
    stopRunPolling()
    pollTimer = setInterval(async () => {
      if (!heActiveRun.value) {
        stopRunPolling()
        return
      }
      try {
        const latest = await api.aiHeRunStatus(heActiveRun.value.id)
        heActiveRun.value = latest
        const terminal = ['completed', 'failed', 'stopped', 'cancelled', 'timed_out'].includes(
          latest.status,
        )
        if (terminal) {
          stopRunPolling()
          await selectHeSession(latest.session_id)
          const appRes = await api.aiHeApprovals('pending')
          heApprovals.value = appRes.items || []
          heActiveRun.value = null
        }
      } catch {
        stopRunPolling()
      }
    }, 1500)
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '发送消息失败', 'error')
  } finally {
    heActionBusy.value = false
  }
}

async function stopHeRun() {
  if (!heActiveRun.value) return
  try {
    await api.aiHeStopRun(heActiveRun.value.id)
    stopRunPolling()
    heActiveRun.value = null
    if (heActiveSessionId.value) {
      await selectHeSession(heActiveSessionId.value)
    }
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '停止运行失败', 'error')
  }
}

async function confirmHeProposal(p: HeAssistantProposal) {
  heActionBusy.value = true
  try {
    await api.aiHeConfirmProposal(p.id, p.payload_hash)
    app.notify('已批准并应用 HE Assistant 提案', 'success')
    if (heActiveSessionId.value) {
      await selectHeSession(heActiveSessionId.value)
    }
    const appRes = await api.aiHeApprovals('pending')
    heApprovals.value = appRes.items || []
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '批准提案失败（请确认开启写操作授权）', 'error')
  } finally {
    heActionBusy.value = false
  }
}

async function rejectHeProposal(p: HeAssistantProposal) {
  heActionBusy.value = true
  try {
    await api.aiHeRejectProposal(p.id)
    app.notify('已拒绝提案', 'info')
    if (heActiveSessionId.value) {
      await selectHeSession(heActiveSessionId.value)
    }
    const appRes = await api.aiHeApprovals('pending')
    heApprovals.value = appRes.items || []
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '操作失败', 'error')
  } finally {
    heActionBusy.value = false
  }
}

async function sendMfChat(overrideText?: string) {
  const text = (overrideText ?? mfInput.value).trim()
  if (!text || mfLoading.value) return
  mfInput.value = ''
  const nextMessages: MfAssistantMessage[] = [
    ...mfMessages.value,
    { role: 'user', content: text },
  ]
  mfMessages.value = nextMessages
  mfProposal.value = null
  mfCitations.value = []
  mfLoading.value = true
  try {
    const resp = await api.aiMfChat(nextMessages.slice(-16))
    mfMessages.value = [...nextMessages, { role: 'assistant', content: resp.answer }]
    mfCitations.value = resp.citations || []
    mfProposal.value = resp.proposal || null
    mfModelName.value = resp.model || ''
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : 'MangaFinder 助手响应失败', 'error')
  } finally {
    mfLoading.value = false
  }
}

async function confirmMfProposal() {
  if (!mfProposal.value || mfConfirming.value) return
  mfConfirming.value = true
  try {
    const res = await api.aiMfConfirmProposal(mfProposal.value.id)
    app.notify(res.message || '已应用 MangaFinder 修改提案', 'success')
    mfProposal.value = null
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '应用提案失败（请检查写授权设置）', 'error')
  } finally {
    mfConfirming.value = false
  }
}

function openEditCrossItem(item: CrossQueryItem) {
  editItem.value = {
    title: item.title,
    coverUrl: item.proxy_cover_url,
    ownership: item.ownership,
    heMedia: item.he_media_id
      ? {
          id: item.he_media_id,
          title: item.title,
          favorite: Boolean(item.he_favorite),
          rating: item.he_rating ?? 0,
          view_status: item.he_view_status || 'unviewed',
          tags: item.he_tags || [],
          deep_link: item.he_deep_link || undefined,
        }
      : null,
    mfGroup: item.mf_group_id
      ? {
          group_id: item.mf_group_id,
          first_work_id: item.mf_work_id,
          first_provider: item.mf_provider,
          providers: item.mf_providers || [],
          deep_link: item.mf_deep_link,
        }
      : null,
  }
}

function openEditRecommendItem(rec: HeRecommendItem) {
  editItem.value = {
    title: rec.media.title,
    coverUrl: rec.proxy_cover_url,
    ownership: 'owned_exact',
    heMedia: {
      id: rec.media.id,
      title: rec.media.title,
      favorite: rec.media.favorite,
      rating: rec.media.rating,
      view_status: rec.media.view_status,
      tags: rec.media.tags || [],
      deep_link: rec.deep_link || undefined,
    },
    mfGroup: null,
  }
}

function highlightToneClass(tone: string) {
  if (tone === 'accent') return 'border-[#e7c2b6] bg-[#faf0ec] text-[#9e4228]'
  if (tone === 'warning') return 'border-[#e7d09c] bg-[#fbf2dd] text-[#986317]'
  if (tone === 'primary') return 'border-[#c4ddd2] bg-[#e9f2ee] text-[#274338]'
  return 'border-[#e5dfd3] bg-[#fffdfa] text-[#1f1d19]'
}

const activeProposals = computed(() =>
  heShowApprovals.value ? heApprovals.value : heProposals.value.filter((p) => p.state === 'pending'),
)

function statusDot(ok: boolean | undefined) {
  if (ok === true) return 'bg-[#2e7d5b]'
  if (ok === false) return 'bg-[#c2593a]'
  return 'bg-[#b5ada0]'
}

watch(activeTab, async (tab) => {
  if (tab === 'recommend' && !recResult.value && aiStatus.value?.he_manager.configured) {
    void runHeRecommend()
  } else if (tab === 'he-assistant' && heSessions.value.length === 0 && aiStatus.value?.he_manager.configured) {
    await loadHeSessions(true)
  }
})

watch(
  () => route.query.q,
  (q) => {
    if (typeof q === 'string' && q.trim()) {
      activeTab.value = 'cross'
      void runCrossQuery(q.trim())
    }
  },
)

onMounted(async () => {
  await loadStatus()
  const initialQ = typeof route.query.q === 'string' ? route.query.q.trim() : ''
  if (initialQ) {
    await runCrossQuery(initialQ)
  } else {
    await runCrossQuery('哪些作者缺失作品最多？', 'missing_summary')
  }
})
</script>

<template>
  <div class="space-y-6">
    <!-- Header -->
    <section class="flex flex-col lg:flex-row lg:items-end justify-between gap-4 pb-5 border-b border-[#e5dfd3]">
      <div>
        <div class="text-[11px] font-semibold uppercase tracking-[0.18em] text-[#c2593a]">
          Unified Intelligence Entry
        </div>
        <h1 class="font-display text-2xl sm:text-3xl font-semibold text-[#1f1d19] tracking-tight mt-1">
          统一 AI 指挥入口
        </h1>
        <p class="text-sm text-[#544f46] mt-1">
          聚合 He Desk 本地跨项目智囊、HE Manager 智能推荐与 Hermes 助手、MangaFinder 情报助手——零重复构建，提案审批统一记录审计日志。
        </p>
      </div>

      <!-- Engine Live Status Pills -->
      <div v-if="aiStatus && !statusLoading" class="flex flex-wrap items-center gap-2 text-xs">
        <span class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#e9f2ee] border border-[#c4ddd2] text-[#274338]">
          <span class="w-2 h-2 rounded-full bg-[#2e7d5b]"></span>
          <span>跨项目智囊就绪</span>
        </span>
        <span class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#fffdfa] border border-[#e5dfd3] text-[#544f46]">
          <span
            class="w-2 h-2 rounded-full"
            :class="statusDot(aiStatus.he_manager.configured && aiStatus.he_manager.assistant_status?.enabled !== false)"
          ></span>
          <span>HE AI ({{ aiStatus.he_manager.recommend_status?.model || 'local' }})</span>
        </span>
        <span class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#fffdfa] border border-[#e5dfd3] text-[#544f46]">
          <span
            class="w-2 h-2 rounded-full"
            :class="statusDot(aiStatus.mangafinder.agent_status?.configured)"
          ></span>
          <span>MF AI ({{ aiStatus.mangafinder.agent_status?.model || 'DeepSeek' }})</span>
        </span>
      </div>
    </section>

    <!-- Engine Switcher Tabs -->
    <div class="flex flex-wrap gap-2">
      <button
        @click="activeTab = 'cross'"
        class="inline-flex items-center gap-2 px-4 py-2 rounded-xl text-sm font-medium border transition-colors cursor-pointer"
        :class="
          activeTab === 'cross'
            ? 'bg-[#274338] text-[#fffdfa] border-[#274338] shadow-xs'
            : 'bg-[#fffdfa] text-[#544f46] border-[#e5dfd3] hover:bg-[#f1ede5]'
        "
      >
        <Compass class="w-4 h-4" />
        <span>跨项目智囊（He Desk）</span>
      </button>

      <button
        @click="activeTab = 'recommend'"
        class="inline-flex items-center gap-2 px-4 py-2 rounded-xl text-sm font-medium border transition-colors cursor-pointer"
        :class="
          activeTab === 'recommend'
            ? 'bg-[#274338] text-[#fffdfa] border-[#274338] shadow-xs'
            : 'bg-[#fffdfa] text-[#544f46] border-[#e5dfd3] hover:bg-[#f1ede5]'
        "
      >
        <Wand2 class="w-4 h-4" />
        <span>馆藏推荐（HE Manager）</span>
      </button>

      <button
        @click="activeTab = 'he-assistant'"
        class="inline-flex items-center gap-2 px-4 py-2 rounded-xl text-sm font-medium border transition-colors cursor-pointer"
        :class="
          activeTab === 'he-assistant'
            ? 'bg-[#274338] text-[#fffdfa] border-[#274338] shadow-xs'
            : 'bg-[#fffdfa] text-[#544f46] border-[#e5dfd3] hover:bg-[#f1ede5]'
        "
      >
        <Bot class="w-4 h-4" />
        <span>HE Assistant（Hermes）</span>
        <span
          v-if="heApprovals.length > 0"
          class="px-1.5 py-0.5 rounded-full text-[10px] font-semibold bg-[#c2593a] text-[#fffdfa]"
        >
          {{ heApprovals.length }}
        </span>
      </button>

      <button
        @click="activeTab = 'mf-assistant'"
        class="inline-flex items-center gap-2 px-4 py-2 rounded-xl text-sm font-medium border transition-colors cursor-pointer"
        :class="
          activeTab === 'mf-assistant'
            ? 'bg-[#274338] text-[#fffdfa] border-[#274338] shadow-xs'
            : 'bg-[#fffdfa] text-[#544f46] border-[#e5dfd3] hover:bg-[#f1ede5]'
        "
      >
        <Sparkles class="w-4 h-4" />
        <span>MangaFinder 助手</span>
      </button>
    </div>

    <!-- TAB 1: Cross-Project Advisor -->
    <section v-if="activeTab === 'cross'" class="space-y-6">
      <div class="paper-card rounded-2xl p-5 space-y-4">
        <form @submit.prevent="runCrossQuery()" class="flex flex-col sm:flex-row gap-3">
          <input
            v-model="crossQueryInput"
            type="text"
            placeholder="提问示例：哪些作者缺失作品最多？/ mignon 缺失 / 今晚读什么 / 新刊发售..."
            class="flex-1 px-4 py-2.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-sm text-[#1f1d19] placeholder-[#847d72] focus:outline-none focus:border-[#274338]"
          />
          <button
            type="submit"
            :disabled="crossLoading"
            class="inline-flex items-center justify-center gap-2 px-5 py-2.5 rounded-xl bg-[#274338] hover:bg-[#1d332a] text-[#fffdfa] text-sm font-medium disabled:opacity-50 transition-colors cursor-pointer shrink-0"
          >
            <Sparkles class="w-4 h-4" />
            <span>{{ crossLoading ? '分析中...' : '跨项目分析' }}</span>
          </button>
        </form>

        <div class="flex flex-wrap items-center gap-2">
          <span class="text-xs text-[#847d72]">快捷问题：</span>
          <button
            v-for="p in crossPresets"
            :key="p.intent"
            @click="runCrossQuery(p.query, p.intent)"
            class="px-3 py-1 rounded-full text-xs bg-[#f7f5f0] hover:bg-[#e9f2ee] text-[#544f46] hover:text-[#274338] border border-[#e0d9cb] transition-colors cursor-pointer"
          >
            {{ p.label }}
          </button>
        </div>
      </div>

      <div v-if="crossLoading && !crossResult" class="py-12 text-center text-sm text-[#847d72]">
        正在检索双库镜像生成跨项目简报...
      </div>

      <template v-else-if="crossResult">
        <!-- Summary & Highlights -->
        <div class="paper-card rounded-2xl p-5 space-y-4">
          <div class="flex flex-wrap items-start justify-between gap-3">
            <div>
              <h2 class="font-display text-xl font-semibold text-[#1f1d19]">{{ crossResult.title }}</h2>
              <p class="text-sm text-[#544f46] mt-1 leading-relaxed">{{ crossResult.summary }}</p>
            </div>
            <div class="flex flex-wrap gap-2">
              <RouterLink
                v-for="link in crossResult.action_links"
                :key="link.to"
                :to="link.to"
                class="px-3 py-1.5 rounded-xl bg-[#f1ede5] hover:bg-[#e7e1d4] text-xs font-medium text-[#274338] transition-colors"
              >
                {{ link.label }} →
              </RouterLink>
            </div>
          </div>

          <div v-if="crossResult.highlights.length" class="grid grid-cols-2 sm:grid-cols-4 gap-3">
            <div
              v-for="h in crossResult.highlights"
              :key="h.label"
              class="rounded-xl border px-3.5 py-2.5"
              :class="highlightToneClass(h.tone)"
            >
              <div class="text-[11px] opacity-80">{{ h.label }}</div>
              <div class="text-xl font-semibold tabular-nums mt-0.5">{{ h.value }}</div>
            </div>
          </div>

          <!-- Top Gap Author Chips -->
          <div v-if="crossResult.author_rankings.length" class="pt-2 border-t border-[#e5dfd3]">
            <div class="text-xs font-medium text-[#847d72] mb-2">关联作者 / 缺口排行</div>
            <div class="flex flex-wrap gap-2">
              <template v-for="(ar, idx) in crossResult.author_rankings" :key="idx">
                <RouterLink
                  v-if="ar.unified_author_id"
                  :to="`/authors/${ar.unified_author_id}`"
                  class="inline-flex items-center gap-2 px-3 py-1.5 rounded-xl bg-[#f7f5f0] hover:bg-[#e9f2ee] border border-[#e0d9cb] text-xs transition-colors"
                >
                  <span class="font-medium text-[#1f1d19]">{{ ar.name }}</span>
                  <span v-if="ar.missing_count > 0" class="text-[#c2593a] font-medium tabular-nums">
                    缺 {{ ar.missing_count }}
                  </span>
                  <span v-if="ar.completion_rate !== null" class="text-[#847d72] tabular-nums">
                    ({{ Math.round(ar.completion_rate * 100) }}%)
                  </span>
                </RouterLink>
                <span
                  v-else
                  class="inline-flex items-center gap-2 px-3 py-1.5 rounded-xl bg-[#f7f5f0] border border-[#e0d9cb] text-xs"
                >
                  <span class="font-medium text-[#1f1d19]">{{ ar.name }}</span>
                  <span v-if="ar.missing_count > 0" class="text-[#c2593a] tabular-nums">
                    缺 {{ ar.missing_count }}
                  </span>
                </span>
              </template>
            </div>
          </div>
        </div>

        <!-- Item Cards -->
        <div v-if="crossResult.items.length" class="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
          <article
            v-for="(item, idx) in crossResult.items"
            :key="idx"
            class="paper-card rounded-2xl p-3.5 flex gap-3.5 items-start"
          >
            <div class="w-20 aspect-[3/4] rounded-xl bg-[#efeae0] overflow-hidden shrink-0">
              <img
                v-if="item.proxy_cover_url"
                :src="item.proxy_cover_url"
                loading="lazy"
                class="w-full h-full object-cover"
              />
              <div v-else class="w-full h-full flex items-center justify-center text-[#847d72]">
                <Layers class="w-5 h-5" />
              </div>
            </div>

            <div class="min-w-0 flex-1 flex flex-col justify-between gap-2">
              <div class="space-y-1">
                <div class="flex items-start justify-between gap-2">
                  <h3 class="text-sm font-semibold text-[#1f1d19] line-clamp-2 leading-snug">
                    {{ item.title }}
                  </h3>
                </div>
                <div class="flex flex-wrap items-center gap-1.5 text-xs text-[#544f46]">
                  <RouterLink
                    v-if="item.unified_author_id"
                    :to="`/authors/${item.unified_author_id}`"
                    class="hover:text-[#274338] hover:underline truncate"
                  >
                    {{ item.subtitle }}
                  </RouterLink>
                  <span v-else class="truncate">{{ item.subtitle }}</span>
                  <OwnershipBadge :ownership="item.ownership" />
                </div>
                <p class="text-xs text-[#544f46] leading-relaxed line-clamp-2">{{ item.reason }}</p>
                <div v-if="item.meta" class="text-[11px] text-[#847d72]">{{ item.meta }}</div>
              </div>

              <div class="flex flex-wrap items-center gap-1.5 pt-1">
                <a
                  v-if="item.he_deep_link"
                  :href="item.he_deep_link"
                  target="_blank"
                  class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#274338] text-[#fffdfa] text-[11px] font-medium hover:bg-[#1d332a]"
                >
                  <span>打开阅读</span>
                  <ExternalLink class="w-3 h-3" />
                </a>
                <a
                  v-if="item.mf_deep_link"
                  :href="item.mf_deep_link"
                  target="_blank"
                  class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#f1ede5] text-[#544f46] text-[11px] hover:text-[#1f1d19]"
                >
                  <span>MangaFinder</span>
                  <ExternalLink class="w-3 h-3" />
                </a>
                <button
                  v-if="item.he_media_id || item.mf_group_id"
                  @click="openEditCrossItem(item)"
                  class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#fffdfa] border border-[#dcd5c7] text-[11px] text-[#544f46] hover:border-[#274338] hover:text-[#274338] cursor-pointer"
                >
                  <Pencil class="w-3 h-3" />
                  <span>编辑/下载</span>
                </button>
              </div>
            </div>
          </article>
        </div>
      </template>
    </section>

    <!-- TAB 2: HE Manager Manga Recommendations -->
    <section v-else-if="activeTab === 'recommend'" class="space-y-6">
      <div
        v-if="aiStatus && !aiStatus.he_manager.configured"
        class="paper-card rounded-2xl p-6 text-center space-y-3"
      >
        <p class="text-sm text-[#544f46]">尚未配置 HE Manager 账号凭据，无法调用馆藏推荐服务。</p>
        <RouterLink
          to="/settings"
          class="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-[#274338] text-[#fffdfa] text-sm font-medium"
        >
          前往设置配置凭据
        </RouterLink>
      </div>

      <template v-else>
        <div class="paper-card rounded-2xl p-5 space-y-4">
          <form @submit.prevent="runHeRecommend()" class="space-y-3">
            <div class="flex flex-col sm:flex-row gap-3">
              <input
                v-model="recQuery"
                type="text"
                placeholder="描述你想看的作品风格、题材或情绪，例如：轻松日常甜宠短篇、黑丝制服..."
                class="flex-1 px-4 py-2.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-sm text-[#1f1d19] focus:outline-none focus:border-[#274338]"
              />
              <button
                type="submit"
                :disabled="recLoading"
                class="inline-flex items-center justify-center gap-2 px-5 py-2.5 rounded-xl bg-[#274338] hover:bg-[#1d332a] text-[#fffdfa] text-sm font-medium disabled:opacity-50 cursor-pointer shrink-0"
              >
                <Wand2 class="w-4 h-4" />
                <span>{{ recLoading ? '智能匹配中...' : '生成推荐' }}</span>
              </button>
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-3 gap-3 text-xs">
              <label class="space-y-1">
                <span class="text-[#847d72]">偏好标签（逗号分隔，可选）</span>
                <input
                  v-model="recPreferredTags"
                  type="text"
                  placeholder="例如：full color, anthology"
                  class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338]"
                />
              </label>
              <label class="space-y-1">
                <span class="text-[#847d72]">排除标签（逗号分隔，可选）</span>
                <input
                  v-model="recAvoidTags"
                  type="text"
                  placeholder="例如：guro, scat"
                  class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338]"
                />
              </label>
              <label class="space-y-1">
                <span class="text-[#847d72]">返回数量</span>
                <select
                  v-model.number="recLimit"
                  class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338]"
                >
                  <option :value="8">8 部</option>
                  <option :value="12">12 部</option>
                  <option :value="18">18 部</option>
                </select>
              </label>
            </div>
          </form>
        </div>

        <div v-if="recResult" class="space-y-4">
          <div class="flex flex-wrap items-center justify-between gap-2 text-xs text-[#544f46]">
            <div class="flex items-center gap-2">
              <span
                class="px-2.5 py-1 rounded-full font-medium"
                :class="
                  recResult.ai_enabled
                    ? 'bg-[#e9f2ee] text-[#274338]'
                    : 'bg-[#f1ede5] text-[#544f46]'
                "
              >
                {{ recResult.ai_enabled ? 'DeepSeek 语义解析已启用' : '本地标签启发式推荐' }}
              </span>
              <span>候选池 {{ recResult.candidate_count }} 部</span>
              <span v-if="recResult.message" class="text-[#847d72]">· {{ recResult.message }}</span>
            </div>
          </div>

          <div class="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-4">
            <article
              v-for="rec in recResult.recommendations"
              :key="rec.media.id"
              class="paper-card rounded-2xl overflow-hidden flex flex-col"
            >
              <component
                :is="rec.deep_link ? 'a' : 'div'"
                :href="rec.deep_link || undefined"
                :target="rec.deep_link ? '_blank' : undefined"
                class="relative aspect-[3/4] bg-[#efeae0] overflow-hidden block group"
              >
                <img
                  v-if="rec.proxy_cover_url"
                  :src="rec.proxy_cover_url"
                  loading="lazy"
                  class="w-full h-full object-cover group-hover:scale-[1.03] transition-transform duration-300"
                />
                <div v-else class="w-full h-full flex items-center justify-center text-[#a39b8e]">
                  <Layers class="w-7 h-7" />
                </div>
                <span class="absolute top-2 right-2 px-2 py-0.5 rounded-full text-[11px] font-medium bg-[#fffdfa]/92 text-[#274338] border border-[#e5dfd3] tabular-nums backdrop-blur-xs">
                  {{ rec.score.toFixed(1) }}
                </span>
              </component>
              <div class="p-3.5 flex-1 flex flex-col justify-between gap-2.5">
                <div class="space-y-1.5">
                  <h3 class="text-sm font-semibold text-[#1f1d19] line-clamp-2">{{ rec.media.title }}</h3>
                  <p class="text-xs text-[#544f46] line-clamp-2">{{ rec.reason }}</p>
                  <div v-if="rec.matched_tags.length" class="flex flex-wrap gap-1">
                    <span
                      v-for="tag in rec.matched_tags.slice(0, 4)"
                      :key="tag"
                      class="px-2 py-0.5 rounded-md bg-[#f1ede5] text-[10px] text-[#544f46]"
                    >
                      #{{ tag }}
                    </span>
                  </div>
                </div>

                <div class="flex items-center justify-between gap-2 pt-2 border-t border-[#efe9dd]">
                  <a
                    v-if="rec.deep_link"
                    :href="rec.deep_link"
                    target="_blank"
                    class="text-xs font-medium text-[#274338] hover:underline inline-flex items-center gap-1"
                  >
                    <span>在 HE 打开</span>
                    <ExternalLink class="w-3 h-3" />
                  </a>
                  <button
                    @click="openEditRecommendItem(rec)"
                    class="inline-flex items-center gap-1 px-2 py-1 rounded-lg bg-[#f7f5f0] hover:bg-[#ebe5d9] text-[11px] text-[#544f46] cursor-pointer"
                  >
                    <Pencil class="w-3 h-3" />
                    <span>编辑</span>
                  </button>
                </div>
              </div>
            </article>
          </div>
        </div>
      </template>
    </section>

    <!-- TAB 3: HE Manager Hermes Assistant -->
    <section v-else-if="activeTab === 'he-assistant'" class="space-y-4">
      <div
        v-if="aiStatus && (!aiStatus.he_manager.configured || aiStatus.he_manager.assistant_status?.enabled === false)"
        class="paper-card rounded-2xl p-6 text-center space-y-3"
      >
        <p class="text-sm text-[#544f46]">
          {{
            !aiStatus.he_manager.configured
              ? '尚未配置 HE Manager 凭据，无法桥接 Hermes Assistant。'
              : 'HE Manager 侧 Hermes Assistant 当前未启用或不可达。'
          }}
        </p>
        <RouterLink
          to="/settings"
          class="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-[#274338] text-[#fffdfa] text-sm font-medium"
        >
          检查设置与连接状态
        </RouterLink>
      </div>

      <div v-else class="grid grid-cols-1 lg:grid-cols-12 gap-5 items-start">
        <!-- Session List -->
        <aside class="lg:col-span-3 paper-card rounded-2xl p-3.5 space-y-3">
          <div class="flex items-center justify-between gap-2">
            <span class="text-xs font-semibold uppercase tracking-wider text-[#847d72]">会话列表</span>
            <button
              @click="createHeSession"
              class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#274338] text-[#fffdfa] text-xs font-medium hover:bg-[#1d332a] cursor-pointer"
            >
              <MessageSquarePlus class="w-3.5 h-3.5" />
              <span>新建</span>
            </button>
          </div>

          <button
            @click="heShowApprovals = !heShowApprovals"
            class="w-full flex items-center justify-between px-3 py-2 rounded-xl border text-xs transition-colors cursor-pointer"
            :class="
              heShowApprovals
                ? 'bg-[#fbf2dd] border-[#e7d09c] text-[#986317] font-medium'
                : 'bg-[#f7f5f0] border-[#e5dfd3] text-[#544f46] hover:bg-[#efeae0]'
            "
          >
            <span>待审批操作提案</span>
            <span class="px-1.5 py-0.5 rounded-full bg-[#fffdfa] border border-[#e5dfd3] tabular-nums">
              {{ heApprovals.length }}
            </span>
          </button>

          <div class="space-y-1 max-h-[380px] overflow-y-auto">
            <div
              v-for="s in heSessions"
              :key="s.id"
              class="group flex items-center justify-between gap-1 px-3 py-2 rounded-xl text-xs cursor-pointer transition-colors"
              :class="
                heActiveSessionId === s.id
                  ? 'bg-[#e9f2ee] text-[#274338] font-medium'
                  : 'hover:bg-[#f1ede5] text-[#544f46]'
              "
              @click="selectHeSession(s.id)"
            >
              <span class="truncate">{{ s.title }}</span>
              <button
                @click.stop="deleteHeSession(s.id)"
                class="opacity-0 group-hover:opacity-100 p-1 rounded text-[#847d72] hover:text-[#c2593a]"
                title="删除会话"
              >
                <Trash2 class="w-3.5 h-3.5" />
              </button>
            </div>
            <div v-if="heSessions.length === 0" class="py-6 text-center text-xs text-[#847d72]">
              暂无会话，点击「新建」开始
            </div>
          </div>
        </aside>

        <!-- Chat & Proposal Pane -->
        <div class="lg:col-span-9 space-y-4">
          <!-- Pending Proposals -->
          <div
            v-if="activeProposals.length"
            class="paper-card rounded-2xl p-4 border-[#e7d09c] bg-[#fffaf0] space-y-3"
          >
            <div class="flex items-center justify-between">
              <div class="text-xs font-semibold text-[#986317] flex items-center gap-1.5">
                <ShieldAlert class="w-4 h-4" />
                <span>{{ heShowApprovals ? '全部待审批提案' : '当前会话待确认提案' }} ({{ activeProposals.length }})</span>
              </div>
              <RouterLink
                v-if="!aiStatus?.he_manager.writes_enabled"
                to="/settings"
                class="text-[11px] text-[#c2593a] hover:underline"
              >
                当前为只读模式，需先开启 HE Manager 写授权 →
              </RouterLink>
            </div>

            <div class="space-y-2.5">
              <div
                v-for="p in activeProposals"
                :key="p.id"
                class="rounded-xl bg-[#fffdfa] border border-[#e5dfd3] p-3 text-xs space-y-2"
              >
                <div class="flex items-center justify-between gap-2">
                  <span class="font-semibold text-[#1f1d19]">{{ p.title || p.kind }}</span>
                  <span class="px-2 py-0.5 rounded bg-[#f1ede5] text-[#544f46]">{{ p.state }}</span>
                </div>
                <p v-if="p.reason" class="text-[#544f46]">{{ p.reason }}</p>
                <pre class="p-2 rounded-lg bg-[#f7f5f0] text-[11px] text-[#544f46] overflow-x-auto">{{ JSON.stringify(p.after, null, 2) }}</pre>
                <div class="flex items-center gap-2 pt-1">
                  <button
                    @click="confirmHeProposal(p)"
                    :disabled="heActionBusy || !aiStatus?.he_manager.writes_enabled"
                    class="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-[#274338] text-[#fffdfa] font-medium disabled:opacity-40 cursor-pointer"
                  >
                    <Check class="w-3.5 h-3.5" />
                    <span>批准执行</span>
                  </button>
                  <button
                    @click="rejectHeProposal(p)"
                    :disabled="heActionBusy || !aiStatus?.he_manager.writes_enabled"
                    class="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-[#f1ede5] text-[#544f46] hover:text-[#c2593a] disabled:opacity-40 cursor-pointer"
                  >
                    <X class="w-3.5 h-3.5" />
                    <span>拒绝</span>
                  </button>
                </div>
              </div>
            </div>
          </div>

          <!-- Chat Stream -->
          <div class="paper-card rounded-2xl p-4 sm:p-5 flex flex-col gap-4 min-h-[420px]">
            <div class="flex-1 space-y-3 max-h-[460px] overflow-y-auto pr-1">
              <div v-if="heLoading" class="py-12 text-center text-xs text-[#847d72]">加载对话历史...</div>
              <div v-else-if="heMessages.length === 0" class="py-12 text-center text-xs text-[#847d72]">
                向 HE Manager Hermes 助手提问馆藏统计、查找重复、标签整理或发起操作提案
              </div>
              <div
                v-for="m in heMessages"
                :key="m.id"
                class="flex"
                :class="m.role === 'user' ? 'justify-end' : 'justify-start'"
              >
                <div
                  class="max-w-[85%] rounded-2xl px-4 py-2.5 text-sm whitespace-pre-wrap leading-relaxed"
                  :class="
                    m.role === 'user'
                      ? 'bg-[#274338] text-[#fffdfa]'
                      : 'bg-[#f7f5f0] border border-[#e5dfd3] text-[#1f1d19]'
                  "
                >
                  {{ m.content || (m.status === 'running' ? '正在思考与调用馆藏工具...' : '') }}
                </div>
              </div>

              <div v-if="heActiveRun" class="flex items-center justify-between gap-3 px-3.5 py-2.5 rounded-xl bg-[#e9f2ee] border border-[#c4ddd2] text-xs text-[#274338]">
                <span>Hermes 运行中（状态：{{ heActiveRun.status }}）...</span>
                <button
                  @click="stopHeRun"
                  class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#fffdfa] border border-[#c4ddd2] text-[#c2593a] cursor-pointer"
                >
                  <Square class="w-3 h-3" />
                  <span>停止</span>
                </button>
              </div>
            </div>

            <form @submit.prevent="sendHeMessage" class="flex gap-2.5 pt-3 border-t border-[#e5dfd3]">
              <input
                v-model="heInput"
                type="text"
                placeholder="输入指令给 HE Assistant（例如：帮我统计未读高分漫画并检查重复项）..."
                class="flex-1 px-4 py-2.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-sm text-[#1f1d19] focus:outline-none focus:border-[#274338]"
              />
              <button
                type="submit"
                :disabled="heActionBusy || Boolean(heActiveRun) || !heInput.trim()"
                class="inline-flex items-center gap-1.5 px-4 py-2.5 rounded-xl bg-[#274338] text-[#fffdfa] text-sm font-medium disabled:opacity-50 cursor-pointer"
              >
                <Send class="w-4 h-4" />
                <span>发送</span>
              </button>
            </form>
          </div>
        </div>
      </div>
    </section>

    <!-- TAB 4: MangaFinder Assistant -->
    <section v-else class="space-y-4">
      <div
        v-if="aiStatus && !aiStatus.mangafinder.admin_configured"
        class="paper-card rounded-2xl p-6 text-center space-y-3"
      >
        <p class="text-sm text-[#544f46]">
          MangaFinder AI 助手接口需要管理员会话。请在设置中填写 MangaFinder 管理员密码。
        </p>
        <RouterLink
          to="/settings"
          class="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-[#274338] text-[#fffdfa] text-sm font-medium"
        >
          前往设置填写管理员密码
        </RouterLink>
      </div>

      <div v-else class="paper-card rounded-2xl p-5 flex flex-col gap-4 min-h-[460px]">
        <div class="flex flex-wrap items-center justify-between gap-2 pb-3 border-b border-[#e5dfd3]">
          <div class="flex flex-wrap items-center gap-2">
            <span class="text-xs font-medium text-[#544f46]">快捷提问：</span>
            <button
              v-for="p in mfStarterPrompts"
              :key="p"
              @click="sendMfChat(p)"
              class="px-3 py-1 rounded-full text-xs bg-[#f7f5f0] hover:bg-[#e9f2ee] text-[#544f46] hover:text-[#274338] border border-[#e0d9cb] transition-colors cursor-pointer"
            >
              {{ p }}
            </button>
          </div>
          <div class="flex items-center gap-2 text-xs text-[#847d72]">
            <span v-if="mfModelName">模型：{{ mfModelName }}</span>
            <button
              v-if="mfMessages.length"
              @click="mfMessages = []; mfCitations = []; mfProposal = null"
              class="px-2.5 py-1 rounded-lg bg-[#f1ede5] text-[#544f46] hover:text-[#c2593a] cursor-pointer"
            >
              清空对话
            </button>
          </div>
        </div>

        <div class="flex-1 space-y-3 max-h-[460px] overflow-y-auto pr-1">
          <div v-if="mfMessages.length === 0" class="py-12 text-center text-xs text-[#847d72]">
            直接向 MangaFinder DeepSeek 助手询问作者追踪、新刊信号与作品档案，或生成元数据修改提案
          </div>

          <div
            v-for="(m, idx) in mfMessages"
            :key="idx"
            class="flex"
            :class="m.role === 'user' ? 'justify-end' : 'justify-start'"
          >
            <div
              class="max-w-[85%] rounded-2xl px-4 py-2.5 text-sm whitespace-pre-wrap leading-relaxed"
              :class="
                m.role === 'user'
                  ? 'bg-[#274338] text-[#fffdfa]'
                  : 'bg-[#f7f5f0] border border-[#e5dfd3] text-[#1f1d19]'
              "
            >
              {{ m.content }}
            </div>
          </div>

          <div v-if="mfLoading" class="text-xs text-[#847d72] px-2">MangaFinder 助手正在检索档案与生成回复...</div>

          <!-- Citations -->
          <div v-if="mfCitations.length" class="flex flex-wrap items-center gap-2 pt-2">
            <span class="text-xs text-[#847d72]">参考依据：</span>
            <a
              v-for="(c, idx) in mfCitations"
              :key="idx"
              :href="c.url"
              target="_blank"
              class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#f1ede5] hover:bg-[#e7e1d4] text-xs text-[#274338]"
            >
              <span>{{ c.label }}</span>
              <ExternalLink class="w-3 h-3" />
            </a>
          </div>

          <!-- Proposal Diff Card -->
          <div
            v-if="mfProposal"
            class="rounded-2xl border border-[#e7d09c] bg-[#fffaf0] p-4 space-y-3 text-xs"
          >
            <div class="flex items-center justify-between gap-2">
              <strong class="text-sm text-[#1f1d19]">{{ mfProposal.title }}</strong>
              <RouterLink
                v-if="!aiStatus?.mangafinder.writes_enabled"
                to="/settings"
                class="text-[#c2593a] hover:underline"
              >
                需先开启 MangaFinder 写授权 →
              </RouterLink>
            </div>
            <p class="text-[#544f46]">{{ mfProposal.reason }}</p>
            <div class="space-y-1.5">
              <div
                v-for="ch in mfProposal.changes"
                :key="ch.field"
                class="grid grid-cols-12 gap-2 px-3 py-1.5 rounded-lg bg-[#fffdfa] border border-[#e5dfd3]"
              >
                <span class="col-span-3 font-medium text-[#544f46]">{{ ch.field }}</span>
                <span class="col-span-4 text-[#847d72] line-through truncate">{{ ch.before }}</span>
                <span class="col-span-5 text-[#274338] font-medium truncate">→ {{ ch.after }}</span>
              </div>
            </div>
            <button
              @click="confirmMfProposal"
              :disabled="mfConfirming || !aiStatus?.mangafinder.writes_enabled"
              class="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-[#274338] text-[#fffdfa] font-medium disabled:opacity-40 cursor-pointer"
            >
              <Check class="w-3.5 h-3.5" />
              <span>{{ mfConfirming ? '应用中...' : '确认应用提案' }}</span>
            </button>
          </div>
        </div>

        <form @submit.prevent="sendMfChat()" class="flex gap-2.5 pt-3 border-t border-[#e5dfd3]">
          <input
            v-model="mfInput"
            type="text"
            placeholder="提问 MangaFinder 助手..."
            class="flex-1 px-4 py-2.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-sm text-[#1f1d19] focus:outline-none focus:border-[#274338]"
          />
          <button
            type="submit"
            :disabled="mfLoading || !mfInput.trim()"
            class="inline-flex items-center gap-1.5 px-4 py-2.5 rounded-xl bg-[#274338] text-[#fffdfa] text-sm font-medium disabled:opacity-50 cursor-pointer"
          >
            <Send class="w-4 h-4" />
            <span>发送</span>
          </button>
        </form>
      </div>
    </section>

    <WorkEditDrawer
      :item="editItem"
      @close="editItem = null"
      @updated="editItem = null; runCrossQuery()"
    />
  </div>
</template>
