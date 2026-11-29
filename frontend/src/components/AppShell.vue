<script setup lang="ts">
import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  Activity,
  CheckCircle2,
  Compass,
  Home,
  LogOut,
  RefreshCw,
  Search,
  Server,
  Settings,
  ShieldCheck,
  ShieldOff,
  Sparkles,
  Users,
} from 'lucide-vue-next'
import { useAppStore } from '../stores/app'
import { useAuthStore } from '../stores/auth'

const route = useRoute()
const router = useRouter()
const app = useAppStore()
const auth = useAuthStore()

const desktopNavItems = [
  { name: 'home', label: '总览', to: '/', icon: Home },
  { name: 'services', label: '服务', to: '/services', icon: Server },
  { name: 'authors', label: '作者', to: '/authors', icon: Users },
  { name: 'completeness', label: '完整度', to: '/completeness', icon: CheckCircle2 },
  { name: 'feed', label: '动态', to: '/feed', icon: Activity },
  { name: 'ai', label: 'AI', to: '/ai', icon: Sparkles },
]

const mobileNavItems = [
  { name: 'home', label: '总览', to: '/', icon: Home },
  { name: 'services', label: '服务', to: '/services', icon: Server },
  { name: 'search', label: '搜索', to: '/search', icon: Search },
  { name: 'authors', label: '作者', to: '/authors', icon: Users },
  { name: 'completeness', label: '完整度', to: '/completeness', icon: CheckCircle2 },
  { name: 'feed', label: '动态', to: '/feed', icon: Activity },
  { name: 'ai', label: 'AI', to: '/ai', icon: Sparkles },
]

const heSource = computed(() => app.sources.find((s) => s.source === 'he_manager'))
const mfSource = computed(() => app.sources.find((s) => s.source === 'mangafinder'))
const anyWriteEnabled = computed(
  () => app.writes.he_manager_enabled || app.writes.mangafinder_enabled || app.writes.docker_enabled,
)
const hasSourceError = computed(
  () => heSource.value?.status === 'error' || mfSource.value?.status === 'error',
)

function statusDotClass(status?: string) {
  if (status === 'ok') return 'bg-[#2e7d5b]'
  if (status === 'error') return 'bg-[#c2593a]'
  if (status === 'running') return 'bg-[#c58b2a] animate-pulse'
  return 'bg-[#b5ada0]'
}

function isActive(name: string) {
  return (
    route.name === name ||
    (name === 'authors' && route.name === 'author-detail') ||
    (name === 'services' && route.name === 'tasks')
  )
}

async function handleLogout() {
  await auth.logout()
  void router.push({ name: 'login' })
}
</script>

<template>
  <div class="min-h-screen flex flex-col bg-[#f7f5f0] text-[#1f1d19]">
    <!-- Sticky Minimal Top Navigation Bar -->
    <header class="h-16 sticky top-0 z-30 border-b border-[#e5dfd3] bg-[#faf8f4]/92 backdrop-blur-md">
      <div class="max-w-[1380px] h-full mx-auto px-4 sm:px-6 lg:px-8 flex items-center justify-between gap-3 overflow-x-clip">
        <!-- Brand & Desktop Nav -->
        <div class="flex items-center gap-4 xl:gap-6 min-w-0">
          <RouterLink to="/" class="flex items-center gap-2.5 shrink-0 group">
            <div class="w-8 h-8 rounded-xl bg-[#274338] text-[#fffdfa] flex items-center justify-center shadow-xs group-hover:bg-[#1d332a] transition-colors">
              <Compass class="w-4 h-4" />
            </div>
            <div class="leading-tight">
              <span class="font-display text-[17px] font-semibold tracking-tight text-[#1f1d19] whitespace-nowrap">He Desk</span>
            </div>
          </RouterLink>

          <nav class="hidden lg:flex items-center gap-1 min-w-0">
            <RouterLink
              v-for="item in desktopNavItems"
              :key="item.name"
              :to="item.to"
              class="inline-flex items-center gap-1.5 px-2.5 xl:px-3 py-1.5 rounded-lg text-sm whitespace-nowrap transition-colors"
              :class="
                isActive(item.name)
                  ? 'bg-[#274338] text-[#fffdfa] font-medium shadow-xs'
                  : 'text-[#544f46] hover:text-[#1f1d19] hover:bg-[#ebe5d9]/70'
              "
            >
              <component :is="item.icon" class="w-3.5 h-3.5 shrink-0" />
              <span>{{ item.label }}</span>
            </RouterLink>
          </nav>
        </div>

        <!-- Compact Search Trigger & Actions -->
        <div class="shrink-0 flex items-center gap-1.5 sm:gap-2">
          <button
            @click="app.commandPaletteOpen = true"
            class="flex items-center justify-center sm:justify-between gap-2 h-9 w-9 sm:w-36 xl:w-48 sm:px-3 rounded-xl border text-xs transition-colors cursor-pointer"
            :class="
              route.name === 'search'
                ? 'bg-[#e9f2ee] border-[#c4ddd2] text-[#274338]'
                : 'bg-[#f1ede5] hover:bg-[#ebe5d9] border-[#e0d9cb] text-[#544f46]'
            "
            title="全局搜索 (Ctrl/⌘ + K)"
          >
            <span class="flex items-center gap-1.5 min-w-0">
              <Search class="w-3.5 h-3.5 text-[#847d72] shrink-0" />
              <span class="truncate hidden sm:inline">全局检索...</span>
            </span>
            <kbd class="hidden xl:inline-block px-1.5 py-0.5 text-[10px] font-medium rounded bg-[#fffdfa] text-[#544f46] border border-[#dcd5c7] shrink-0">
              ⌘K
            </kbd>
          </button>

          <!-- Compact Source & Write Status Pill -->
          <RouterLink
            to="/settings"
            class="hidden xl:inline-flex items-center gap-2 h-9 px-2.5 rounded-xl bg-[#fffdfa] border border-[#e5dfd3] hover:border-[#d3cab9] text-[11px] text-[#544f46] transition-colors"
            :title="`同步与写授权状态 · HE: ${heSource?.status || 'idle'} | MF: ${mfSource?.status || 'idle'} | ${anyWriteEnabled ? '写授权已开启' : '默认只读'}`"
          >
            <span class="inline-flex items-center gap-1">
              <span class="w-2 h-2 rounded-full" :class="statusDotClass(heSource?.status)"></span>
              <span>HE</span>
            </span>
            <span class="text-[#d3cab9]">|</span>
            <span class="inline-flex items-center gap-1">
              <span class="w-2 h-2 rounded-full" :class="statusDotClass(mfSource?.status)"></span>
              <span>MF</span>
            </span>
            <ShieldCheck v-if="anyWriteEnabled" class="w-3.5 h-3.5 text-[#986317] ml-0.5" />
            <ShieldOff v-else class="w-3.5 h-3.5 text-[#847d72] ml-0.5" />
          </RouterLink>

          <!-- Sync Button -->
          <button
            @click="app.triggerSync('tier1')"
            :disabled="app.syncing"
            class="inline-flex items-center justify-center gap-1.5 h-9 px-2.5 rounded-xl text-xs font-medium bg-[#fffdfa] hover:bg-[#e9f2ee] text-[#274338] border border-[#cddad3] disabled:opacity-50 transition-colors cursor-pointer"
            title="立即增量同步"
          >
            <RefreshCw class="w-3.5 h-3.5 shrink-0" :class="{ 'animate-spin': app.syncing }" />
            <span class="hidden xl:inline whitespace-nowrap">{{ app.syncing ? '同步中' : '同步' }}</span>
          </button>

          <!-- Settings Icon Button -->
          <RouterLink
            to="/settings"
            class="relative inline-flex items-center justify-center h-9 w-9 rounded-xl border transition-colors"
            :class="
              isActive('settings')
                ? 'bg-[#274338] text-[#fffdfa] border-[#274338] shadow-xs'
                : 'bg-[#fffdfa] border-[#e5dfd3] text-[#544f46] hover:text-[#1f1d19] hover:bg-[#f1ede5]'
            "
            title="连接配置与系统设置"
          >
            <Settings class="w-4 h-4" />
            <span
              v-if="hasSourceError && !isActive('settings')"
              class="absolute top-1.5 right-1.5 w-2 h-2 rounded-full bg-[#c2593a] ring-2 ring-[#fffdfa]"
            ></span>
          </RouterLink>

          <!-- User / Logout -->
          <button
            @click="handleLogout"
            class="inline-flex items-center justify-center h-9 w-9 rounded-xl text-[#847d72] hover:text-[#c2593a] hover:bg-[#faeae4]/60 transition-colors cursor-pointer"
            :title="`退出登录 (${auth.user?.username || 'admin'})`"
          >
            <LogOut class="w-4 h-4" />
          </button>
        </div>
      </div>
    </header>

    <!-- Spacious Canvas -->
    <main class="flex-1 w-full max-w-[1380px] mx-auto px-4 sm:px-6 lg:px-8 py-6 lg:py-8 pb-24 lg:pb-10">
      <slot />
    </main>

    <!-- Mobile & Tablet Bottom Nav (< lg) -->
    <nav class="lg:hidden fixed bottom-0 inset-x-0 z-30 bg-[#fffdfa]/95 backdrop-blur-md border-t border-[#e5dfd3] flex items-center justify-around gap-1 overflow-x-auto px-2 py-1.5">
      <RouterLink
        v-for="item in mobileNavItems"
        :key="item.name"
        :to="item.to"
        class="shrink-0 min-w-[50px] flex flex-col items-center gap-0.5 px-2.5 py-1 text-[11px]"
        :class="isActive(item.name) ? 'text-[#274338] font-semibold' : 'text-[#847d72]'"
      >
        <component :is="item.icon" class="w-4 h-4" />
        <span>{{ item.label }}</span>
      </RouterLink>
    </nav>
  </div>
</template>
