<script setup lang="ts">
import { ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { Compass, Lock } from 'lucide-vue-next'
import { useAuthStore } from '../stores/auth'

const auth = useAuthStore()
const route = useRoute()
const router = useRouter()

const username = ref('admin')
const password = ref('')
const confirmPassword = ref('')
const submitting = ref(false)
const error = ref('')

async function handleSubmit() {
  error.value = ''
  if (!auth.initialized) {
    if (password.value.length < 8) {
      error.value = '管理员密码至少需要 8 位字符'
      return
    }
    if (password.value !== confirmPassword.value) {
      error.value = '两次输入的密码不一致'
      return
    }
  }

  submitting.value = true
  try {
    if (!auth.initialized) {
      await auth.bootstrap(username.value, password.value)
    } else {
      await auth.login(username.value, password.value)
    }
    const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/'
    void router.push(redirect)
  } catch (e: unknown) {
    error.value = e instanceof Error ? e.message : '认证失败'
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <div class="min-h-screen flex items-center justify-center p-4 bg-[#f7f5f0] relative overflow-hidden">
    <!-- Subtle warm editorial wash -->
    <div
      class="pointer-events-none absolute -top-40 left-1/2 -translate-x-1/2 w-[720px] h-[360px] rounded-full opacity-50 blur-3xl"
      style="background: radial-gradient(circle, rgba(194,89,58,0.10), rgba(39,67,56,0.08), transparent 70%);"
    ></div>

    <div class="relative w-full max-w-md paper-card rounded-2xl p-8">
      <div class="flex items-center gap-3.5 mb-7">
        <div class="w-11 h-11 rounded-xl bg-[#274338] text-[#fffdfa] flex items-center justify-center shadow-xs">
          <Compass class="w-5 h-5" />
        </div>
        <div>
          <h1 class="font-display text-2xl font-semibold text-[#1f1d19] tracking-tight">He Desk</h1>
          <p class="text-xs text-[#847d72] mt-0.5">
            {{ auth.initialized ? '登录个人媒体生态工作台' : '首次启动 · 创建工作台管理员账号' }}
          </p>
        </div>
      </div>

      <form @submit.prevent="handleSubmit" class="space-y-4">
        <div>
          <label class="block text-xs font-medium text-[#544f46] mb-1.5">用户名</label>
          <input
            v-model="username"
            type="text"
            required
            autocomplete="username"
            class="w-full px-3.5 py-2.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-sm text-[#1f1d19] focus:outline-none focus:border-[#274338] focus:bg-[#fffdfa] transition-colors"
          />
        </div>

        <div>
          <label class="block text-xs font-medium text-[#544f46] mb-1.5">
            密码 {{ !auth.initialized ? '（至少 8 位）' : '' }}
          </label>
          <input
            v-model="password"
            type="password"
            required
            autocomplete="current-password"
            class="w-full px-3.5 py-2.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-sm text-[#1f1d19] focus:outline-none focus:border-[#274338] focus:bg-[#fffdfa] transition-colors"
          />
        </div>

        <div v-if="!auth.initialized">
          <label class="block text-xs font-medium text-[#544f46] mb-1.5">确认密码</label>
          <input
            v-model="confirmPassword"
            type="password"
            required
            autocomplete="new-password"
            class="w-full px-3.5 py-2.5 rounded-xl bg-[#f7f5f0] border border-[#dcd5c7] text-sm text-[#1f1d19] focus:outline-none focus:border-[#274338] focus:bg-[#fffdfa] transition-colors"
          />
        </div>

        <div
          v-if="error"
          class="px-3.5 py-2.5 rounded-xl bg-[#faeae4] border border-[#ecc3b6] text-xs text-[#9b3d22]"
        >
          {{ error }}
        </div>

        <button
          type="submit"
          :disabled="submitting"
          class="w-full inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-xl bg-[#274338] hover:bg-[#1d332a] disabled:opacity-60 text-sm font-medium text-[#fffdfa] transition-colors cursor-pointer"
        >
          <Lock class="w-4 h-4" />
          <span>{{ submitting ? '处理中...' : auth.initialized ? '进入工作台' : '创建并进入' }}</span>
        </button>
      </form>
    </div>
  </div>
</template>
