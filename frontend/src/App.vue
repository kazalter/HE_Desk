<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, watch } from 'vue'
import { useRoute } from 'vue-router'
import AppShell from './components/AppShell.vue'
import CommandPalette from './components/CommandPalette.vue'
import { useAppStore } from './stores/app'
import { useAuthStore } from './stores/auth'

const route = useRoute()
const auth = useAuthStore()
const app = useAppStore()

const isLoginRoute = computed(() => route.name === 'login')

function handleKeydown(e: KeyboardEvent) {
  if (!auth.authenticated) return
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault()
    app.commandPaletteOpen = !app.commandPaletteOpen
  }
}

watch(
  () => auth.authenticated,
  (authed) => {
    if (authed) {
      app.connectSse()
      void app.refreshSyncStatus()
    } else {
      app.disconnectSse()
    }
  },
  { immediate: true },
)

onMounted(() => {
  window.addEventListener('keydown', handleKeydown)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', handleKeydown)
  app.disconnectSse()
})
</script>

<template>
  <div v-if="isLoginRoute" class="min-h-screen bg-[#f7f5f0] text-[#1f1d19]">
    <RouterView />
  </div>
  <AppShell v-else>
    <RouterView />
    <CommandPalette />
  </AppShell>

  <!-- Toast stack -->
  <div class="fixed bottom-20 lg:bottom-5 right-4 z-50 flex flex-col gap-2 max-w-sm pointer-events-none">
    <div
      v-for="t in app.toasts"
      :key="t.id"
      class="pointer-events-auto rounded-xl border px-4 py-2.5 text-sm shadow-lg backdrop-blur-md transition-all"
      :class="{
        'bg-[#e9f2ee]/95 border-[#b7d6c8] text-[#1d332a]': t.kind === 'success',
        'bg-[#faeae4]/95 border-[#e8bfb2] text-[#8d371e]': t.kind === 'error',
        'bg-[#fffdfa]/95 border-[#d3cab9] text-[#1f1d19]': t.kind === 'info',
      }"
    >
      {{ t.text }}
    </div>
  </div>
</template>
