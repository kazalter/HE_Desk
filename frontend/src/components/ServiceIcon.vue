<script setup lang="ts">
import { computed } from 'vue'
import { Box, Camera, Container, Globe, Server, Shield, Tv } from 'lucide-vue-next'

const props = defineProps<{
  icon?: string
  name?: string
}>()

const isImage = computed(() => Boolean(props.icon && (props.icon.startsWith('/') || props.icon.startsWith('http'))))

const iconComponent = computed(() => {
  switch ((props.icon || '').toLowerCase()) {
    case 'immich':
      return Camera
    case 'streamcap':
      return Tv
    case 'mihomo':
      return Globe
    case 'npm':
      return Shield
    case 'dockge':
      return Container
    case 'box':
      return Box
    default:
      return Server
  }
})
</script>

<template>
  <img
    v-if="isImage"
    :src="icon"
    :alt="name || 'service'"
    class="w-full h-full object-cover rounded-xl"
  />
  <component :is="iconComponent" v-else class="w-4 h-4 text-[#274338]" />
</template>
