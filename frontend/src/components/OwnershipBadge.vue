<script setup lang="ts">
import { computed } from 'vue'

const props = withDefaults(
  defineProps<{
    ownership?: string
    isMissing?: boolean
    duplicateStatus?: string
    stacked?: boolean
  }>(),
  {
    stacked: false,
  },
)

const badge = computed(() => {
  if (props.isMissing) {
    return {
      label: '文件丢失',
      cls: 'bg-[#fbf2dd]/95 text-[#986317] border-[#e7d09c]',
    }
  }
  if (!props.ownership) {
    return null
  }
  switch (props.ownership) {
    case 'owned_exact':
      return {
        label: '已拥有',
        cls: 'bg-[#e9f2ee]/95 text-[#274338] border-[#c4ddd2]',
      }
    case 'owned_probable':
      return {
        label: '待确认',
        cls: 'bg-[#fbf2dd]/95 text-[#986317] border-[#e7d09c]',
      }
    case 'missing':
    case 'missing_known':
      return {
        label: '缺失',
        cls: 'bg-[#faeae4]/95 text-[#c2593a] border-[#ecc3b6]',
      }
    case 'planned':
      return {
        label: '待发售',
        cls: 'bg-[#e9f2f7]/95 text-[#2b5f7a] border-[#c5dce8]',
      }
    default:
      return {
        label: props.ownership,
        cls: 'bg-[#f1ede5]/95 text-[#544f46] border-[#dfd8ca]',
      }
  }
})

const hasDupWarning = computed(
  () =>
    props.duplicateStatus &&
    ['strong_duplicate', 'suspected_duplicate', 'dedup_pending'].includes(props.duplicateStatus),
)
</script>

<template>
  <span
    :class="
      stacked
        ? 'inline-flex flex-col items-end gap-1'
        : 'inline-flex flex-wrap items-center gap-1'
    "
  >
    <span
      v-if="badge"
      class="inline-flex items-center px-2 py-0.5 rounded-md text-[11px] font-medium border whitespace-nowrap backdrop-blur-xs shadow-2xs"
      :class="badge.cls"
    >
      {{ badge.label }}
    </span>
    <span
      v-if="hasDupWarning"
      class="inline-flex items-center px-1.5 py-0.5 rounded-md text-[11px] font-medium border whitespace-nowrap backdrop-blur-xs shadow-2xs bg-[#fbf2dd]/95 text-[#986317] border-[#e7d09c]"
    >
      疑似重复
    </span>
  </span>
</template>
