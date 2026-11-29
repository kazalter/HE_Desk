<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Download, ExternalLink, Heart, Plus, Star, Tag, X } from 'lucide-vue-next'
import { api } from '../api/client'
import { useAppStore } from '../stores/app'

export interface EditDrawerPayload {
  title: string
  coverUrl?: string | null
  ownership?: string
  heMedia?: {
    id: number
    title: string
    favorite: boolean
    rating: number
    view_status: string
    tags?: Array<{ id: number; name: string; namespace: string }>
    deep_link?: string
  } | null
  mfGroup?: {
    group_id: number
    first_work_id?: number | null
    first_provider?: string | null
    providers?: string[]
    edition_count?: number
    deep_link?: string | null
  } | null
}

const props = defineProps<{
  item: EditDrawerPayload | null
}>()

const emit = defineEmits<{
  close: []
  updated: []
}>()

const app = useAppStore()
const busy = ref(false)
const favorite = ref(false)
const rating = ref(0)
const viewStatus = ref('unviewed')
const tags = ref<Array<{ id: number; name: string; namespace: string }>>([])
const newTag = ref('')
const confirmDuplicateDownload = ref(false)

watch(
  () => props.item,
  (val) => {
    if (!val) return
    favorite.value = val.heMedia?.favorite ?? false
    rating.value = val.heMedia?.rating ?? 0
    viewStatus.value = val.heMedia?.view_status ?? 'unviewed'
    tags.value = val.heMedia?.tags ? [...val.heMedia.tags] : []
    newTag.value = ''
    confirmDuplicateDownload.value = false
  },
  { immediate: true },
)

const canDownload = computed(
  () => Boolean(props.item?.mfGroup?.first_work_id && props.item?.mfGroup?.first_provider),
)

async function saveHeFields(patch: { favorite?: boolean; rating?: number; view_status?: string }) {
  if (!props.item?.heMedia) return
  busy.value = true
  try {
    await api.patchHeMedia(props.item.heMedia.id, patch)
    if (patch.favorite !== undefined) favorite.value = patch.favorite
    if (patch.rating !== undefined) rating.value = patch.rating
    if (patch.view_status !== undefined) viewStatus.value = patch.view_status
    app.notify('已同步更新 HE Manager 馆藏属性', 'success')
    emit('updated')
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '更新失败', 'error')
  } finally {
    busy.value = false
  }
}

async function addTag() {
  if (!props.item?.heMedia || !newTag.value.trim()) return
  busy.value = true
  try {
    await api.addHeMediaTag(props.item.heMedia.id, newTag.value.trim())
    app.notify(`已添加标签「${newTag.value.trim()}」`, 'success')
    newTag.value = ''
    emit('updated')
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '添加标签失败', 'error')
  } finally {
    busy.value = false
  }
}

async function removeTag(tagId: number) {
  if (!props.item?.heMedia) return
  busy.value = true
  try {
    await api.removeHeMediaTag(props.item.heMedia.id, tagId)
    tags.value = tags.value.filter((t) => t.id !== tagId)
    app.notify('已移除标签', 'success')
    emit('updated')
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '移除标签失败', 'error')
  } finally {
    busy.value = false
  }
}

async function startDownload() {
  if (!props.item?.mfGroup?.first_work_id || !props.item.mfGroup.first_provider) return
  const needsConfirm = props.item.ownership && props.item.ownership !== 'missing'
  if (needsConfirm && !confirmDuplicateDownload.value) {
    confirmDuplicateDownload.value = true
    return
  }
  busy.value = true
  try {
    await api.startMfWorkDownload(
      props.item.mfGroup.first_work_id,
      props.item.mfGroup.first_provider,
      Boolean(needsConfirm),
    )
    app.notify('已向 MangaFinder 下发下载任务', 'success')
    confirmDuplicateDownload.value = false
    emit('updated')
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '下发下载失败', 'error')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="item"
      class="fixed inset-0 z-50 flex justify-end bg-[#1f1d19]/25 backdrop-blur-xs"
      @click.self="emit('close')"
    >
      <div class="w-full max-w-md bg-[#fffdfa] border-l border-[#e5dfd3] h-full flex flex-col shadow-2xl">
        <div class="px-5 py-4 border-b border-[#e5dfd3] flex items-center justify-between bg-[#faf8f4]">
          <div class="min-w-0 pr-3">
            <div class="text-[11px] font-semibold uppercase tracking-wider text-[#847d72]">
              统一协同操作台
            </div>
            <h3 class="font-display text-base font-semibold text-[#1f1d19] mt-0.5 line-clamp-1">
              {{ item.title }}
            </h3>
          </div>
          <button
            @click="emit('close')"
            class="p-1.5 rounded-lg text-[#847d72] hover:text-[#1f1d19] hover:bg-[#ebe5d9] cursor-pointer"
          >
            <X class="w-4 h-4" />
          </button>
        </div>

        <div class="flex-1 overflow-y-auto p-5 space-y-5 text-sm">
          <!-- HE Manager Section -->
          <section v-if="item.heMedia" class="rounded-2xl bg-[#f7f5f0] border border-[#e5dfd3] p-4 space-y-4">
            <div class="flex items-center justify-between">
              <div class="text-xs font-semibold text-[#274338]">HE Manager 馆藏属性</div>
              <a
                v-if="item.heMedia.deep_link"
                :href="item.heMedia.deep_link"
                target="_blank"
                class="inline-flex items-center gap-1 text-xs text-[#274338] hover:underline"
              >
                <span>打开</span>
                <ExternalLink class="w-3 h-3" />
              </a>
            </div>

            <div v-if="!app.writes.he_manager_enabled" class="p-2.5 rounded-xl bg-[#fbf2dd] border border-[#e7d09c] text-xs text-[#986317]">
              HE Manager 写授权未开启，请先前往 <RouterLink to="/settings" class="underline font-medium" @click="emit('close')">设置</RouterLink> 开启。
            </div>

            <!-- Favorite + Rating -->
            <div class="flex items-center justify-between gap-3">
              <button
                :disabled="!app.writes.he_manager_enabled || busy"
                @click="saveHeFields({ favorite: !favorite })"
                class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl border text-xs font-medium cursor-pointer disabled:opacity-50"
                :class="
                  favorite
                    ? 'bg-[#faeae4] text-[#c2593a] border-[#ecc3b6]'
                    : 'bg-[#fffdfa] text-[#544f46] border-[#dcd5c7]'
                "
              >
                <Heart class="w-3.5 h-3.5" :class="{ 'fill-current': favorite }" />
                <span>{{ favorite ? '已收藏' : '加入收藏' }}</span>
              </button>

              <div class="flex items-center gap-1">
                <button
                  v-for="n in 5"
                  :key="n"
                  :disabled="!app.writes.he_manager_enabled || busy"
                  @click="saveHeFields({ rating: rating === n ? 0 : n })"
                  class="p-1 rounded cursor-pointer disabled:opacity-50"
                  :title="`${n} 星`"
                >
                  <Star
                    class="w-4 h-4"
                    :class="n <= rating ? 'text-[#c58b2a] fill-[#c58b2a]' : 'text-[#cfc7b8]'"
                  />
                </button>
              </div>
            </div>

            <!-- View Status -->
            <div class="space-y-1.5">
              <div class="text-[11px] text-[#847d72]">消费状态</div>
              <div class="grid grid-cols-3 gap-1.5 bg-[#ebe5d9] p-1 rounded-xl">
                <button
                  v-for="vs in [
                    { k: 'unviewed', l: '未读/未看' },
                    { k: 'viewing', l: '进行中' },
                    { k: 'viewed', l: '已完成' },
                  ]"
                  :key="vs.k"
                  :disabled="!app.writes.he_manager_enabled || busy"
                  @click="saveHeFields({ view_status: vs.k })"
                  class="py-1.5 rounded-lg text-xs cursor-pointer disabled:opacity-50 transition-colors"
                  :class="
                    viewStatus === vs.k
                      ? 'bg-[#fffdfa] text-[#274338] font-semibold shadow-xs'
                      : 'text-[#544f46] hover:text-[#1f1d19]'
                  "
                >
                  {{ vs.l }}
                </button>
              </div>
            </div>

            <!-- Tags -->
            <div class="space-y-2">
              <div class="text-[11px] text-[#847d72] flex items-center gap-1">
                <Tag class="w-3 h-3" />
                <span>标签 ({{ tags.length }})</span>
              </div>
              <div class="flex flex-wrap gap-1.5">
                <span
                  v-for="t in tags"
                  :key="t.id"
                  class="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-[#fffdfa] border border-[#e5dfd3] text-xs text-[#544f46]"
                >
                  <span>{{ t.name }}</span>
                  <button
                    v-if="app.writes.he_manager_enabled"
                    :disabled="busy"
                    @click="removeTag(t.id)"
                    class="text-[#847d72] hover:text-[#c2593a] cursor-pointer"
                  >
                    <X class="w-3 h-3" />
                  </button>
                </span>
              </div>
              <form v-if="app.writes.he_manager_enabled" @submit.prevent="addTag" class="flex gap-1.5 pt-1">
                <input
                  v-model="newTag"
                  placeholder="新增标签..."
                  class="flex-1 px-3 py-1.5 rounded-xl bg-[#fffdfa] border border-[#dcd5c7] text-xs text-[#1f1d19] focus:outline-none focus:border-[#274338]"
                />
                <button
                  type="submit"
                  :disabled="busy || !newTag.trim()"
                  class="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl bg-[#274338] text-white text-xs cursor-pointer disabled:opacity-50"
                >
                  <Plus class="w-3.5 h-3.5" />
                  <span>添加</span>
                </button>
              </form>
            </div>
          </section>

          <!-- MangaFinder Section -->
          <section v-if="item.mfGroup" class="rounded-2xl bg-[#f7f5f0] border border-[#e5dfd3] p-4 space-y-3">
            <div class="flex items-center justify-between">
              <div class="text-xs font-semibold text-[#c2593a]">MangaFinder 资源获取</div>
              <a
                v-if="item.mfGroup.deep_link"
                :href="item.mfGroup.deep_link"
                target="_blank"
                class="inline-flex items-center gap-1 text-xs text-[#544f46] hover:text-[#1f1d19]"
              >
                <span>打开</span>
                <ExternalLink class="w-3 h-3" />
              </a>
            </div>

            <div class="text-xs text-[#544f46] space-y-1">
              <div v-if="item.mfGroup.providers?.length">
                可用源：{{ item.mfGroup.providers.join(', ') }}（{{ item.mfGroup.edition_count || 1 }} 个版本）
              </div>
            </div>

            <div v-if="!app.writes.mangafinder_enabled" class="p-2.5 rounded-xl bg-[#fbf2dd] border border-[#e7d09c] text-xs text-[#986317]">
              MangaFinder 写授权未开启，请先前往 <RouterLink to="/settings" class="underline font-medium" @click="emit('close')">设置</RouterLink> 开启。
            </div>

            <div v-else-if="canDownload" class="space-y-2">
              <div
                v-if="confirmDuplicateDownload"
                class="p-2.5 rounded-xl bg-[#faeae4] border border-[#ecc3b6] text-xs text-[#9b3d22]"
              >
                检测到本地馆藏已有匹配记录，再次点击按钮将强制下发下载任务。
              </div>
              <button
                @click="startDownload"
                :disabled="busy"
                class="w-full inline-flex items-center justify-center gap-2 px-3 py-2 rounded-xl bg-[#c2593a] hover:bg-[#a7482c] text-white text-xs font-medium cursor-pointer disabled:opacity-50"
              >
                <Download class="w-3.5 h-3.5" />
                <span>
                  {{
                    confirmDuplicateDownload
                      ? `确认重复下载 (${item.mfGroup.first_provider})`
                      : `发起下载 (${item.mfGroup.first_provider})`
                  }}
                </span>
              </button>
            </div>
          </section>
        </div>
      </div>
    </div>
  </Teleport>
</template>
