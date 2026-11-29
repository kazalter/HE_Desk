import { defineStore } from 'pinia'
import { api, type UserInfo } from '../api/client'

export const useAuthStore = defineStore('auth', {
  state: () => ({
    checked: false,
    initialized: true,
    authenticated: false,
    user: null as UserInfo | null,
  }),
  actions: {
    async checkStatus() {
      const res = await api.authStatus()
      this.checked = true
      this.initialized = res.initialized
      this.authenticated = res.authenticated
      this.user = res.user
      return res
    },
    async bootstrap(username: string, password: string) {
      const res = await api.bootstrap(username, password)
      this.initialized = true
      this.authenticated = true
      this.user = res.user
    },
    async login(username: string, password: string) {
      const res = await api.login(username, password)
      this.initialized = true
      this.authenticated = true
      this.user = res.user
    },
    async logout() {
      try {
        await api.logout()
      } finally {
        this.authenticated = false
        this.user = null
      }
    },
    clearSession() {
      this.authenticated = false
      this.user = null
    },
  },
})
