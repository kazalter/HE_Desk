<script setup lang="ts">
import { Bookmark, Check, ExternalLink, EyeOff, Film, Heart, Image as ImageIcon, Info, SlidersHorizontal } from 'lucide-vue-next'
import { RouterLink } from 'vue-router'
import OwnershipBadge from './OwnershipBadge.vue'

withDefaults(
  defineProps<{
    mode?: 'grid' | 'list'
    title: string
    subtitle?: string
    coverUrl?: string | null
    ownership?: string
    isMissing?: boolean
    duplicateStatus?: string
    mediaBadge?: string
    primaryHref?: string | null
    primaryLabel?: string
    secondaryHref?: string | null
    secondaryLabel?: string
    hasEvidence?: boolean
    editable?: boolean
    showFavorite?: boolean
    favorite?: boolean
    showDiscoveryActions?: boolean
    authorLinkTo?: string | null
    authorName?: string
  }>(),
  {
    mode: 'grid',
    subtitle: '',
    coverUrl: null,
    primaryLabel: '打开',
    secondaryLabel: 'MangaFinder',
    hasEvidence: false,
    editable: false,
    showFavorite: false,
    favorite: false,
    showDiscoveryActions: false,
  },
)

const emit = defineEmits<{
  evidence: []
  edit: []
  toggleFavorite: []
  discoveryAction: [state: 'interested' | 'read' | 'ignored']
}>()
</script>

<template>
  <!-- Grid Poster Card (3:4 Gallery) -->
  <article
    v-if="mode === 'grid'"
    class="paper-card paper-card-hover rounded-2xl overflow-hidden flex flex-col"
  >
    <div class="relative aspect-[3/4] bg-[#efeae0] overflow-hidden group">
      <a
        v-if="primaryHref || secondaryHref"
        :href="primaryHref || secondaryHref || undefined"
        target="_blank"
        class="block w-full h-full"
      >
        <img
          v-if="coverUrl"
          :src="coverUrl"
          loading="lazy"
          class="w-full h-full object-cover group-hover:scale-[1.03] transition-transform duration-300"
        />
        <div v-else class="w-full h-full flex items-center justify-center text-[#a39b8e]">
          <Film v-if="mediaBadge === 'video'" class="w-8 h-8" />
          <ImageIcon v-else class="w-8 h-8" />
        </div>
      </a>
      <template v-else>
        <img v-if="coverUrl" :src="coverUrl" loading="lazy" class="w-full h-full object-cover" />
        <div v-else class="w-full h-full flex items-center justify-center text-[#a39b8e]">
          <ImageIcon class="w-8 h-8" />
        </div>
      </template>

      <!-- Clean Non-Overlapping Overlay Header -->
      <div class="pointer-events-none absolute inset-x-2 top-2 flex items-start justify-between gap-1.5">
        <span
          v-if="mediaBadge"
          class="px-1.5 py-0.5 rounded-md text-[10px] font-semibold uppercase tracking-wide bg-[#fffdfa]/92 text-[#1f1d19] border border-[#e5dfd3] shadow-xs backdrop-blur-xs shrink-0"
        >
          {{ mediaBadge }}
        </span>
        <span v-else></span>

        <OwnershipBadge
          v-if="ownership || isMissing || duplicateStatus"
          :ownership="ownership"
          :is-missing="isMissing"
          :duplicate-status="duplicateStatus"
          :stacked="true"
          class="shrink-0"
        />
      </div>
    </div>

    <div class="p-3.5 flex-1 flex flex-col justify-between gap-2.5">
      <div>
        <div class="text-[13px] font-semibold text-[#1f1d19] line-clamp-2 leading-snug" :title="title">
          {{ title }}
        </div>
        <div class="mt-1 text-xs text-[#847d72] truncate">
          <RouterLink
            v-if="authorLinkTo && authorName"
            :to="authorLinkTo"
            class="text-[#274338] font-medium hover:underline"
          >
            {{ authorName }}
          </RouterLink>
          <span v-else-if="authorName" class="text-[#544f46]">{{ authorName }}</span>
          <span v-if="authorName && subtitle"> · </span>
          <span v-if="subtitle">{{ subtitle }}</span>
        </div>
      </div>

      <!-- Compact Action Strip -->
      <div class="flex flex-wrap items-center gap-1.5 pt-1 border-t border-[#efeae0]">
        <a
          v-if="primaryHref"
          :href="primaryHref"
          target="_blank"
          class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[#e9f2ee] hover:bg-[#dcebe4] text-[#274338] text-[11px] font-medium transition-colors"
        >
          <span>{{ primaryLabel }}</span>
        </a>
        <a
          v-if="secondaryHref"
          :href="secondaryHref"
          target="_blank"
          class="inline-flex items-center gap-1 px-2 py-1 rounded-lg bg-[#f1ede5] hover:bg-[#ebe5d9] text-[#544f46] text-[11px] transition-colors"
          :title="secondaryLabel"
        >
          <span>MF</span>
          <ExternalLink class="w-2.5 h-2.5" />
        </a>
        <button
          v-if="hasEvidence"
          @click="emit('evidence')"
          class="inline-flex items-center gap-1 px-2 py-1 rounded-lg bg-[#f1ede5] hover:bg-[#ebe5d9] text-[#544f46] text-[11px] cursor-pointer transition-colors"
          title="查看匹配依据"
        >
          <Info class="w-3 h-3" />
          <span>依据</span>
        </button>

        <div class="ml-auto flex items-center gap-1">
          <button
            v-if="editable"
            @click="emit('edit')"
            class="p-1.5 rounded-lg bg-[#f7f5f0] hover:bg-[#ebe5d9] text-[#544f46] border border-[#e5dfd3] cursor-pointer transition-colors"
            title="编辑 / 下载"
          >
            <SlidersHorizontal class="w-3 h-3" />
          </button>
          <button
            v-if="showFavorite"
            @click="emit('toggleFavorite')"
            class="p-1.5 rounded-lg border cursor-pointer transition-colors"
            :class="
              favorite
                ? 'bg-[#faeae4] text-[#c2593a] border-[#ecc3b6]'
                : 'bg-[#f7f5f0] text-[#847d72] border-[#e5dfd3] hover:text-[#c2593a]'
            "
            :title="favorite ? '取消收藏' : '加入收藏'"
          >
            <Heart class="w-3 h-3" :class="{ 'fill-current': favorite }" />
          </button>

          <template v-if="showDiscoveryActions">
            <button
              @click="emit('discoveryAction', 'interested')"
              class="p-1.5 rounded-lg bg-[#f7f5f0] hover:bg-[#e9f2f7] text-[#544f46] hover:text-[#2b5f7a] border border-[#e5dfd3] cursor-pointer"
              title="感兴趣"
            >
              <Bookmark class="w-3 h-3" />
            </button>
            <button
              @click="emit('discoveryAction', 'read')"
              class="p-1.5 rounded-lg bg-[#f7f5f0] hover:bg-[#e9f2ee] text-[#544f46] hover:text-[#274338] border border-[#e5dfd3] cursor-pointer"
              title="标记已读"
            >
              <Check class="w-3 h-3" />
            </button>
            <button
              @click="emit('discoveryAction', 'ignored')"
              class="p-1.5 rounded-lg bg-[#f7f5f0] hover:bg-[#faeae4] text-[#544f46] hover:text-[#c2593a] border border-[#e5dfd3] cursor-pointer"
              title="忽略"
            >
              <EyeOff class="w-3 h-3" />
            </button>
          </template>
        </div>
      </div>
    </div>
  </article>

  <!-- Compact List Row -->
  <article
    v-else
    class="paper-card rounded-xl p-3 flex flex-col sm:flex-row sm:items-center gap-3 hover:border-[#d3cab9] transition-colors"
  >
    <div class="flex items-center gap-3.5 flex-1 min-w-0">
      <img
        v-if="coverUrl"
        :src="coverUrl"
        loading="lazy"
        class="w-12 h-16 rounded-lg object-cover bg-[#efeae0] shrink-0"
      />
      <div v-else class="w-12 h-16 rounded-lg bg-[#efeae0] flex items-center justify-center text-[#a39b8e] shrink-0">
        <ImageIcon class="w-4 h-4" />
      </div>

      <div class="flex-1 min-w-0">
        <div class="flex items-start justify-between gap-2">
          <div class="text-sm font-semibold text-[#1f1d19] line-clamp-1">{{ title }}</div>
          <OwnershipBadge
            v-if="ownership || isMissing || duplicateStatus"
            :ownership="ownership"
            :is-missing="isMissing"
            :duplicate-status="duplicateStatus"
            class="shrink-0"
          />
        </div>
        <div class="text-xs text-[#847d72] mt-1 truncate">
          <RouterLink
            v-if="authorLinkTo && authorName"
            :to="authorLinkTo"
            class="text-[#274338] font-medium hover:underline"
          >
            {{ authorName }}
          </RouterLink>
          <span v-else-if="authorName" class="text-[#544f46]">{{ authorName }}</span>
          <span v-if="authorName && subtitle"> · </span>
          <span v-if="subtitle">{{ subtitle }}</span>
        </div>
      </div>
    </div>

    <div class="flex items-center gap-1.5 shrink-0">
      <a
        v-if="primaryHref"
        :href="primaryHref"
        target="_blank"
        class="px-2.5 py-1 rounded-lg bg-[#e9f2ee] hover:bg-[#dcebe4] text-[#274338] text-xs font-medium"
      >
        {{ primaryLabel }}
      </a>
      <a
        v-if="secondaryHref"
        :href="secondaryHref"
        target="_blank"
        class="inline-flex items-center gap-1 px-2 py-1 rounded-lg bg-[#f1ede5] hover:bg-[#ebe5d9] text-[#544f46] text-xs"
      >
        <span>MF</span>
        <ExternalLink class="w-3 h-3" />
      </a>
      <button
        v-if="hasEvidence"
        @click="emit('evidence')"
        class="p-1.5 rounded-lg bg-[#f1ede5] hover:bg-[#ebe5d9] text-[#544f46] cursor-pointer"
        title="查看匹配依据"
      >
        <Info class="w-3.5 h-3.5" />
      </button>
      <button
        v-if="editable"
        @click="emit('edit')"
        class="p-1.5 rounded-lg bg-[#f1ede5] hover:bg-[#ebe5d9] text-[#544f46] cursor-pointer"
        title="编辑 / 下载"
      >
        <SlidersHorizontal class="w-3.5 h-3.5" />
      </button>
      <button
        v-if="showFavorite"
        @click="emit('toggleFavorite')"
        class="p-1.5 rounded-lg border cursor-pointer"
        :class="
          favorite
            ? 'bg-[#faeae4] text-[#c2593a] border-[#ecc3b6]'
            : 'bg-[#f7f5f0] text-[#847d72] border-[#e5dfd3]'
        "
      >
        <Heart class="w-3.5 h-3.5" :class="{ 'fill-current': favorite }" />
      </button>
    </div>
  </article>
</template>
