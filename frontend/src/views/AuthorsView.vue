<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import { Search, User } from 'lucide-vue-next'
import { api, type AuthorSummary } from '../api/client'
import { useAppStore } from '../stores/app'

const app = useAppStore()
const q = ref('')
const filter = ref('all')
const sort = ref('works')
const loading = ref(true)
const authors = ref<AuthorSummary[]>([])

async function loadAuthors() {
  loading.value = true
  try {
    const res = await api.authors({
      q: q.value.trim() || undefined,
      filter: filter.value,
      sort: sort.value,
    })
    authors.value = res.authors
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '加载作者列表失败', 'error')
  } finally {
    loading.value = false
  }
}

let timer: ReturnType<typeof setTimeout> | null = null
watch(q, () => {
  if (timer) clearTimeout(timer)
  timer = setTimeout(() => void loadAuthors(), 180)
})

watch([filter, sort, () => app.dataRevision], () => {
  void loadAuthors()
})

onMounted(() => {
  void loadAuthors()
})
</script>

<template>
  <div class="space-y-6">
    <div class="flex flex-col md:flex-row md:items-end justify-between gap-4 pb-5 border-b border-[#e5dfd3]">
      <div>
        <div class="text-[11px] font-semibold uppercase tracking-[0.18em] text-[#c2593a]">
          Creator Directory
        </div>
        <h1 class="font-display text-2xl sm:text-3xl font-semibold text-[#1f1d19] tracking-tight mt-1">
          统一作者主页
        </h1>
        <p class="text-xs text-[#847d72] mt-1">
          聚合 MangaFinder 追踪资料库与 HE Manager 本地馆藏，统计收藏完整度
        </p>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <div class="relative">
          <Search class="w-3.5 h-3.5 text-[#847d72] absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            v-model="q"
            type="text"
            placeholder="筛选作者/社团/Handle..."
            class="pl-8 pr-3 py-2 rounded-xl bg-[#fffdfa] border border-[#dcd5c7] text-xs text-[#1f1d19] placeholder-[#847d72] focus:outline-none focus:border-[#274338]"
          />
        </div>

        <select
          v-model="filter"
          class="px-3 py-2 rounded-xl bg-[#fffdfa] border border-[#dcd5c7] text-xs text-[#1f1d19]"
        >
          <option value="all">全部作者</option>
          <option value="linked">跨库已关联</option>
          <option value="mf_only">仅 MangaFinder 追踪</option>
          <option value="he_only">仅 HE Manager 馆藏</option>
          <option value="has_missing">存在缺失作品</option>
        </select>

        <select
          v-model="sort"
          class="px-3 py-2 rounded-xl bg-[#fffdfa] border border-[#dcd5c7] text-xs text-[#1f1d19]"
        >
          <option value="works">按作品总量</option>
          <option value="completeness">按收藏完整度</option>
          <option value="name">按名称</option>
        </select>
      </div>
    </div>

    <div v-if="loading" class="py-14 text-center text-sm text-[#847d72]">正在加载作者目录...</div>

    <div v-else-if="!authors.length" class="paper-card rounded-2xl py-14 text-center text-sm text-[#847d72]">
      暂无匹配的作者记录
    </div>

    <div v-else class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
      <RouterLink
        v-for="a in authors"
        :key="a.id"
        :to="`/authors/${a.id}`"
        class="paper-card paper-card-hover rounded-2xl p-4.5 flex flex-col justify-between gap-3.5"
      >
        <div class="flex items-start gap-3.5">
          <img
            v-if="a.proxy_avatar_url"
            :src="a.proxy_avatar_url"
            loading="lazy"
            class="w-13 h-13 rounded-full object-cover bg-[#efeae0] border border-[#e5dfd3] shrink-0"
          />
          <div
            v-else
            class="w-13 h-13 rounded-full bg-[#efeae0] flex items-center justify-center text-[#847d72] shrink-0"
          >
            <User class="w-5 h-5" />
          </div>

          <div class="min-w-0 flex-1">
            <div class="flex items-center justify-between gap-2">
              <div class="font-display text-base font-semibold text-[#1f1d19] truncate">
                {{ a.canonical_name }}
              </div>
              <span
                v-if="a.suggested_links > 0"
                class="px-2 py-0.5 rounded-md bg-[#fbf2dd] text-[#986317] border border-[#e7d09c] text-[10px] font-medium shrink-0"
              >
                待确认 {{ a.suggested_links }}
              </span>
            </div>
            <div class="text-xs text-[#847d72] truncate mt-0.5">
              <span v-if="a.x_handle">@{{ a.x_handle }}</span>
              <span v-else-if="a.circle_names.length">{{ a.circle_names[0] }}</span>
              <span v-else>{{ a.mf_author_id ? 'MangaFinder 追踪' : 'HE 馆藏创作者' }}</span>
            </div>
            <div class="flex flex-wrap gap-1.5 mt-2.5 text-[11px]">
              <span v-if="a.mf_author_id" class="px-2 py-0.5 rounded-md bg-[#f1ede5] text-[#544f46] border border-[#e0d9cb]">
                MF {{ a.mf_total_works }}
              </span>
              <span v-if="a.he_media_count > 0" class="px-2 py-0.5 rounded-md bg-[#e9f2ee] text-[#274338] border border-[#c4ddd2]">
                HE {{ a.he_media_count }}
              </span>
              <span v-if="a.upcoming_count > 0" class="px-2 py-0.5 rounded-md bg-[#e9f2f7] text-[#2b5f7a] border border-[#c5dce8]">
                待发 {{ a.upcoming_count }}
              </span>
            </div>
          </div>
        </div>

        <!-- Completeness Bar -->
        <div v-if="a.mf_total_works > 0" class="space-y-1.5 pt-2 border-t border-[#efeae0]">
          <div class="flex items-center justify-between text-[11px] tabular-nums">
            <span class="text-[#847d72]">
              已拥有 <strong class="text-[#274338]">{{ a.owned_exact }}</strong>
              <span v-if="a.owned_probable > 0" class="text-[#986317]"> (+{{ a.owned_probable }} 待确认)</span>
              · 缺失 <strong class="text-[#c2593a]">{{ a.missing }}</strong>
            </span>
            <span class="text-[#1f1d19] font-semibold">{{ Math.round(a.completeness * 100) }}%</span>
          </div>
          <div class="h-1.5 rounded-full bg-[#ebe5d9] overflow-hidden">
            <div
              class="h-full bg-[#274338] rounded-full transition-all"
              :style="{ width: `${Math.round(a.completeness * 100)}%` }"
            ></div>
          </div>
        </div>
      </RouterLink>
    </div>
  </div>
</template>
