import { defineStore } from 'pinia'
import { api, type SourceSyncState } from '../api/client'

export interface ToastItem {
  id: number
  kind: 'info' | 'success' | 'error'
  text: string
}

export const useAppStore = defineStore('app', {
  state: () => ({
    commandPaletteOpen: false,
    syncing: false,
    sources: [] as SourceSyncState[],
    writes: {
      he_manager_enabled: false,
      mangafinder_enabled: false,
      docker_enabled: false,
    },
    toasts: [] as ToastItem[],
    sseConnected: false,
    eventSource: null as EventSource | null,
    dataRevision: 0,
  }),
  actions: {
    notify(text: string, kind: 'info' | 'success' | 'error' = 'info') {
      const id = Date.now() + Math.floor(Math.random() * 1000)
      this.toasts.push({ id, kind, text })
      setTimeout(() => {
        this.toasts = this.toasts.filter((t) => t.id !== id)
      }, 3600)
    },
    async refreshSyncStatus() {
      try {
        const res = await api.syncStatus()
        this.sources = res.sources
        this.writes = {
          he_manager_enabled: res.writes.he_manager_enabled,
          mangafinder_enabled: res.writes.mangafinder_enabled,
          docker_enabled: Boolean(res.writes.docker_enabled),
        }
      } catch {
        // ignore background poll failures
      }
    },
    async triggerSync(tier: 'tier1' | 'tier2' | 'tier3' | 'all' = 'tier1') {
      this.syncing = true
      try {
        await api.triggerSync(tier, true)
        await this.refreshSyncStatus()
        this.dataRevision++
        this.notify('同步完成，索引已更新', 'success')
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : '同步失败'
        this.notify(msg, 'error')
      } finally {
        this.syncing = false
      }
    },
    connectSse() {
      if (this.eventSource) return
      const es = new EventSource('/api/v1/events/stream', { withCredentials: true })
      es.onopen = () => {
        this.sseConnected = true
      }
      es.onerror = () => {
        this.sseConnected = false
      }
      es.addEventListener('sync_started', () => {
        this.syncing = true
      })
      es.addEventListener('data_updated', () => {
        this.syncing = false
        this.dataRevision++
        void this.refreshSyncStatus()
      })
      this.eventSource = es
    },
    disconnectSse() {
      if (this.eventSource) {
        this.eventSource.close()
        this.eventSource = null
        this.sseConnected = false
      }
    },
  },
})
