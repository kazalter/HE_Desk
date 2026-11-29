<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { RouterLink, useRoute, useRouter } from 'vue-router'
import {
  Activity,
  Bookmark,
  Box,
  DownloadCloud,
  ExternalLink,
  FileText,
  Hammer,
  History,
  ListTodo,
  Pencil,
  Pin,
  PinOff,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Save,
  Search,
  Server,
  ShieldAlert,
  Square,
  Terminal,
  Trash2,
  X,
} from 'lucide-vue-next'
import {
  api,
  type DockerContainerItem,
  type DockerStatItem,
  type NavBookmarkItem,
  type NavServiceItem,
  type StackDetailResponse,
  type StackJob,
  type StackRevisionItem,
  type StackSummaryItem,
} from '../api/client'
import ServiceIcon from '../components/ServiceIcon.vue'
import { useAppStore } from '../stores/app'
import TasksView from './TasksView.vue'

type MainTab = 'nav' | 'stacks' | 'tasks'

const route = useRoute()
const router = useRouter()
const app = useAppStore()

const activeTab = ref<MainTab>(
  route.query.tab === 'stacks' || route.query.tab === 'tasks' ? route.query.tab : 'nav',
)

watch(activeTab, (tab) => {
  if (route.query.tab !== tab) {
    void router.replace({ query: { ...route.query, tab } })
  }
})

watch(
  () => route.query.tab,
  (tab) => {
    if (tab === 'nav' || tab === 'stacks' || tab === 'tasks') {
      activeTab.value = tab
    }
  },
)

// ==================== TAB 1: SERVICES & BOOKMARKS ====================
const servicesLoading = ref(true)
const probing = ref(false)
const services = ref<NavServiceItem[]>([])
const bookmarks = ref<NavBookmarkItem[]>([])
const probeResults = ref<
  Record<string, { ok: boolean; status: number | null; latency_ms: number; error?: string }>
>({})

const showServiceModal = ref(false)
const editingServiceId = ref<number | null>(null)
const savingService = ref(false)
const svcForm = ref({
  name: '',
  group_name: '媒体与内容',
  url: '',
  description: '',
  icon: '',
  ping_url: '',
  linked_stack: '',
  linked_container: '',
  pinned: false,
  sort_order: 100,
})

const showBookmarkModal = ref(false)
const savingBookmark = ref(false)
const bmForm = ref({
  name: '',
  group_name: '常用书签',
  abbr: '',
  url: '',
  sort_order: 100,
})

const groupedServices = computed(() => {
  const groups = new Map<string, NavServiceItem[]>()
  for (const s of services.value) {
    const g = s.group_name || '常用服务'
    if (!groups.has(g)) groups.set(g, [])
    groups.get(g)!.push(s)
  }
  return Array.from(groups.entries())
})

const groupedBookmarks = computed(() => {
  const groups = new Map<string, NavBookmarkItem[]>()
  for (const b of bookmarks.value) {
    const g = b.group_name || '常用书签'
    if (!groups.has(g)) groups.set(g, [])
    groups.get(g)!.push(b)
  }
  return Array.from(groups.entries())
})

async function loadServices() {
  servicesLoading.value = true
  try {
    const res = await api.servicesList()
    services.value = res.services
    bookmarks.value = res.bookmarks
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '加载服务列表失败', 'error')
  } finally {
    servicesLoading.value = false
  }
}

async function runProbe() {
  probing.value = true
  try {
    const res = await api.probeServices()
    probeResults.value = res.results
    app.notify('已完成全部服务可达性与延迟探测', 'success')
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '探测失败', 'error')
  } finally {
    probing.value = false
  }
}

function openCreateService() {
  editingServiceId.value = null
  svcForm.value = {
    name: '',
    group_name: '媒体与内容',
    url: 'http://192.168.0.101:',
    description: '',
    icon: '',
    ping_url: '',
    linked_stack: '',
    linked_container: '',
    pinned: true,
    sort_order: 100,
  }
  showServiceModal.value = true
}

function openEditService(s: NavServiceItem) {
  editingServiceId.value = s.id
  svcForm.value = {
    name: s.name,
    group_name: s.group_name,
    url: s.url,
    description: s.description,
    icon: s.icon,
    ping_url: s.ping_url || '',
    linked_stack: s.linked_stack || '',
    linked_container: s.linked_container || '',
    pinned: s.pinned,
    sort_order: s.sort_order,
  }
  showServiceModal.value = true
}

async function submitService() {
  if (!svcForm.value.name.trim() || !svcForm.value.url.trim()) return
  savingService.value = true
  try {
    const payload = {
      name: svcForm.value.name.trim(),
      group_name: svcForm.value.group_name.trim() || '常用服务',
      url: svcForm.value.url.trim(),
      description: svcForm.value.description.trim(),
      icon: svcForm.value.icon.trim(),
      ping_url: svcForm.value.ping_url.trim() || null,
      linked_stack: svcForm.value.linked_stack.trim() || null,
      linked_container: svcForm.value.linked_container.trim() || null,
      pinned: svcForm.value.pinned,
      sort_order: svcForm.value.sort_order,
    }
    if (editingServiceId.value !== null) {
      await api.updateService(editingServiceId.value, payload)
      app.notify('已更新服务配置', 'success')
    } else {
      await api.createService(payload)
      app.notify('已添加服务卡片', 'success')
    }
    showServiceModal.value = false
    await loadServices()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '保存服务失败', 'error')
  } finally {
    savingService.value = false
  }
}

async function toggleServicePin(s: NavServiceItem) {
  try {
    await api.updateService(s.id, {
      ...s,
      pinned: !s.pinned,
    })
    await loadServices()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '切换置顶失败', 'error')
  }
}

async function removeService(s: NavServiceItem) {
  try {
    await api.deleteService(s.id)
    app.notify(`已移除服务「${s.name}」`, 'success')
    await loadServices()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '删除失败', 'error')
  }
}

async function submitBookmark() {
  if (!bmForm.value.name.trim() || !bmForm.value.url.trim()) return
  savingBookmark.value = true
  try {
    await api.createBookmark({
      name: bmForm.value.name.trim(),
      group_name: bmForm.value.group_name.trim() || '常用书签',
      abbr: bmForm.value.abbr.trim(),
      url: bmForm.value.url.trim(),
      sort_order: bmForm.value.sort_order,
    })
    showBookmarkModal.value = false
    bmForm.value = { name: '', group_name: '常用书签', abbr: '', url: '', sort_order: 100 }
    app.notify('已添加书签', 'success')
    await loadServices()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '添加书签失败', 'error')
  } finally {
    savingBookmark.value = false
  }
}

async function removeBookmark(id: number) {
  try {
    await api.deleteBookmark(id)
    await loadServices()
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '删除书签失败', 'error')
  }
}

// ==================== TAB 2: CUSTOM DOCKGE STACKS CONSOLE ====================
const stacksLoading = ref(false)
const stacksDir = ref('/opt/stacks')
const dockerWritesEnabled = ref(false)
const stacks = ref<StackSummaryItem[]>([])
const unmanagedContainers = ref<DockerContainerItem[]>([])
const containerStats = ref<Record<string, DockerStatItem>>({})
const stackSearch = ref('')

const selectedStackName = ref<string | null>(null)
const showUnmanaged = ref(false)
const stackDetail = ref<StackDetailResponse | null>(null)
const detailLoading = ref(false)
const editorTab = ref<'compose' | 'env'>('compose')
const composeDraft = ref('')
const envDraft = ref('')
const savingStack = ref(false)

const activeJob = ref<StackJob | null>(null)
let jobPollTimer: ReturnType<typeof setInterval> | null = null

const showLogsModal = ref(false)
const logsTitle = ref('')
const logsText = ref('')
const logsLoading = ref(false)
const logsAutoRefresh = ref(false)
const logsTarget = ref<{ kind: 'stack' | 'container'; id: string }>({ kind: 'stack', id: '' })
let logsTimer: ReturnType<typeof setInterval> | null = null

const showRevisionsModal = ref(false)
const revisions = ref<StackRevisionItem[]>([])
const revisionsLoading = ref(false)

const showCreateStackModal = ref(false)
const newStackForm = ref({
  name: '',
  compose_filename: 'compose.yaml',
  compose_content:
    'services:\n  app:\n    image: nginx:alpine\n    restart: unless-stopped\n    ports:\n      - "8088:80"\n',
  env_content: '',
  deploy: false,
})
const creatingStack = ref(false)

const showDeleteStackModal = ref(false)
const deleteConfirmName = ref('')
const deleteRemoveFiles = ref(false)
const deletingStack = ref(false)

const filteredStacks = computed(() => {
  const q = stackSearch.value.trim().toLowerCase()
  if (!q) return stacks.value
  return stacks.value.filter(
    (s) =>
      s.name.toLowerCase().includes(q) ||
      s.containers.some((c) => c.name.toLowerCase().includes(q) || c.image.toLowerCase().includes(q)),
  )
})

function stopJobPolling() {
  if (jobPollTimer) {
    clearInterval(jobPollTimer)
    jobPollTimer = null
  }
}

function stopLogsPolling() {
  if (logsTimer) {
    clearInterval(logsTimer)
    logsTimer = null
  }
}

onBeforeUnmount(() => {
  stopJobPolling()
  stopLogsPolling()
})

async function loadStacks(preserveSelection = true) {
  stacksLoading.value = true
  try {
    const [res, statsRes] = await Promise.all([
      api.stacksList(),
      api.dockerStats().catch(() => ({ stats: {} })),
    ])
    stacksDir.value = res.stacks_dir
    dockerWritesEnabled.value = res.docker_writes_enabled
    stacks.value = res.stacks
    unmanagedContainers.value = res.unmanaged_containers
    containerStats.value = statsRes.stats

    const qStack = typeof route.query.stack === 'string' ? route.query.stack : null
    if (qStack && stacks.value.some((s) => s.name === qStack)) {
      await selectStack(qStack)
    } else if (!preserveSelection || !selectedStackName.value) {
      if (stacks.value.length > 0 && !showUnmanaged.value) {
        await selectStack(stacks.value[0].name)
      }
    } else if (selectedStackName.value && !showUnmanaged.value) {
      await selectStack(selectedStackName.value)
    }
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '加载 Stacks 失败', 'error')
  } finally {
    stacksLoading.value = false
  }
}

async function selectStack(name: string) {
  showUnmanaged.value = false
  selectedStackName.value = name
  detailLoading.value = true
  try {
    const d = await api.stackDetail(name)
    stackDetail.value = d
    composeDraft.value = d.compose_content
    envDraft.value = d.env_content
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : `读取 ${name} 失败`, 'error')
  } finally {
    detailLoading.value = false
  }
}

function startJobPolling(jobId: string) {
  stopJobPolling()
  const poll = async () => {
    try {
      const job = await api.stackJob(jobId)
      activeJob.value = job
      if (job.status !== 'running') {
        stopJobPolling()
        await loadStacks(true)
        await loadServices()
        if (job.status === 'ok') {
          app.notify(`${job.stack_name} ${job.action} 执行完成`, 'success')
        } else {
          app.notify(`${job.stack_name} ${job.action} 执行失败 (code ${job.exit_code})`, 'error')
        }
      }
    } catch {
      stopJobPolling()
    }
  }
  void poll()
  jobPollTimer = setInterval(() => void poll(), 800)
}

async function saveCurrentStack(deploy = false) {
  if (!stackDetail.value) return
  savingStack.value = true
  try {
    const res = await api.saveStack(stackDetail.value.name, {
      compose_content: composeDraft.value,
      env_content: envDraft.value,
      deploy,
    })
    app.notify(deploy ? '已保存配置并开始部署' : '已保存配置（已自动创建历史快照）', 'success')
    if (res.job_id) {
      startJobPolling(res.job_id)
    } else {
      await selectStack(stackDetail.value.name)
    }
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '保存失败（请检查写授权）', 'error')
  } finally {
    savingStack.value = false
  }
}

async function triggerStackAction(
  action: 'up' | 'up_build' | 'down' | 'restart' | 'pull' | 'stop' | 'start',
) {
  if (!stackDetail.value) return
  try {
    const res = await api.stackAction(stackDetail.value.name, action)
    startJobPolling(res.job_id)
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '触发操作失败', 'error')
  }
}

async function openStackLogs() {
  if (!stackDetail.value) return
  logsTarget.value = { kind: 'stack', id: stackDetail.value.name }
  logsTitle.value = `Stack 日志：${stackDetail.value.name}`
  showLogsModal.value = true
  await refreshLogs()
}

async function openContainerLogs(c: DockerContainerItem) {
  logsTarget.value = { kind: 'container', id: c.id }
  logsTitle.value = `容器日志：${c.name}`
  showLogsModal.value = true
  await refreshLogs()
}

async function refreshLogs() {
  logsLoading.value = true
  try {
    if (logsTarget.value.kind === 'stack') {
      const res = await api.stackLogs(logsTarget.value.id, 300)
      logsText.value = res.logs || '(暂无日志输出)'
    } else {
      const res = await api.containerLogs(logsTarget.value.id, 300)
      logsText.value = res.logs || '(暂无日志输出)'
    }
  } catch (e: unknown) {
    logsText.value = e instanceof Error ? e.message : '读取日志失败'
  } finally {
    logsLoading.value = false
  }
}

watch(logsAutoRefresh, (enabled) => {
  stopLogsPolling()
  if (enabled && showLogsModal.value) {
    logsTimer = setInterval(() => void refreshLogs(), 2500)
  }
})

watch(showLogsModal, (open) => {
  if (!open) {
    logsAutoRefresh.value = false
    stopLogsPolling()
  }
})

async function openRevisions() {
  if (!stackDetail.value) return
  showRevisionsModal.value = true
  revisionsLoading.value = true
  try {
    const res = await api.stackRevisions(stackDetail.value.name)
    revisions.value = res.revisions
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '读取历史版本失败', 'error')
  } finally {
    revisionsLoading.value = false
  }
}

async function applyRollback(revId: number) {
  if (!stackDetail.value) return
  try {
    await api.rollbackStack(stackDetail.value.name, revId)
    showRevisionsModal.value = false
    app.notify(`已恢复历史快照 #${revId}`, 'success')
    await selectStack(stackDetail.value.name)
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '回滚失败', 'error')
  }
}

async function submitCreateStack() {
  if (!newStackForm.value.name.trim() || !newStackForm.value.compose_content.trim()) return
  creatingStack.value = true
  try {
    const name = newStackForm.value.name.trim()
    const res = await api.createStack({
      name,
      compose_filename: newStackForm.value.compose_filename,
      compose_content: newStackForm.value.compose_content,
      env_content: newStackForm.value.env_content,
      deploy: newStackForm.value.deploy,
    })
    showCreateStackModal.value = false
    app.notify(`已创建 Stack「${name}」`, 'success')
    await loadStacks(false)
    await selectStack(name)
    if (res.job_id) {
      startJobPolling(res.job_id)
    }
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '创建 Stack 失败', 'error')
  } finally {
    creatingStack.value = false
  }
}

async function submitDeleteStack() {
  if (!stackDetail.value) return
  deletingStack.value = true
  try {
    const targetName = stackDetail.value.name
    await api.deleteStack(targetName, deleteConfirmName.value.trim(), deleteRemoveFiles.value)
    showDeleteStackModal.value = false
    deleteConfirmName.value = ''
    deleteRemoveFiles.value = false
    selectedStackName.value = null
    stackDetail.value = null
    app.notify(`已清理 Stack「${targetName}」`, 'success')
    await loadStacks(false)
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '删除 Stack 失败', 'error')
  } finally {
    deletingStack.value = false
  }
}

async function actContainer(id: string, action: 'start' | 'stop' | 'restart') {
  try {
    await api.containerAction(id, action)
    app.notify(`容器已执行 ${action}`, 'success')
    await Promise.all([loadStacks(true), loadServices()])
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '容器操作失败（请检查写授权）', 'error')
  }
}

function stackStatusClass(status: string) {
  if (status === 'active') return 'bg-[#2e7d5b]'
  if (status === 'partial') return 'bg-[#c58b2a]'
  if (status === 'inactive') return 'bg-[#c2593a]'
  return 'bg-[#b5ada0]'
}

function containerBadgeClass(c: DockerContainerItem) {
  const st = c.status.toLowerCase()
  if (c.state === 'running' && !st.includes('unhealthy')) {
    return 'bg-[#e9f2ee] text-[#274338] border-[#c4ddd2]'
  }
  if (st.includes('unhealthy')) {
    return 'bg-[#faeae4] text-[#c2593a] border-[#ecc3b6]'
  }
  return 'bg-[#fbf2dd] text-[#986317] border-[#e7d09c]'
}

function liveServiceDot(st: string) {
  if (st === 'running') return 'bg-[#2e7d5b]'
  if (st === 'unhealthy') return 'bg-[#c2593a]'
  if (st === 'stopped') return 'bg-[#c58b2a]'
  return 'bg-[#b5ada0]'
}

watch(activeTab, (tab) => {
  if (tab === 'stacks' && stacks.value.length === 0) {
    void loadStacks(true)
  }
})

onMounted(async () => {
  await loadServices()
  if (activeTab.value === 'stacks' || typeof route.query.stack === 'string') {
    await loadStacks(true)
  }
})
</script>

<template>
  <div class="space-y-6">
    <!-- Header -->
    <section class="flex flex-col lg:flex-row lg:items-end justify-between gap-4 pb-5 border-b border-[#e5dfd3]">
      <div>
        <div class="text-[11px] font-semibold uppercase tracking-[0.18em] text-[#c2593a]">
          Services, Stacks &amp; Task Pipelines
        </div>
        <h1 class="font-display text-2xl sm:text-3xl font-semibold text-[#1f1d19] tracking-tight mt-1">
          服务中心与 Stacks 控制台
        </h1>
        <p class="text-sm text-[#544f46] mt-1">
          替代 Homepage 与 Dockge：集中管理所有自托管服务入口、常用书签、Docker Compose 编排与媒体任务队列
        </p>
      </div>

      <!-- Mode Tabs -->
      <div class="flex flex-wrap items-center gap-1.5 bg-[#f1ede5] p-1 rounded-xl border border-[#e5dfd3] text-xs sm:text-sm">
        <button
          @click="activeTab = 'nav'"
          class="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg cursor-pointer transition-colors"
          :class="
            activeTab === 'nav'
              ? 'bg-[#274338] text-[#fffdfa] font-medium shadow-xs'
              : 'text-[#544f46] hover:text-[#1f1d19]'
          "
        >
          <Server class="w-3.5 h-3.5" />
          <span>服务导航</span>
        </button>
        <button
          @click="activeTab = 'stacks'"
          class="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg cursor-pointer transition-colors"
          :class="
            activeTab === 'stacks'
              ? 'bg-[#274338] text-[#fffdfa] font-medium shadow-xs'
              : 'text-[#544f46] hover:text-[#1f1d19]'
          "
        >
          <Box class="w-3.5 h-3.5" />
          <span>Stacks 控制台</span>
        </button>
        <button
          @click="activeTab = 'tasks'"
          class="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg cursor-pointer transition-colors"
          :class="
            activeTab === 'tasks'
              ? 'bg-[#274338] text-[#fffdfa] font-medium shadow-xs'
              : 'text-[#544f46] hover:text-[#1f1d19]'
          "
        >
          <ListTodo class="w-3.5 h-3.5" />
          <span>媒体任务管线</span>
        </button>
      </div>
    </section>

    <!-- TAB 1: SERVICES LAUNCHER & BOOKMARKS -->
    <section v-if="activeTab === 'nav'" class="space-y-6">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex flex-wrap items-center gap-2">
          <button
            @click="openCreateService"
            class="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-[#274338] hover:bg-[#1d332a] text-[#fffdfa] text-xs font-medium cursor-pointer"
          >
            <Plus class="w-3.5 h-3.5" />
            <span>添加服务</span>
          </button>
          <button
            @click="showBookmarkModal = true"
            class="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-[#fffdfa] hover:bg-[#f1ede5] border border-[#dcd5c7] text-[#1f1d19] text-xs font-medium cursor-pointer"
          >
            <Bookmark class="w-3.5 h-3.5" />
            <span>添加书签</span>
          </button>
        </div>

        <button
          @click="runProbe"
          :disabled="probing"
          class="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-[#e9f2ee] hover:bg-[#dcebe4] border border-[#c4ddd2] text-[#274338] text-xs font-medium cursor-pointer disabled:opacity-50"
        >
          <Activity class="w-3.5 h-3.5" :class="{ 'animate-pulse': probing }" />
          <span>{{ probing ? '正在探测延迟...' : '探测全部延迟' }}</span>
        </button>
      </div>

      <div v-if="servicesLoading" class="py-12 text-center text-sm text-[#847d72]">正在加载服务导航...</div>

      <template v-else>
        <div v-for="[groupName, list] in groupedServices" :key="groupName" class="space-y-3">
          <h2 class="text-xs font-semibold uppercase tracking-wider text-[#847d72]">
            {{ groupName }} ({{ list.length }})
          </h2>

          <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4">
            <article
              v-for="s in list"
              :key="s.id"
              class="paper-card paper-card-hover rounded-2xl p-4 flex flex-col justify-between gap-3"
            >
              <div class="flex items-start gap-3">
                <a
                  :href="s.url"
                  target="_blank"
                  class="w-11 h-11 rounded-xl bg-[#f1ede5] border border-[#e5dfd3] flex items-center justify-center shrink-0 overflow-hidden"
                >
                  <ServiceIcon :icon="s.icon" :name="s.name" />
                </a>

                <div class="min-w-0 flex-1">
                  <div class="flex items-center justify-between gap-2">
                    <a
                      :href="s.url"
                      target="_blank"
                      class="font-display text-sm font-semibold text-[#1f1d19] hover:text-[#274338] truncate inline-flex items-center gap-1"
                    >
                      <span class="truncate">{{ s.name }}</span>
                      <ExternalLink class="w-3 h-3 text-[#847d72] shrink-0" />
                    </a>
                    <span
                      class="w-2.5 h-2.5 rounded-full shrink-0"
                      :class="liveServiceDot(s.live_status)"
                      :title="s.container_status_text || s.live_status"
                    ></span>
                  </div>
                  <p class="text-xs text-[#544f46] line-clamp-2 mt-0.5">{{ s.description || s.url }}</p>
                </div>
              </div>

              <div class="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-[#efeae0] text-[11px]">
                <div class="flex items-center gap-1.5 text-[#847d72] tabular-nums">
                  <button
                    v-if="s.linked_stack"
                    @click="activeTab = 'stacks'; selectStack(s.linked_stack!)"
                    class="px-2 py-0.5 rounded-md bg-[#f7f5f0] hover:bg-[#ebe5d9] border border-[#e5dfd3] text-[#544f46] cursor-pointer"
                  >
                    Stack: {{ s.linked_stack }}
                  </button>
                  <span
                    v-if="probeResults[String(s.id)]"
                    class="px-1.5 py-0.5 rounded-md"
                    :class="
                      probeResults[String(s.id)].ok
                        ? 'bg-[#e9f2ee] text-[#274338]'
                        : 'bg-[#faeae4] text-[#c2593a]'
                    "
                  >
                    {{
                      probeResults[String(s.id)].ok
                        ? `${probeResults[String(s.id)].latency_ms}ms`
                        : '离线'
                    }}
                  </span>
                </div>

                <div class="flex items-center gap-1 ml-auto">
                  <button
                    v-if="s.container_id && app.writes.docker_enabled"
                    @click="actContainer(s.container_id, s.live_status === 'running' ? 'restart' : 'start')"
                    class="p-1.5 rounded-lg bg-[#f7f5f0] hover:bg-[#e9f2ee] text-[#274338] border border-[#e5dfd3] cursor-pointer"
                    :title="s.live_status === 'running' ? '重启容器' : '启动容器'"
                  >
                    <RotateCcw v-if="s.live_status === 'running'" class="w-3 h-3" />
                    <Play v-else class="w-3 h-3" />
                  </button>
                  <button
                    @click="toggleServicePin(s)"
                    class="p-1.5 rounded-lg border cursor-pointer"
                    :class="
                      s.pinned
                        ? 'bg-[#fbf2dd] text-[#986317] border-[#e7d09c]'
                        : 'bg-[#f7f5f0] text-[#847d72] border-[#e5dfd3]'
                    "
                    :title="s.pinned ? '取消首页置顶' : '置顶到总览首页'"
                  >
                    <Pin v-if="s.pinned" class="w-3 h-3" />
                    <PinOff v-else class="w-3 h-3" />
                  </button>
                  <button
                    @click="openEditService(s)"
                    class="p-1.5 rounded-lg bg-[#f7f5f0] hover:bg-[#ebe5d9] text-[#544f46] border border-[#e5dfd3] cursor-pointer"
                    title="编辑服务"
                  >
                    <Pencil class="w-3 h-3" />
                  </button>
                  <button
                    @click="removeService(s)"
                    class="p-1.5 rounded-lg bg-[#f7f5f0] hover:bg-[#faeae4] text-[#847d72] hover:text-[#c2593a] border border-[#e5dfd3] cursor-pointer"
                    title="移除服务"
                  >
                    <Trash2 class="w-3 h-3" />
                  </button>
                </div>
              </div>
            </article>
          </div>
        </div>

        <!-- Bookmarks Strip -->
        <div v-if="groupedBookmarks.length" class="space-y-3 pt-2">
          <h2 class="text-xs font-semibold uppercase tracking-wider text-[#847d72]">常用书签</h2>
          <div class="grid grid-cols-1 md:grid-cols-3 gap-4">
            <div
              v-for="[bGroup, bList] in groupedBookmarks"
              :key="bGroup"
              class="paper-card rounded-2xl p-4 space-y-2.5"
            >
              <div class="text-xs font-semibold text-[#544f46]">{{ bGroup }}</div>
              <div class="flex flex-wrap gap-2">
                <div
                  v-for="bm in bList"
                  :key="bm.id"
                  class="inline-flex items-center gap-1.5 pl-2 pr-1.5 py-1.5 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3] text-xs group"
                >
                  <a :href="bm.url" target="_blank" class="inline-flex items-center gap-2 text-[#1f1d19] hover:text-[#274338] font-medium">
                    <span class="px-1.5 py-0.5 rounded bg-[#e9f2ee] text-[#274338] text-[10px] font-bold">
                      {{ bm.abbr || bm.name.slice(0, 2).toUpperCase() }}
                    </span>
                    <span>{{ bm.name }}</span>
                  </a>
                  <button
                    @click="removeBookmark(bm.id)"
                    class="opacity-40 group-hover:opacity-100 p-0.5 text-[#847d72] hover:text-[#c2593a] cursor-pointer"
                    title="删除书签"
                  >
                    <X class="w-3 h-3" />
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>
      </template>
    </section>

    <!-- TAB 2: CUSTOM DOCKGE STACKS CONSOLE -->
    <section v-else-if="activeTab === 'stacks'" class="space-y-4">
      <div
        v-if="!dockerWritesEnabled"
        class="rounded-2xl bg-[#fbf2dd] border border-[#e7d09c] px-4 py-3 flex flex-wrap items-center justify-between gap-2 text-xs text-[#986317]"
      >
        <span class="inline-flex items-center gap-1.5 font-medium">
          <ShieldAlert class="w-4 h-4 shrink-0" />
          当前为只读安全模式，仅可浏览编排文件与容器日志；启停容器、部署或修改 YAML 需先开启授权。
        </span>
        <RouterLink to="/settings" class="font-semibold underline hover:text-[#6f470e]">
          前往设置开启 Docker 写授权 →
        </RouterLink>
      </div>

      <div class="grid grid-cols-1 lg:grid-cols-12 gap-5 items-start">
        <!-- Left Stack Directory -->
        <aside class="lg:col-span-4 xl:col-span-3 paper-card rounded-2xl p-3.5 space-y-3">
          <div class="flex items-center justify-between gap-2">
            <span class="text-xs font-semibold uppercase tracking-wider text-[#847d72]">
              Stacks ({{ stacks.length }})
            </span>
            <div class="flex items-center gap-1.5">
              <button
                @click="loadStacks(true)"
                class="p-1.5 rounded-lg bg-[#f7f5f0] hover:bg-[#ebe5d9] text-[#544f46] border border-[#e5dfd3] cursor-pointer"
                title="刷新"
              >
                <RefreshCw class="w-3.5 h-3.5" :class="{ 'animate-spin': stacksLoading }" />
              </button>
              <button
                v-if="dockerWritesEnabled"
                @click="showCreateStackModal = true"
                class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#274338] text-[#fffdfa] text-xs font-medium cursor-pointer"
              >
                <Plus class="w-3.5 h-3.5" />
                <span>新建</span>
              </button>
            </div>
          </div>

          <div class="relative">
            <Search class="w-3.5 h-3.5 text-[#847d72] absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              v-model="stackSearch"
              placeholder="筛选 Stack 或镜像..."
              class="w-full pl-8 pr-3 py-1.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-xs text-[#1f1d19] focus:outline-none focus:border-[#274338]"
            />
          </div>

          <div class="space-y-1 max-h-[420px] overflow-y-auto pr-1">
            <button
              v-for="st in filteredStacks"
              :key="st.name"
              @click="selectStack(st.name)"
              class="w-full flex items-center justify-between gap-2 px-3 py-2 rounded-xl text-left text-xs transition-colors cursor-pointer"
              :class="
                !showUnmanaged && selectedStackName === st.name
                  ? 'bg-[#e9f2ee] text-[#274338] font-semibold'
                  : 'hover:bg-[#f1ede5] text-[#1f1d19]'
              "
            >
              <div class="flex items-center gap-2 min-w-0">
                <span class="w-2 h-2 rounded-full shrink-0" :class="stackStatusClass(st.status)"></span>
                <span class="truncate">{{ st.name }}</span>
                <span v-if="st.is_self" class="px-1 py-0.2 rounded bg-[#f1ede5] text-[10px] text-[#847d72]">self</span>
              </div>
              <span class="text-[11px] tabular-nums text-[#847d72] shrink-0">
                {{ st.running_count }}/{{ st.total_count }}
              </span>
            </button>
          </div>

          <div v-if="unmanagedContainers.length" class="pt-2 border-t border-[#e5dfd3]">
            <button
              @click="showUnmanaged = true"
              class="w-full flex items-center justify-between px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer"
              :class="
                showUnmanaged
                  ? 'bg-[#e9f2ee] text-[#274338] font-semibold'
                  : 'bg-[#f7f5f0] hover:bg-[#ebe5d9] text-[#544f46]'
              "
            >
              <span>目录外独立容器</span>
              <span class="tabular-nums font-medium">{{ unmanagedContainers.length }}</span>
            </button>
          </div>
        </aside>

        <!-- Right Stack / Unmanaged Workspace -->
        <div class="lg:col-span-8 xl:col-span-9 space-y-4">
          <!-- Unmanaged Containers List -->
          <div v-if="showUnmanaged" class="paper-card rounded-2xl p-5 space-y-4">
            <div>
              <h2 class="font-display text-lg font-semibold text-[#1f1d19]">目录外独立容器</h2>
              <p class="text-xs text-[#847d72] mt-0.5">不在 {{ stacksDir }} 下的活跃或已退出容器（含通过其它路径部署的容器）</p>
            </div>
            <div class="space-y-2.5">
              <div
                v-for="c in unmanagedContainers"
                :key="c.id"
                class="p-3.5 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3] flex flex-col sm:flex-row sm:items-center justify-between gap-3 text-xs"
              >
                <div class="min-w-0 space-y-1">
                  <div class="flex flex-wrap items-center gap-2">
                    <strong class="text-sm text-[#1f1d19]">{{ c.name }}</strong>
                    <span class="px-2 py-0.5 rounded-md border text-[11px]" :class="containerBadgeClass(c)">
                      {{ c.status }}
                    </span>
                    <span v-if="c.project" class="px-2 py-0.5 rounded bg-[#fffdfa] border border-[#e5dfd3] text-[#847d72]">
                      project: {{ c.project }}
                    </span>
                  </div>
                  <div class="text-[#544f46] truncate">{{ c.image }}</div>
                  <div v-if="containerStats[c.name]" class="text-[#847d72] tabular-nums">
                    CPU {{ containerStats[c.name].cpu }} · MEM {{ containerStats[c.name].mem_usage }}
                  </div>
                </div>
                <div class="flex flex-wrap items-center gap-1.5 shrink-0">
                  <button
                    @click="openContainerLogs(c)"
                    class="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-[#fffdfa] border border-[#dcd5c7] text-[#1f1d19] cursor-pointer"
                  >
                    <FileText class="w-3.5 h-3.5" />
                    <span>日志</span>
                  </button>
                  <template v-if="dockerWritesEnabled">
                    <button
                      v-if="c.state !== 'running'"
                      @click="actContainer(c.id, 'start')"
                      class="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-[#274338] text-[#fffdfa] cursor-pointer"
                    >
                      <Play class="w-3.5 h-3.5" /> 启动
                    </button>
                    <button
                      v-else
                      @click="actContainer(c.id, 'restart')"
                      class="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-[#e9f2ee] text-[#274338] border border-[#c4ddd2] cursor-pointer"
                    >
                      <RotateCcw class="w-3.5 h-3.5" /> 重启
                    </button>
                    <button
                      v-if="c.state === 'running' && c.name !== 'he-desk'"
                      @click="actContainer(c.id, 'stop')"
                      class="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-[#faeae4] text-[#c2593a] border border-[#ecc3b6] cursor-pointer"
                    >
                      <Square class="w-3.5 h-3.5" /> 停止
                    </button>
                  </template>
                </div>
              </div>
            </div>
          </div>

          <!-- Selected Stack Detail Workspace -->
          <div v-else-if="detailLoading" class="paper-card rounded-2xl py-16 text-center text-sm text-[#847d72]">
            正在读取 Stack 编排详情...
          </div>

          <template v-else-if="stackDetail">
            <div class="paper-card rounded-2xl p-5 space-y-4">
              <!-- Stack Top Action Header -->
              <div class="flex flex-wrap items-start justify-between gap-3 pb-4 border-b border-[#e5dfd3]">
                <div>
                  <div class="flex items-center gap-2">
                    <span class="w-2.5 h-2.5 rounded-full" :class="stackStatusClass(stackDetail.status)"></span>
                    <h2 class="font-display text-xl font-semibold text-[#1f1d19]">{{ stackDetail.name }}</h2>
                    <span class="px-2 py-0.5 rounded-md bg-[#f1ede5] text-[11px] text-[#544f46]">
                      {{ stackDetail.compose_filename || '无 Compose 文件' }}
                    </span>
                    <span v-if="stackDetail.is_self" class="px-2 py-0.5 rounded-md bg-[#fbf2dd] text-[#986317] text-[11px]">
                      自身服务（禁止 down/stop）
                    </span>
                  </div>
                </div>

                <div class="flex flex-wrap items-center gap-1.5 text-xs">
                  <button
                    @click="openStackLogs"
                    class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#f1ede5] hover:bg-[#ebe5d9] text-[#1f1d19] cursor-pointer"
                  >
                    <FileText class="w-3.5 h-3.5" />
                    <span>实时日志</span>
                  </button>
                  <button
                    @click="openRevisions"
                    class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#f1ede5] hover:bg-[#ebe5d9] text-[#1f1d19] cursor-pointer"
                  >
                    <History class="w-3.5 h-3.5" />
                    <span>历史快照</span>
                  </button>
                  <template v-if="dockerWritesEnabled && stackDetail.compose_filename">
                    <button
                      @click="triggerStackAction('up')"
                      class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#274338] hover:bg-[#1d332a] text-[#fffdfa] font-medium cursor-pointer"
                    >
                      <Play class="w-3.5 h-3.5" />
                      <span>启动 up -d</span>
                    </button>
                    <button
                      @click="triggerStackAction('up_build')"
                      class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#e9f2ee] hover:bg-[#dcebe4] border border-[#c4ddd2] text-[#274338] font-medium cursor-pointer"
                    >
                      <Hammer class="w-3.5 h-3.5" />
                      <span>构建部署</span>
                    </button>
                    <button
                      @click="triggerStackAction('restart')"
                      class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#fffdfa] hover:bg-[#f1ede5] border border-[#dcd5c7] text-[#1f1d19] cursor-pointer"
                    >
                      <RotateCcw class="w-3.5 h-3.5" />
                      <span>重启</span>
                    </button>
                    <button
                      @click="triggerStackAction('pull')"
                      class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#fffdfa] hover:bg-[#f1ede5] border border-[#dcd5c7] text-[#1f1d19] cursor-pointer"
                    >
                      <DownloadCloud class="w-3.5 h-3.5" />
                      <span>Pull</span>
                    </button>
                    <button
                      v-if="!stackDetail.is_self"
                      @click="triggerStackAction('down')"
                      class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#faeae4] hover:bg-[#f5dcd3] border border-[#ecc3b6] text-[#c2593a] cursor-pointer"
                    >
                      <Square class="w-3.5 h-3.5" />
                      <span>Down</span>
                    </button>
                    <button
                      v-if="!stackDetail.is_self"
                      @click="showDeleteStackModal = true; deleteConfirmName = ''"
                      class="p-1.5 rounded-xl bg-[#fffdfa] hover:bg-[#faeae4] border border-[#dcd5c7] text-[#847d72] hover:text-[#c2593a] cursor-pointer"
                      title="卸载清理 Stack"
                    >
                      <Trash2 class="w-3.5 h-3.5" />
                    </button>
                  </template>
                </div>
              </div>

              <!-- Containers in Stack -->
              <div v-if="stackDetail.containers.length" class="grid grid-cols-1 md:grid-cols-2 gap-3 text-xs">
                <div
                  v-for="c in stackDetail.containers"
                  :key="c.id"
                  class="p-3 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3] space-y-2"
                >
                  <div class="flex items-center justify-between gap-2">
                    <div class="font-semibold text-[#1f1d19] truncate">{{ c.service || c.name }}</div>
                    <span class="px-2 py-0.5 rounded-md border text-[11px] shrink-0" :class="containerBadgeClass(c)">
                      {{ c.state }}
                    </span>
                  </div>
                  <div class="text-[11px] text-[#544f46] truncate">{{ c.image }}</div>
                  <div class="text-[11px] text-[#847d72] truncate">{{ c.status }}</div>
                  <div v-if="containerStats[c.name]" class="text-[11px] text-[#274338] tabular-nums">
                    CPU {{ containerStats[c.name].cpu }} · MEM {{ containerStats[c.name].mem_usage }}
                  </div>
                  <div class="flex items-center gap-1.5 pt-1">
                    <button
                      @click="openContainerLogs(c)"
                      class="px-2 py-1 rounded-lg bg-[#fffdfa] border border-[#dcd5c7] text-[11px] text-[#544f46] hover:text-[#1f1d19] cursor-pointer"
                    >
                      日志
                    </button>
                    <button
                      v-if="dockerWritesEnabled && c.name !== 'he-desk'"
                      @click="actContainer(c.id, c.state === 'running' ? 'restart' : 'start')"
                      class="px-2 py-1 rounded-lg bg-[#e9f2ee] border border-[#c4ddd2] text-[11px] text-[#274338] cursor-pointer"
                    >
                      {{ c.state === 'running' ? '重启' : '启动' }}
                    </button>
                  </div>
                </div>
              </div>

              <!-- Streaming Job Terminal Output -->
              <div
                v-if="activeJob && activeJob.stack_name === stackDetail.name"
                class="rounded-xl bg-[#1f1d19] text-[#f7f5f0] p-3.5 text-xs space-y-2"
              >
                <div class="flex items-center justify-between">
                  <span class="inline-flex items-center gap-1.5 font-mono font-semibold">
                    <Terminal class="w-3.5 h-3.5" />
                    {{ activeJob.stack_name }} · {{ activeJob.action }} ({{ activeJob.status }})
                  </span>
                  <button @click="activeJob = null" class="text-[#b5ada0] hover:text-white cursor-pointer">
                    <X class="w-3.5 h-3.5" />
                  </button>
                </div>
                <pre class="font-mono text-[11px] leading-relaxed max-h-56 overflow-y-auto whitespace-pre-wrap break-all">{{ activeJob.output }}</pre>
              </div>

              <!-- Compose & .env Editor -->
              <div class="space-y-3 pt-1">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div class="flex items-center gap-1 bg-[#f1ede5] p-1 rounded-xl border border-[#e5dfd3] text-xs">
                    <button
                      @click="editorTab = 'compose'"
                      class="px-3 py-1 rounded-lg cursor-pointer"
                      :class="editorTab === 'compose' ? 'bg-[#fffdfa] text-[#274338] font-semibold shadow-xs' : 'text-[#544f46]'"
                    >
                      {{ stackDetail.compose_filename || 'compose.yaml' }}
                    </button>
                    <button
                      @click="editorTab = 'env'"
                      class="px-3 py-1 rounded-lg cursor-pointer"
                      :class="editorTab === 'env' ? 'bg-[#fffdfa] text-[#274338] font-semibold shadow-xs' : 'text-[#544f46]'"
                    >
                      .env {{ stackDetail.has_env ? '' : '(新建)' }}
                    </button>
                  </div>

                  <div v-if="dockerWritesEnabled" class="flex items-center gap-2 text-xs">
                    <button
                      @click="saveCurrentStack(false)"
                      :disabled="savingStack"
                      class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#fffdfa] hover:bg-[#f1ede5] border border-[#dcd5c7] text-[#1f1d19] font-medium cursor-pointer disabled:opacity-50"
                    >
                      <Save class="w-3.5 h-3.5" />
                      <span>仅保存</span>
                    </button>
                    <button
                      @click="saveCurrentStack(true)"
                      :disabled="savingStack"
                      class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#274338] hover:bg-[#1d332a] text-[#fffdfa] font-medium cursor-pointer disabled:opacity-50"
                    >
                      <Play class="w-3.5 h-3.5" />
                      <span>保存并部署</span>
                    </button>
                  </div>
                </div>

                <textarea
                  v-if="editorTab === 'compose'"
                  v-model="composeDraft"
                  :readonly="!dockerWritesEnabled"
                  rows="16"
                  spellcheck="false"
                  class="w-full font-mono text-xs leading-relaxed p-3.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338]"
                />
                <textarea
                  v-else
                  v-model="envDraft"
                  :readonly="!dockerWritesEnabled"
                  rows="10"
                  spellcheck="false"
                  placeholder="KEY=VALUE"
                  class="w-full font-mono text-xs leading-relaxed p-3.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338]"
                />
              </div>
            </div>
          </template>
        </div>
      </div>
    </section>

    <!-- TAB 3: EMBEDDED TASKS VIEW -->
    <TasksView v-else :embedded="true" />

    <!-- Modal: Add / Edit Service -->
    <Teleport to="body">
      <div
        v-if="showServiceModal"
        class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-[#1f1d19]/30 backdrop-blur-xs"
        @click.self="showServiceModal = false"
      >
        <div class="w-full max-w-lg rounded-2xl bg-[#fffdfa] border border-[#d8d0c3] shadow-2xl p-5 space-y-4 text-xs">
          <div class="flex items-center justify-between">
            <h3 class="font-display text-base font-semibold text-[#1f1d19]">
              {{ editingServiceId !== null ? '编辑服务卡片' : '添加服务导航' }}
            </h3>
            <button @click="showServiceModal = false" class="p-1 text-[#847d72] hover:text-[#1f1d19] cursor-pointer">
              <X class="w-4 h-4" />
            </button>
          </div>

          <form @submit.prevent="submitService" class="space-y-3">
            <div class="grid grid-cols-2 gap-3">
              <label class="space-y-1">
                <span class="text-[#544f46] font-medium">名称 *</span>
                <input v-model="svcForm.name" required class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
              </label>
              <label class="space-y-1">
                <span class="text-[#544f46] font-medium">分组</span>
                <input v-model="svcForm.group_name" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
              </label>
            </div>
            <label class="block space-y-1">
              <span class="text-[#544f46] font-medium">访问地址 (URL) *</span>
              <input v-model="svcForm.url" required class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
            </label>
            <label class="block space-y-1">
              <span class="text-[#544f46] font-medium">描述</span>
              <input v-model="svcForm.description" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
            </label>
            <div class="grid grid-cols-2 gap-3">
              <label class="space-y-1">
                <span class="text-[#544f46] font-medium">关联 Stack（可选）</span>
                <input v-model="svcForm.linked_stack" placeholder="例如：immich" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
              </label>
              <label class="space-y-1">
                <span class="text-[#544f46] font-medium">关联容器（可选）</span>
                <input v-model="svcForm.linked_container" placeholder="例如：immich_server" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
              </label>
            </div>
            <div class="grid grid-cols-3 gap-3">
              <label class="space-y-1 col-span-2">
                <span class="text-[#544f46] font-medium">图标（/icons/xxx.png 或 immich/mihomo/npm/streamcap）</span>
                <input v-model="svcForm.icon" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
              </label>
              <label class="space-y-1">
                <span class="text-[#544f46] font-medium">排序权重</span>
                <input v-model.number="svcForm.sort_order" type="number" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
              </label>
            </div>
            <label class="flex items-center gap-2 pt-1 cursor-pointer">
              <input type="checkbox" v-model="svcForm.pinned" class="accent-[#274338]" />
              <span class="text-[#1f1d19] font-medium">置顶展示在「总览」首屏快启栏</span>
            </label>
            <div class="flex justify-end gap-2 pt-2">
              <button type="button" @click="showServiceModal = false" class="px-4 py-2 rounded-xl bg-[#f1ede5] text-[#544f46] cursor-pointer">取消</button>
              <button type="submit" :disabled="savingService" class="px-4 py-2 rounded-xl bg-[#274338] text-[#fffdfa] font-medium cursor-pointer">
                {{ savingService ? '保存中...' : '保存' }}
              </button>
            </div>
          </form>
        </div>
      </div>
    </Teleport>

    <!-- Modal: Add Bookmark -->
    <Teleport to="body">
      <div
        v-if="showBookmarkModal"
        class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-[#1f1d19]/30 backdrop-blur-xs"
        @click.self="showBookmarkModal = false"
      >
        <div class="w-full max-w-md rounded-2xl bg-[#fffdfa] border border-[#d8d0c3] shadow-2xl p-5 space-y-4 text-xs">
          <div class="flex items-center justify-between">
            <h3 class="font-display text-base font-semibold text-[#1f1d19]">添加快捷书签</h3>
            <button @click="showBookmarkModal = false" class="p-1 text-[#847d72] hover:text-[#1f1d19] cursor-pointer">
              <X class="w-4 h-4" />
            </button>
          </div>
          <form @submit.prevent="submitBookmark" class="space-y-3">
            <div class="grid grid-cols-3 gap-3">
              <label class="space-y-1 col-span-2">
                <span class="text-[#544f46] font-medium">名称 *</span>
                <input v-model="bmForm.name" required class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
              </label>
              <label class="space-y-1">
                <span class="text-[#544f46] font-medium">缩写</span>
                <input v-model="bmForm.abbr" placeholder="GH" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
              </label>
            </div>
            <label class="block space-y-1">
              <span class="text-[#544f46] font-medium">分组</span>
              <input v-model="bmForm.group_name" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
            </label>
            <label class="block space-y-1">
              <span class="text-[#544f46] font-medium">URL *</span>
              <input v-model="bmForm.url" required class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
            </label>
            <div class="flex justify-end gap-2 pt-2">
              <button type="button" @click="showBookmarkModal = false" class="px-4 py-2 rounded-xl bg-[#f1ede5] text-[#544f46] cursor-pointer">取消</button>
              <button type="submit" :disabled="savingBookmark" class="px-4 py-2 rounded-xl bg-[#274338] text-[#fffdfa] font-medium cursor-pointer">
                添加
              </button>
            </div>
          </form>
        </div>
      </div>
    </Teleport>

    <!-- Modal: Create Stack -->
    <Teleport to="body">
      <div
        v-if="showCreateStackModal"
        class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-[#1f1d19]/30 backdrop-blur-xs"
        @click.self="showCreateStackModal = false"
      >
        <div class="w-full max-w-2xl rounded-2xl bg-[#fffdfa] border border-[#d8d0c3] shadow-2xl p-5 space-y-4 text-xs">
          <div class="flex items-center justify-between">
            <h3 class="font-display text-base font-semibold text-[#1f1d19]">新建 Docker Compose Stack</h3>
            <button @click="showCreateStackModal = false" class="p-1 text-[#847d72] hover:text-[#1f1d19] cursor-pointer">
              <X class="w-4 h-4" />
            </button>
          </div>
          <form @submit.prevent="submitCreateStack" class="space-y-3">
            <div class="grid grid-cols-2 gap-3">
              <label class="space-y-1">
                <span class="text-[#544f46] font-medium">Stack 名称（仅小写字母/数字/-/_）*</span>
                <input v-model="newStackForm.name" required placeholder="my-service" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
              </label>
              <label class="space-y-1">
                <span class="text-[#544f46] font-medium">Compose 文件名</span>
                <select v-model="newStackForm.compose_filename" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]">
                  <option value="compose.yaml">compose.yaml</option>
                  <option value="docker-compose.yml">docker-compose.yml</option>
                </select>
              </label>
            </div>
            <label class="block space-y-1">
              <span class="text-[#544f46] font-medium">YAML 内容 *</span>
              <textarea v-model="newStackForm.compose_content" rows="10" required class="w-full font-mono p-3 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
            </label>
            <label class="block space-y-1">
              <span class="text-[#544f46] font-medium">.env 内容（可选）</span>
              <textarea v-model="newStackForm.env_content" rows="3" class="w-full font-mono p-3 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
            </label>
            <label class="flex items-center gap-2 cursor-pointer">
              <input type="checkbox" v-model="newStackForm.deploy" class="accent-[#274338]" />
              <span>创建后立即执行 <code class="px-1 bg-[#f1ede5] rounded">docker compose up -d</code></span>
            </label>
            <div class="flex justify-end gap-2 pt-2">
              <button type="button" @click="showCreateStackModal = false" class="px-4 py-2 rounded-xl bg-[#f1ede5] text-[#544f46] cursor-pointer">取消</button>
              <button type="submit" :disabled="creatingStack" class="px-4 py-2 rounded-xl bg-[#274338] text-[#fffdfa] font-medium cursor-pointer">
                {{ creatingStack ? '创建中...' : '创建 Stack' }}
              </button>
            </div>
          </form>
        </div>
      </div>
    </Teleport>

    <!-- Modal: Logs Viewer -->
    <Teleport to="body">
      <div
        v-if="showLogsModal"
        class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-[#1f1d19]/35 backdrop-blur-xs"
        @click.self="showLogsModal = false"
      >
        <div class="w-full max-w-4xl rounded-2xl bg-[#fffdfa] border border-[#d8d0c3] shadow-2xl p-5 space-y-3 text-xs">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <h3 class="font-display text-base font-semibold text-[#1f1d19]">{{ logsTitle }}</h3>
            <div class="flex items-center gap-2">
              <label class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[#f7f5f0] border border-[#dcd5c7] cursor-pointer">
                <input type="checkbox" v-model="logsAutoRefresh" class="accent-[#274338]" />
                <span>自动刷新 (2.5s)</span>
              </label>
              <button @click="refreshLogs" :disabled="logsLoading" class="px-3 py-1 rounded-lg bg-[#e9f2ee] text-[#274338] font-medium cursor-pointer">
                刷新
              </button>
              <button @click="showLogsModal = false" class="p-1 text-[#847d72] hover:text-[#1f1d19] cursor-pointer">
                <X class="w-4 h-4" />
              </button>
            </div>
          </div>
          <pre class="p-3.5 rounded-xl bg-[#1f1d19] text-[#f7f5f0] font-mono text-[11px] leading-relaxed h-[55vh] overflow-auto whitespace-pre-wrap break-all">{{ logsText }}</pre>
        </div>
      </div>
    </Teleport>

    <!-- Modal: Stack Revisions -->
    <Teleport to="body">
      <div
        v-if="showRevisionsModal"
        class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-[#1f1d19]/30 backdrop-blur-xs"
        @click.self="showRevisionsModal = false"
      >
        <div class="w-full max-w-2xl rounded-2xl bg-[#fffdfa] border border-[#d8d0c3] shadow-2xl p-5 space-y-3 text-xs">
          <div class="flex items-center justify-between">
            <h3 class="font-display text-base font-semibold text-[#1f1d19]">配置历史快照：{{ stackDetail?.name }}</h3>
            <button @click="showRevisionsModal = false" class="p-1 text-[#847d72] hover:text-[#1f1d19] cursor-pointer">
              <X class="w-4 h-4" />
            </button>
          </div>
          <div v-if="revisionsLoading" class="py-8 text-center text-[#847d72]">加载快照中...</div>
          <div v-else-if="!revisions.length" class="py-8 text-center text-[#847d72]">暂无历史编辑快照（每次保存时自动备份）</div>
          <div v-else class="space-y-2.5 max-h-[60vh] overflow-y-auto">
            <div v-for="rev in revisions" :key="rev.id" class="p-3 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3] space-y-2">
              <div class="flex items-center justify-between gap-2">
                <span class="font-medium text-[#1f1d19]">#{{ rev.id }} · {{ rev.note || rev.compose_filename }}</span>
                <div class="flex items-center gap-2">
                  <span class="text-[#847d72] tabular-nums">{{ rev.created_at.slice(0, 19).replace('T', ' ') }}</span>
                  <button
                    v-if="dockerWritesEnabled"
                    @click="applyRollback(rev.id)"
                    class="px-2.5 py-1 rounded-lg bg-[#274338] text-[#fffdfa] font-medium cursor-pointer"
                  >
                    恢复此版本
                  </button>
                </div>
              </div>
              <pre class="p-2 rounded-lg bg-[#fffdfa] border border-[#e5dfd3] font-mono text-[11px] max-h-28 overflow-auto">{{ rev.compose_content }}</pre>
            </div>
          </div>
        </div>
      </div>
    </Teleport>

    <!-- Modal: Delete Stack Confirm -->
    <Teleport to="body">
      <div
        v-if="showDeleteStackModal && stackDetail"
        class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-[#1f1d19]/30 backdrop-blur-xs"
        @click.self="showDeleteStackModal = false"
      >
        <div class="w-full max-w-md rounded-2xl bg-[#fffdfa] border border-[#ecc3b6] shadow-2xl p-5 space-y-3 text-xs">
          <h3 class="font-display text-base font-semibold text-[#c2593a]">确认清理 Stack：{{ stackDetail.name }}</h3>
          <p class="text-[#544f46]">将执行 <code class="px-1 bg-[#f1ede5] rounded">docker compose down</code> 停止并移除容器。请输入 <strong>{{ stackDetail.name }}</strong> 以确认：</p>
          <input v-model="deleteConfirmName" :placeholder="stackDetail.name" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7]" />
          <label class="flex items-center gap-2 text-[#c2593a] cursor-pointer">
            <input type="checkbox" v-model="deleteRemoveFiles" class="accent-[#c2593a]" />
            <span>同时从磁盘删除 {{ stacksDir }}/{{ stackDetail.name }} 目录</span>
          </label>
          <div class="flex justify-end gap-2 pt-2">
            <button @click="showDeleteStackModal = false" class="px-4 py-2 rounded-xl bg-[#f1ede5] text-[#544f46] cursor-pointer">取消</button>
            <button
              @click="submitDeleteStack"
              :disabled="deletingStack || deleteConfirmName.trim() !== stackDetail.name"
              class="px-4 py-2 rounded-xl bg-[#c2593a] text-[#fffdfa] font-medium disabled:opacity-40 cursor-pointer"
            >
              {{ deletingStack ? '执行中...' : '确认执行' }}
            </button>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>
