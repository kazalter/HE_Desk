<script setup lang="ts">
import { Check, ExternalLink, X } from 'lucide-vue-next'
import { api } from '../api/client'
import { useAppStore } from '../stores/app'

export interface DrawerPayload {
  kind: 'work' | 'author'
  linkId: number
  title: string
  status: string
  confidence: number
  evidence: Array<Record<string, unknown>>
  leftLabel: string
  rightLabel: string
  rightLink?: string
}

const props = defineProps<{
  item: DrawerPayload | null
}>()

const emit = defineEmits<{
  close: []
  updated: []
}>()

const app = useAppStore()

async function handleDecision(decision: 'confirm' | 'reject') {
  if (!props.item) return
  try {
    if (props.item.kind === 'work') {
      if (decision === 'confirm') await api.confirmWorkLink(props.item.linkId)
      else await api.rejectWorkLink(props.item.linkId)
    } else {
      if (decision === 'confirm') await api.confirmAuthorLink(props.item.linkId)
      else await api.rejectAuthorLink(props.item.linkId)
    }
    app.notify(decision === 'confirm' ? '已确认跨项目关联' : '已拆开该关联建议', 'success')
    emit('updated')
    emit('close')
  } catch (e: unknown) {
    app.notify(e instanceof Error ? e.message : '操作失败', 'error')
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
            <div class="text-[11px] font-medium uppercase tracking-wider text-[#847d72]">跨项目匹配依据</div>
            <h3 class="font-display text-base font-semibold text-[#1f1d19] mt-0.5 line-clamp-1">{{ item.title }}</h3>
          </div>
          <button @click="emit('close')" class="p-1.5 rounded-lg text-[#847d72] hover:text-[#1f1d19] hover:bg-[#ebe5d9] cursor-pointer">
            <X class="w-4 h-4" />
          </button>
        </div>

        <div class="flex-1 overflow-y-auto p-5 space-y-5 text-sm">
          <div class="grid grid-cols-2 gap-3">
            <div class="p-3 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3]">
              <div class="text-[11px] text-[#847d72]">当前状态</div>
              <div class="font-medium text-[#1f1d19] mt-1">{{ item.status }}</div>
            </div>
            <div class="p-3 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3]">
              <div class="text-[11px] text-[#847d72]">置信度</div>
              <div class="font-semibold text-[#274338] mt-1 tabular-nums">
                {{ Math.round(item.confidence * 100) }}%
              </div>
            </div>
          </div>

          <div class="space-y-2.5">
            <div class="p-3.5 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3]">
              <div class="text-[11px] text-[#847d72]">MangaFinder 侧</div>
              <div class="text-[#1f1d19] mt-1 break-words font-medium">{{ item.leftLabel }}</div>
            </div>
            <div class="p-3.5 rounded-xl bg-[#f7f5f0] border border-[#e5dfd3]">
              <div class="flex items-center justify-between">
                <span class="text-[11px] text-[#847d72]">HE Manager 侧</span>
                <a
                  v-if="item.rightLink"
                  :href="item.rightLink"
                  target="_blank"
                  class="inline-flex items-center gap-1 text-xs text-[#274338] font-medium hover:underline"
                >
                  <span>打开馆藏</span>
                  <ExternalLink class="w-3 h-3" />
                </a>
              </div>
              <div class="text-[#1f1d19] mt-1 break-words font-medium">{{ item.rightLabel }}</div>
            </div>
          </div>

          <div>
            <div class="text-xs font-medium text-[#544f46] mb-2">匹配证据明细</div>
            <div v-if="item.evidence.length" class="space-y-2">
              <pre
                v-for="(ev, idx) in item.evidence"
                :key="idx"
                class="p-3 rounded-xl bg-[#f5f2ea] border border-[#e5dfd3] text-xs text-[#3b3730] overflow-x-auto whitespace-pre-wrap break-all"
              >{{ JSON.stringify(ev, null, 2) }}</pre>
            </div>
            <div v-else class="text-xs text-[#847d72]">无额外证据记录</div>
          </div>
        </div>

        <div class="p-4 border-t border-[#e5dfd3] flex items-center gap-2.5 bg-[#faf8f4]">
          <button
            @click="handleDecision('confirm')"
            class="flex-1 inline-flex items-center justify-center gap-1.5 px-3 py-2 rounded-xl bg-[#274338] hover:bg-[#1d332a] text-[#fffdfa] text-sm font-medium cursor-pointer transition-colors"
          >
            <Check class="w-4 h-4" />
            <span>确认关联</span>
          </button>
          <button
            @click="handleDecision('reject')"
            class="flex-1 inline-flex items-center justify-center gap-1.5 px-3 py-2 rounded-xl bg-[#faeae4] hover:bg-[#f4dad0] text-[#c2593a] border border-[#ecc3b6] text-sm font-medium cursor-pointer transition-colors"
          >
            <X class="w-4 h-4" />
            <span>拒绝/拆开</span>
          </button>
        </div>
      </div>
    </div>
  </Teleport>
</template>
