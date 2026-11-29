<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { Check, RefreshCw, Save, ShieldAlert, TestTube2, X } from 'lucide-vue-next'
import { api, type PublicSettingsView, type SourceSyncState, type SuggestionsResponse } from '../api/client'
import { useAppStore } from '../stores/app'

const app = useAppStore()

const loading = ref(true)
const saving = ref(false)
const testingHe = ref(false)
const testingMf = ref(false)
const testingDocker = ref(false)
const heTestResult = ref<string>('')
const mfTestResult = ref<string>('')
const dockerTestResult = ref<string>('')

const form = ref({
  he_manager_url: '',
  he_manager_public_url: '',
  he_manager_username: '',
  he_manager_password: '',
  he_manager_writes_enabled: false,
  mangafinder_url: '',
  mangafinder_public_url: '',
  mangafinder_admin_password: '',
  mangafinder_writes_enabled: false,
  docker_writes_enabled: false,
  webhook_secret: '',
})
const meta = ref<PublicSettingsView | null>(null)
const syncSources = ref<SourceSyncState[]>([])
const counts = ref<Record<string, number>>({})
const suggestions = ref<SuggestionsResponse>({ author_suggestions: [], work_suggestions: [] })
const auditLogs = ref<
  Array<{ id: number; actor_username: string; target_source: string; action: string; target_id: string; status: string; error_message: string | null; created_at: string }>
>([])

async function loadAll() {
  loading.value = true
  try {
    const [s, st, sug, logs] = await Promise.all([
      api.getSettings(),
      api.syncStatus(),
      api.suggestions(),
      api.auditLogs(50),
    ])
    meta.value = s
    form.value.he_manager_url = s.he_manager_url
    form.value.he_manager_public_url = s.he_manager_public_url
    form.value.he_manager_username = s.he_manager_username
    form.value.he_manager_password = ''
    form.value.he_manager_writes_enabled = s.he_manager_writes_enabled
    form.value.mangafinder_url = s.mangafinder_url
    form.value.mangafinder_public_url = s.mangafinder_public_url
    form.value.mangafinder_admin_password = ''
    form.value.mangafinder_writes_enabled = s.mangafinder_writes_enabled
    form.value.docker_writes_enabled = s.docker_writes_enabled
    form.value.webhook_secret = ''

    syncSources.value = st.sources
    counts.value = st.counts
    suggestions.value = sug
    auditLogs.value = logs.logs
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '加载设置失败', 'error')
  } finally {
    loading.value = false
  }
}

onMounted(() => {
  void loadAll()
})

async function saveSettings() {
  saving.value = true
  try {
    const res = await api.updateSettings(form.value)
    meta.value = res
    form.value.he_manager_password = ''
    form.value.mangafinder_admin_password = ''
    form.value.webhook_secret = ''
    await app.refreshSyncStatus()
    app.notify('配置已保存', 'success')
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '保存失败', 'error')
  } finally {
    saving.value = false
  }
}

async function testConn(src: 'he_manager' | 'mangafinder' | 'docker') {
  if (src === 'he_manager') {
    testingHe.value = true
    heTestResult.value = ''
  } else if (src === 'mangafinder') {
    testingMf.value = true
    mfTestResult.value = ''
  } else {
    testingDocker.value = true
    dockerTestResult.value = ''
  }
  try {
    const res = await api.testSource(src)
    const summary = JSON.stringify(res)
    if (src === 'he_manager') heTestResult.value = summary
    else if (src === 'mangafinder') mfTestResult.value = summary
    else dockerTestResult.value = summary
  } catch (e: unknown) {
    const msg = e instanceof Error ? e.message : '测试失败'
    if (src === 'he_manager') heTestResult.value = msg
    else if (src === 'mangafinder') mfTestResult.value = msg
    else dockerTestResult.value = msg
  } finally {
    testingHe.value = false
    testingMf.value = false
    testingDocker.value = false
  }
}

async function triggerSync(tier: 'tier1' | 'tier2' | 'tier3') {
  await app.triggerSync(tier)
  await loadAll()
}

async function decideAuthor(id: number, decision: 'confirm' | 'reject') {
  if (decision === 'confirm') await api.confirmAuthorLink(id)
  else await api.rejectAuthorLink(id)
  app.notify('已更新作者关联', 'success')
  await loadAll()
}

async function decideWork(id: number, decision: 'confirm' | 'reject') {
  if (decision === 'confirm') await api.confirmWorkLink(id)
  else await api.rejectWorkLink(id)
  app.notify('已更新作品关联', 'success')
  await loadAll()
}
</script>

<template>
  <div class="space-y-6">
    <div class="pb-4 border-b border-[#e5dfd3]">
      <div class="text-[11px] font-semibold uppercase tracking-[0.18em] text-[#c2593a]">
        System & Adapters
      </div>
      <h1 class="font-display text-2xl sm:text-3xl font-semibold text-[#1f1d19] tracking-tight mt-1">
        连接配置、同步与匹配审阅
      </h1>
      <p class="text-xs text-[#847d72] mt-1">
        独立 Adapter 接入，默认只读；写操作需在此显式授权并记录审计日志
      </p>
    </div>

    <div v-if="loading" class="py-12 text-center text-sm text-[#847d72]">加载配置中...</div>

    <template v-else>
      <!-- Upstream Connections -->
      <div class="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <!-- HE Manager -->
        <section class="paper-card rounded-2xl p-5 space-y-4">
          <div class="flex items-center justify-between">
            <h2 class="font-display text-base font-semibold text-[#1f1d19]">HE Manager 适配器</h2>
            <button
              @click="testConn('he_manager')"
              :disabled="testingHe"
              class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-[#f1ede5] hover:bg-[#ebe5d9] text-xs font-medium text-[#1f1d19] border border-[#e0d9cb] cursor-pointer"
            >
              <TestTube2 class="w-3.5 h-3.5" />
              <span>{{ testingHe ? '测试中...' : '测试连接' }}</span>
            </button>
          </div>

          <div class="space-y-3 text-xs">
            <div>
              <label class="block text-[#544f46] font-medium mb-1">内网 API 地址（容器互通）</label>
              <input v-model="form.he_manager_url" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338] focus:bg-[#fffdfa]" />
            </div>
            <div>
              <label class="block text-[#544f46] font-medium mb-1">浏览器深链地址（Public URL）</label>
              <input v-model="form.he_manager_public_url" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338] focus:bg-[#fffdfa]" />
            </div>
            <div class="grid grid-cols-2 gap-3">
              <div>
                <label class="block text-[#544f46] font-medium mb-1">管理员用户名</label>
                <input v-model="form.he_manager_username" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338] focus:bg-[#fffdfa]" />
              </div>
              <div>
                <label class="block text-[#544f46] font-medium mb-1">
                  密码 {{ meta?.he_manager_password_set ? '(已设置，留空保持)' : '(未设置)' }}
                </label>
                <input v-model="form.he_manager_password" type="password" placeholder="••••••" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338] focus:bg-[#fffdfa]" />
              </div>
            </div>

            <label class="flex items-center gap-2.5 p-3 rounded-xl bg-[#fbf2dd]/60 border border-[#e7d09c] cursor-pointer">
              <input type="checkbox" v-model="form.he_manager_writes_enabled" class="accent-[#986317]" />
              <div>
                <div class="font-semibold text-[#1f1d19]">允许向 HE Manager 发起授权写操作</div>
                <div class="text-[11px] text-[#544f46]">开启后可在 He Desk 直接收藏、评分或更新状态</div>
              </div>
            </label>

            <div v-if="heTestResult" class="p-3 rounded-xl bg-[#f5f2ea] border border-[#e5dfd3] text-[11px] text-[#3b3730] break-all">
              {{ heTestResult }}
            </div>
          </div>
        </section>

        <!-- MangaFinder -->
        <section class="paper-card rounded-2xl p-5 space-y-4">
          <div class="flex items-center justify-between">
            <h2 class="font-display text-base font-semibold text-[#1f1d19]">HE MangaFinder 适配器</h2>
            <button
              @click="testConn('mangafinder')"
              :disabled="testingMf"
              class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-[#f1ede5] hover:bg-[#ebe5d9] text-xs font-medium text-[#1f1d19] border border-[#e0d9cb] cursor-pointer"
            >
              <TestTube2 class="w-3.5 h-3.5" />
              <span>{{ testingMf ? '测试中...' : '测试连接' }}</span>
            </button>
          </div>

          <div class="space-y-3 text-xs">
            <div>
              <label class="block text-[#544f46] font-medium mb-1">内网 API 地址（容器互通）</label>
              <input v-model="form.mangafinder_url" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338] focus:bg-[#fffdfa]" />
            </div>
            <div>
              <label class="block text-[#544f46] font-medium mb-1">浏览器深链地址（Public URL）</label>
              <input v-model="form.mangafinder_public_url" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338] focus:bg-[#fffdfa]" />
            </div>
            <div class="grid grid-cols-2 gap-3">
              <div>
                <label class="block text-[#544f46] font-medium mb-1">
                  Admin 写操作密码 {{ meta?.mangafinder_admin_password_set ? '(已设置)' : '(只读可留空)' }}
                </label>
                <input v-model="form.mangafinder_admin_password" type="password" placeholder="••••••" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338] focus:bg-[#fffdfa]" />
              </div>
              <div>
                <label class="block text-[#544f46] font-medium mb-1">
                  Webhook 密钥 {{ meta?.webhook_secret_set ? '(已设置)' : '(可选)' }}
                </label>
                <input v-model="form.webhook_secret" type="password" placeholder="••••••" class="w-full px-3 py-2 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-[#1f1d19] focus:outline-none focus:border-[#274338] focus:bg-[#fffdfa]" />
              </div>
            </div>

            <label class="flex items-center gap-2.5 p-3 rounded-xl bg-[#fbf2dd]/60 border border-[#e7d09c] cursor-pointer">
              <input type="checkbox" v-model="form.mangafinder_writes_enabled" class="accent-[#986317]" />
              <div>
                <div class="font-semibold text-[#1f1d19]">允许向 MangaFinder 发起授权写操作</div>
                <div class="text-[11px] text-[#544f46]">开启后可标记发现已读/感兴趣/忽略、审阅新刊信号、触发刷新</div>
              </div>
            </label>

            <div v-if="mfTestResult" class="p-3 rounded-xl bg-[#f5f2ea] border border-[#e5dfd3] text-[11px] text-[#3b3730] break-all">
              {{ mfTestResult }}
            </div>
          </div>
        </section>
      </div>

      <!-- Docker & Stacks Control Center Settings -->
      <section class="paper-card rounded-2xl p-5 space-y-3 text-xs">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 class="font-display text-base font-semibold text-[#1f1d19]">Docker &amp; Stacks 控制中心</h2>
            <p class="text-[#847d72] mt-0.5">
              Stacks 根目录：<code class="px-1.5 py-0.5 rounded bg-[#f1ede5] text-[#1f1d19]">{{ meta?.stacks_dir || '/opt/stacks' }}</code>
            </p>
          </div>
          <button
            @click="testConn('docker')"
            :disabled="testingDocker"
            class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-[#f1ede5] hover:bg-[#ebe5d9] text-xs font-medium text-[#1f1d19] border border-[#e0d9cb] cursor-pointer"
          >
            <TestTube2 class="w-3.5 h-3.5" />
            <span>{{ testingDocker ? '测试中...' : '测试 Docker 连接' }}</span>
          </button>
        </div>

        <label class="flex items-center gap-2.5 p-3 rounded-xl bg-[#fbf2dd]/60 border border-[#e7d09c] cursor-pointer">
          <input type="checkbox" v-model="form.docker_writes_enabled" class="accent-[#986317]" />
          <div>
            <div class="font-semibold text-[#1f1d19]">允许 Docker / Compose 写操作（部署、启停与编辑 YAML）</div>
            <div class="text-[11px] text-[#544f46]">开启后可在「服务 → Stacks 控制台」与首页执行容器启停、重启、新建/修改编排文件，所有操作均记入审计日志</div>
          </div>
        </label>

        <div v-if="dockerTestResult" class="p-3 rounded-xl bg-[#f5f2ea] border border-[#e5dfd3] text-[11px] text-[#3b3730] break-all">
          {{ dockerTestResult }}
        </div>
      </section>

      <div class="flex justify-end">
        <button
          @click="saveSettings"
          :disabled="saving"
          class="inline-flex items-center gap-2 px-5 py-2.5 rounded-xl bg-[#274338] hover:bg-[#1d332a] disabled:opacity-50 text-sm font-medium text-[#fffdfa] cursor-pointer transition-colors"
        >
          <Save class="w-4 h-4" />
          <span>{{ saving ? '保存中...' : '保存配置' }}</span>
        </button>
      </div>

      <!-- Sync Status & Manual Triggers -->
      <section class="paper-card rounded-2xl p-5 space-y-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 class="font-display text-base font-semibold text-[#1f1d19]">三级增量同步状态</h2>
            <p class="text-xs text-[#847d72] mt-0.5 tabular-nums">
              本地镜像：HE 媒体 {{ counts.he_media ?? 0 }} / 创作者 {{ counts.he_creators ?? 0 }} · MF 作者 {{ counts.mf_authors ?? 0 }} / 作品组 {{ counts.mf_work_groups ?? 0 }}
            </p>
          </div>
          <div class="flex flex-wrap gap-2 text-xs">
            <button @click="triggerSync('tier1')" :disabled="app.syncing" class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#e9f2ee] text-[#274338] border border-[#c4ddd2] font-medium cursor-pointer">
              <RefreshCw class="w-3.5 h-3.5" /> Tier 1 增量
            </button>
            <button @click="triggerSync('tier2')" :disabled="app.syncing" class="px-3 py-1.5 rounded-xl bg-[#f1ede5] text-[#1f1d19] hover:bg-[#ebe5d9] border border-[#e0d9cb] cursor-pointer">
              Tier 2 结构快照
            </button>
            <button @click="triggerSync('tier3')" :disabled="app.syncing" class="px-3 py-1.5 rounded-xl bg-[#f1ede5] text-[#1f1d19] hover:bg-[#ebe5d9] border border-[#e0d9cb] cursor-pointer">
              Tier 3 全量对账
            </button>
          </div>
        </div>

        <div class="grid grid-cols-1 md:grid-cols-2 gap-3 text-xs">
          <div v-for="s in syncSources" :key="s.source" class="p-3.5 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3] space-y-1">
            <div class="flex items-center justify-between">
              <span class="font-semibold text-[#1f1d19]">{{ s.source }}</span>
              <span class="px-2 py-0.5 rounded-md bg-[#fffdfa] border border-[#e5dfd3] text-[#544f46]">{{ s.status }}</span>
            </div>
            <div class="text-[#847d72] tabular-nums">
              最近成功: {{ s.last_success_at || '尚未完成' }}
            </div>
            <div v-if="s.last_error" class="text-[#c2593a] break-all">{{ s.last_error }}</div>
          </div>
        </div>
      </section>

      <!-- Match Suggestions Review Queue -->
      <section id="suggestions" class="paper-card rounded-2xl p-5 space-y-4">
        <h2 class="font-display text-base font-semibold text-[#1f1d19]">
          待确认跨项目匹配建议（作者 {{ suggestions.author_suggestions.length }} / 作品 {{ suggestions.work_suggestions.length }}）
        </h2>

        <div
          v-if="!suggestions.author_suggestions.length && !suggestions.work_suggestions.length"
          class="py-6 text-center text-xs text-[#847d72]"
        >
          当前没有待审阅的模糊或共现匹配建议
        </div>

        <div v-if="suggestions.author_suggestions.length" class="space-y-2">
          <div class="text-xs font-medium text-[#544f46]">作者关联建议</div>
          <div
            v-for="a in suggestions.author_suggestions"
            :key="a.id"
            class="flex items-center justify-between gap-3 p-3 rounded-xl bg-[#fbf2dd]/50 border border-[#e7d09c] text-xs"
          >
            <div>
              <div class="font-semibold text-[#1f1d19]">
                {{ a.canonical_name }} ↔ {{ a.he_creator_key }} ({{ a.he_display_name || '' }})
              </div>
              <div class="text-[#544f46] mt-0.5">
                {{ a.match_method }} · 置信度 {{ Math.round(a.confidence * 100) }}%
              </div>
            </div>
            <div class="flex gap-1.5 shrink-0">
              <button @click="decideAuthor(a.id, 'confirm')" class="px-2.5 py-1 rounded-lg bg-[#274338] text-white cursor-pointer">
                <Check class="w-3.5 h-3.5" />
              </button>
              <button @click="decideAuthor(a.id, 'reject')" class="px-2.5 py-1 rounded-lg bg-[#faeae4] text-[#c2593a] border border-[#ecc3b6] cursor-pointer">
                <X class="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        </div>

        <div v-if="suggestions.work_suggestions.length" class="space-y-2">
          <div class="text-xs font-medium text-[#544f46]">作品模糊匹配建议</div>
          <div
            v-for="w in suggestions.work_suggestions.slice(0, 30)"
            :key="w.id"
            class="flex items-center justify-between gap-3 p-3 rounded-xl bg-[#fbf2dd]/50 border border-[#e7d09c] text-xs"
          >
            <div class="min-w-0">
              <div class="font-semibold text-[#1f1d19] truncate">MF: {{ w.mf_title }}</div>
              <div class="text-[#544f46] truncate">HE: {{ w.he_title }}</div>
              <div class="text-[#847d72] mt-0.5">
                相似度 {{ Math.round(w.confidence * 100) }}%
                <span v-if="w.he_pages"> · {{ w.he_pages }} 页</span>
              </div>
            </div>
            <div class="flex gap-1.5 shrink-0">
              <button @click="decideWork(w.id, 'confirm')" class="px-2.5 py-1 rounded-lg bg-[#274338] text-white cursor-pointer">
                <Check class="w-3.5 h-3.5" />
              </button>
              <button @click="decideWork(w.id, 'reject')" class="px-2.5 py-1 rounded-lg bg-[#faeae4] text-[#c2593a] border border-[#ecc3b6] cursor-pointer">
                <X class="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        </div>
      </section>

      <!-- Audit Log -->
      <section class="paper-card rounded-2xl p-5 space-y-3">
        <h2 class="font-display text-base font-semibold text-[#1f1d19] flex items-center gap-2">
          <ShieldAlert class="w-4 h-4 text-[#847d72]" />
          <span>写操作审计日志</span>
        </h2>
        <div v-if="!auditLogs.length" class="py-4 text-center text-xs text-[#847d72]">暂无上游写操作记录</div>
        <div v-else class="overflow-x-auto">
          <table class="w-full text-xs text-left">
            <thead class="text-[#847d72] border-b border-[#e5dfd3]">
              <tr>
                <th class="py-2 pr-3">时间</th>
                <th class="py-2 pr-3">操作人</th>
                <th class="py-2 pr-3">目标</th>
                <th class="py-2 pr-3">动作</th>
                <th class="py-2 pr-3">结果</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-[#efeae0]">
              <tr v-for="l in auditLogs" :key="l.id">
                <td class="py-2 pr-3 text-[#847d72] tabular-nums">{{ l.created_at.slice(0, 19).replace('T', ' ') }}</td>
                <td class="py-2 pr-3 text-[#1f1d19] font-medium">{{ l.actor_username }}</td>
                <td class="py-2 pr-3 text-[#544f46]">{{ l.target_source }} #{{ l.target_id }}</td>
                <td class="py-2 pr-3 text-[#544f46]">{{ l.action }}</td>
                <td class="py-2 pr-3">
                  <span
                    class="px-2 py-0.5 rounded-md text-[10px] font-medium"
                    :class="
                      l.status === 'ok'
                        ? 'bg-[#e9f2ee] text-[#274338]'
                        : 'bg-[#faeae4] text-[#c2593a]'
                    "
                  >
                    {{ l.status }}
                  </span>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </template>
  </div>
</template>
