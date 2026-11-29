export interface UserInfo {
  id: number
  username: string
  is_admin: boolean
}

export interface AuthStatusResp {
  initialized: boolean
  authenticated: boolean
  user: UserInfo | null
}

export interface SourceSyncState {
  source: 'he_manager' | 'mangafinder' | string
  status: string
  last_tier1_at: string | null
  last_tier2_at: string | null
  last_tier3_at: string | null
  last_success_at: string | null
  last_error: string | null
  he_max_media_id?: number
  mf_last_event_id?: number
  mf_last_op_id?: number
}

export interface ContinueItem {
  id: number
  title: string
  media_type: 'manga' | 'video' | 'image' | 'audio' | string
  proxy_cover_url: string | null
  duration: number | null
  page_count: number | null
  progress: number
  progress_percent: number | null
  view_status: string
  rating: number
  favorite: boolean
  artist: string | null
  last_opened_at: string | null
  deep_link: string
}

export interface MatchInfo {
  link_id: number
  ownership?: string
  link_kind?: string
  link_status?: string
  status?: string
  match_method?: string
  confidence: number
  evidence: Array<Record<string, unknown>>
  he_media_id?: number
  id?: number
  title?: string
  he_title?: string
  media_type?: string
  proxy_cover_url?: string | null
  view_status?: string
  he_view_status?: string
  progress?: number
  he_progress?: number
  page_count?: number | null
  he_page_count?: number | null
  rating?: number
  he_rating?: number
  favorite?: boolean
  he_favorite?: boolean
  is_missing?: boolean
  he_is_missing?: boolean
  duplicate_status?: string
  he_duplicate_status?: string
  tags?: Array<{ id: number; name: string; namespace: string; count?: number }>
  he_tags?: Array<{ id: number; name: string; namespace: string; count?: number }>
  deep_link?: string
  he_deep_link?: string
}

export interface DiscoveryItem {
  id: number
  author_id: number
  unified_author_id: number | null
  author_name: string
  group_id: number | null
  work_id: number | null
  provider: string
  external_id: string
  event_type: string
  title: string
  proxy_cover_url: string | null
  state: string
  created_at: string
  ownership: 'owned_exact' | 'owned_probable' | 'missing' | string
  match_info: MatchInfo | null
  mf_deep_link: string
}

export interface IngestItem {
  id: number
  title: string
  media_type: string
  proxy_cover_url: string | null
  page_count: number | null
  duration: number | null
  rating: number
  favorite: boolean
  view_status: string
  progress: number
  artist: string | null
  source_site: string | null
  is_missing: boolean
  duplicate_status: string
  tags?: Array<{ id: number; name: string; namespace: string; count?: number }>
  created_at: string
  deep_link: string
}

export interface PlannedReleaseItem {
  id: number
  author_id?: number
  unified_author_id?: number | null
  author_name?: string
  title: string
  status: string
  release_date: string | null
  event_code: string | null
  booth: string | null
  linked_group_id: number | null
  signal_count: number
  updated_at: string | null
  mf_deep_link?: string
}

export interface FeedItem {
  id: string
  source: 'he_manager' | 'mangafinder' | string
  kind: 'discovery' | 'signal' | 'social_activity' | 'ingest_batch' | 'sync_log' | string
  importance: 'high' | 'normal' | 'low' | string
  title: string
  summary: string
  occurred_at: string
  is_read: boolean
  unified_author_id: number | null
  mf_author_id: number | null
  mf_group_id: number | null
  he_media_id: number | null
  upstream_id: string | null
  proxy_cover_url: string | null
  deep_link: string | null
  metadata: Record<string, unknown>
}

export interface HomeResponse {
  continue_items: ContinueItem[]
  attention: {
    unread_discoveries: number
    pending_signals: number
    unread_activities: number
    upcoming_releases: number
    pending_work_suggestions: number
    pending_author_suggestions: number
    he_missing_count: number
    he_dedup_pending: number
    he_total_media: number
  }
  recent_discoveries: DiscoveryItem[]
  recent_ingests: IngestItem[]
  upcoming_releases: PlannedReleaseItem[]
  important_feed: FeedItem[]
  sources: SourceSyncState[]
  writes: {
    he_manager_enabled: boolean
    mangafinder_enabled: boolean
  }
  public_urls: {
    he_manager: string
    mangafinder: string
  }
}

export interface AiStatusResponse {
  local_advisor: {
    enabled: boolean
    label: string
  }
  he_manager: {
    configured: boolean
    writes_enabled: boolean
    recommend_status: {
      deepseek_configured?: boolean
      model?: string
      reachable?: boolean
    }
    assistant_status: {
      enabled?: boolean
      busy?: boolean
      active_run_id?: string | null
      error_code?: string | null
      reachable?: boolean
    }
    error: string | null
  }
  mangafinder: {
    admin_configured: boolean
    writes_enabled: boolean
    agent_status: {
      enabled?: boolean
      configured?: boolean
      provider?: string
      model?: string
      prompt_version?: string
      reachable?: boolean
    }
    error: string | null
  }
  public_urls: {
    he_manager: string
    mangafinder: string
  }
}

export interface CrossQueryItem {
  kind: 'mf_missing' | 'he_media' | 'planned' | 'signal' | 'link_suggestion'
  title: string
  subtitle: string
  reason: string
  ownership: string
  proxy_cover_url: string | null
  he_media_id: number | null
  he_deep_link: string | null
  he_favorite: boolean | null
  he_rating: number | null
  he_view_status: string | null
  he_tags: Array<{ id: number; name: string; namespace: string }>
  mf_group_id: number | null
  mf_work_id: number | null
  mf_provider: string | null
  mf_providers: string[]
  mf_deep_link: string | null
  unified_author_id: number | null
  meta: string
}

export interface CrossQueryResponse {
  intent: string
  title: string
  summary: string
  highlights: Array<{ label: string; value: string; tone: string }>
  author_rankings: Array<{
    unified_author_id: number | null
    mf_author_id: number | null
    name: string
    owned_count: number
    missing_count: number
    completion_rate: number | null
  }>
  items: CrossQueryItem[]
  action_links: Array<{ label: string; to: string }>
  suggested_prompts: string[]
}

export interface HeRecommendItem {
  media: {
    id: number
    title: string
    media_type: string
    artist?: string | null
    page_count?: number | null
    rating: number
    favorite: boolean
    view_status: string
    tags?: Array<{ id: number; name: string; namespace: string }>
  }
  reason: string
  matched_tags: string[]
  score: number
  proxy_cover_url: string | null
  deep_link: string | null
}

export interface HeRecommendResponse {
  recommendations: HeRecommendItem[]
  parsed_preferences: Record<string, unknown>
  ai_enabled: boolean
  candidate_count: number
  message?: string | null
}

export interface HeAssistantSession {
  id: string
  title: string
  state: string
  created_at: string
  updated_at: string
}

export interface HeAssistantMessage {
  id: string
  role: 'user' | 'assistant'
  content: string
  run_id: string
  status: string
}

export interface HeAssistantRun {
  id: string
  session_id: string
  status: string
  final_message_id: string
  output: string
  error_code?: string | null
}

export interface HeAssistantProposal {
  id: string
  kind: string
  title?: string
  reason?: string
  state: string
  session_id: string
  session_title?: string
  before: Record<string, unknown>
  after: Record<string, unknown>
  payload_hash: string
  targets?: Array<Record<string, unknown>>
}

export interface MfAssistantMessage {
  role: 'user' | 'assistant'
  content: string
}

export interface MfAssistantProposal {
  id: string
  title: string
  reason: string
  changes: Array<{ field: string; before: string; after: string }>
  expires_at: string
}

export interface MfAssistantChatResponse {
  answer: string
  citations: Array<{ label: string; url: string }>
  proposal: MfAssistantProposal | null
  model: string
}

export interface SearchAuthorResult {
  id: number
  canonical_name: string
  mf_author_id: number | null
  proxy_avatar_url: string | null
  x_handle: string | null
  aliases: string[]
  circle_names: string[]
  linked_he_count: number
  mf_deep_link: string | null
}

export interface SearchWorkResult {
  kind: 'unified_work' | 'he_only' | string
  mf_group_id: number | null
  title: string
  author_names: string[]
  mf_author_id: number | null
  ownership: 'owned_exact' | 'owned_probable' | 'missing' | string
  media_type: string
  proxy_cover_url: string | null
  providers: string[]
  tags: string[]
  edition_count: number
  latest_source_at: string | null
  mf_deep_link: string | null
  he_media: MatchInfo | null
}

export interface SearchResponse {
  query: string
  authors: SearchAuthorResult[]
  works: SearchWorkResult[]
  planned: PlannedReleaseItem[]
  signals: Array<{
    id: number
    author_id: number
    author_name: string
    kind: string
    title: string
    event_code: string | null
    release_date: string | null
    status: string
    confidence: number
    mf_deep_link: string
  }>
}

export interface AuthorSummary {
  id: number
  canonical_name: string
  mf_author_id: number | null
  proxy_avatar_url: string | null
  x_handle: string | null
  aliases: string[]
  circle_names: string[]
  mf_total_works: number
  owned_exact: number
  owned_probable: number
  missing: number
  upcoming_count: number
  he_media_count: number
  linked_he_creators: number
  suggested_links: number
  completeness: number
  mf_deep_link: string | null
  x_last_synced_at: string | null
  last_checked_at: string | null
}

export interface AuthorLinkItem {
  id: number
  he_creator_key: string
  kind: string
  screen_name: string | null
  display_name: string | null
  media_count: number
  posts_known: number
  posts_pending: number
  proxy_cover_url: string | null
  match_method: string
  confidence: number
  status: string
  evidence: Array<Record<string, unknown>>
  he_deep_link: string
}

export interface AuthorWorkGroupItem {
  mf_group_id: number
  title: string
  description: string | null
  proxy_cover_url: string | null
  status: string | null
  year: number | null
  language: string | null
  tags: string[]
  providers: string[]
  sources: Array<{
    work_id?: number
    provider: string
    external_id: string
    source_url: string | null
    canonical_source_key: string | null
  }>
  edition_count: number
  first_source_at: string | null
  latest_source_at: string | null
  ownership: 'owned_exact' | 'owned_probable' | 'missing' | string
  he_media: MatchInfo | null
  mf_deep_link: string
}

export interface AuthorDetailResponse {
  author: {
    id: number
    canonical_name: string
    mf_author_id: number | null
    proxy_avatar_url: string | null
    x_handle: string | null
    x_display_name: string | null
    x_last_synced_at: string | null
    x_sync_error: string | null
    last_checked_at: string | null
    identity_note: string | null
    aliases: string[]
    circle_names: string[]
    mf_deep_link: string | null
  }
  completeness: {
    total_mf_groups: number
    owned_exact: number
    owned_probable: number
    missing: number
    he_other_count: number
    ratio: number
  }
  links: AuthorLinkItem[]
  works: AuthorWorkGroupItem[]
  he_other_media: IngestItem[]
  planned_releases: PlannedReleaseItem[]
  social_digest: {
    summary: string
    period_type: string
    period_start: string | null
    period_end: string | null
    highlights: Array<{ text: string; category?: string; importance?: string }>
    uncertainties: Array<string>
    model: string | null
    updated_at: string | null
  } | null
  social_signals: Array<{
    id: number
    kind: string
    title: string
    event_code: string | null
    booth: string | null
    release_date: string | null
    store_urls: string[]
    confidence: number
    status: string
    is_read: boolean
    evidence: Array<Record<string, unknown>>
    updated_at: string
    mf_deep_link: string
  }>
  social_activities: Array<{
    id: number
    category: string
    headline: string
    summary: string
    importance: string
    is_read: boolean
    ended_at: string
  }>
}

export interface PublicSettingsView {
  he_manager_url: string
  he_manager_public_url: string
  he_manager_username: string
  he_manager_password_set: boolean
  he_manager_writes_enabled: boolean
  mangafinder_url: string
  mangafinder_public_url: string
  mangafinder_admin_password_set: boolean
  mangafinder_writes_enabled: boolean
  docker_writes_enabled: boolean
  stacks_dir: string
  webhook_secret_set: boolean
}

export interface SystemMetricsResponse {
  cpu_percent: number
  memory: {
    total_bytes: number
    used_bytes: number
    available_bytes: number
    percent: number
  }
  disk: {
    total_bytes: number
    used_bytes: number
    available_bytes: number
    percent: number
  }
  uptime_seconds: number
  loadavg: string
  docker: {
    available: boolean
    total: number
    running: number
    healthy: number
    unhealthy: number
    stopped: number
    alerts: Array<{
      id: string
      name: string
      stack: string | null
      state: string
      status: string
      severity: 'error' | 'warn'
    }>
  }
}

export interface NavServiceItem {
  id: number
  name: string
  group_name: string
  url: string
  description: string
  icon: string
  ping_url: string | null
  linked_stack: string | null
  linked_container: string | null
  pinned: boolean
  sort_order: number
  live_status: 'running' | 'stopped' | 'unhealthy' | 'unknown' | string
  container_id: string | null
  container_status_text: string | null
}

export interface NavBookmarkItem {
  id: number
  name: string
  group_name: string
  abbr: string
  url: string
  sort_order: number
}

export interface DockerContainerItem {
  id: string
  name: string
  image: string
  state: string
  status: string
  ports: string
  project: string | null
  service: string | null
  created_at: string
}

export interface StackSummaryItem {
  name: string
  compose_filename: string | null
  has_env: boolean
  status: 'active' | 'partial' | 'inactive' | 'empty' | string
  running_count: number
  total_count: number
  is_self: boolean
  containers: DockerContainerItem[]
}

export interface StackDetailResponse {
  name: string
  compose_filename: string | null
  compose_content: string
  env_content: string
  has_env: boolean
  status: string
  is_self: boolean
  containers: DockerContainerItem[]
}

export interface StackJob {
  id: string
  stack_name: string
  action: string
  status: 'running' | 'ok' | 'error' | string
  output: string
  exit_code: number | null
  started_at: string
  finished_at: string | null
}

export interface StackRevisionItem {
  id: number
  compose_filename: string
  compose_content: string
  env_content: string
  actor_username: string
  note: string
  created_at: string
}

export interface DockerStatItem {
  cpu: string
  mem_usage: string
  mem_perc: string
  net_io: string
}

export interface SuggestionsResponse {
  author_suggestions: Array<{
    id: number
    unified_author_id: number
    canonical_name: string
    mf_proxy_avatar_url: string | null
    he_creator_key: string
    he_kind: string
    he_display_name: string | null
    he_media_count: number
    he_proxy_cover_url: string | null
    match_method: string
    confidence: number
    evidence: Array<Record<string, unknown>>
  }>
  work_suggestions: Array<{
    id: number
    mf_group_id: number
    mf_title: string
    mf_proxy_cover_url: string | null
    he_media_id: number
    he_title: string
    he_artist: string | null
    he_pages: number | null
    he_proxy_cover_url: string | null
    he_deep_link: string
    match_method: string
    confidence: number
    evidence: Array<Record<string, unknown>>
  }>
}

export interface CompletenessAuthorRow {
  unified_author_id: number | null
  mf_author_id: number
  name: string
  proxy_avatar_url: string | null
  x_handle: string | null
  total: number
  owned_exact: number
  owned_probable: number
  missing: number
  upcoming_count: number
  ratio: number
  mf_deep_link: string
}

export interface CompletenessOverviewResponse {
  summary: {
    tracked_authors: number
    total_mf_groups: number
    owned_exact: number
    owned_probable: number
    missing: number
    ratio: number
    he_missing_files: number
    he_suspected_duplicates: number
    pending_suggestions: number
  }
  authors: CompletenessAuthorRow[]
  series: Array<{ id: number; title: string; missing_volumes: unknown[] }>
}

export interface CompletenessWorkItem {
  kind: string
  mf_group_id: number | null
  title: string
  author_names: string[]
  mf_author_id?: number | null
  ownership: string
  proxy_cover_url: string | null
  providers: string[]
  edition_count?: number
  latest_source_at?: string | null
  mf_deep_link?: string | null
  first_work_id?: number | null
  first_provider?: string | null
  he_media: MatchInfo | null
}

export interface HeMediaPickerItem {
  id: number
  title: string
  media_type: string
  artist: string | null
  page_count: number | null
  proxy_cover_url: string | null
  deep_link: string
}

export interface TasksOverviewResponse {
  pipeline: {
    unread_discoveries: number
    mf_active_jobs: number
    mf_failed_downloads: number
    he_auto_sync_sources: number
    he_dedup_pending: number
    he_missing_files: number
  }
  mangafinder: {
    jobs: Array<{ id: number; kind: string; status: string; error?: string | null; created_at?: string }>
    failed_downloads: { items: unknown[]; has_more?: boolean }
    storage: { file_count?: number; byte_size?: number }
    source_health: unknown[]
  }
  he_manager: {
    folders: unknown[]
    auto_sync_status: {
      sources?: Array<{
        source_type: string
        source_id: number
        source_name: string
        last_status?: string
        last_message?: string
      }>
    }
    auto_sync_logs: Array<{
      id: number
      source_type: string
      source_id: number
      action: string
      status: string
      synced_count: number
      downloaded_count: number
      failed_count: number
      message: string
      started_at: string
    }>
    dedup_summary: Record<string, unknown>
    dedup_candidates: {
      total?: number
      items?: Array<{
        id: number
        level: string
        similarity: number
        status: string
        existing?: { title?: string }
        candidate?: { title?: string }
      }>
    }
  }
  writes: {
    he_manager_enabled: boolean
    mangafinder_enabled: boolean
  }
  public_urls: {
    he_manager: string
    mangafinder: string
  }
}

export class ApiError extends Error {
  status: number
  code: string

  constructor(status: number, code: string, message: string) {
    super(message)
    this.status = status
    this.code = code
  }
}

let onUnauthorized: (() => void) | null = null
export function setUnauthorizedHandler(fn: () => void) {
  onUnauthorized = fn
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers = new Headers(init.headers)
  if (init.body && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json')
  }
  const resp = await fetch(`/api/v1${path}`, {
    ...init,
    credentials: 'include',
    headers,
  })
  if (!resp.ok) {
    let errCode = 'http_error'
    let errMsg = `HTTP ${resp.status}`
    try {
      const data = await resp.json()
      errCode = data.code || errCode
      errMsg = data.error || errMsg
    } catch {
      // ignore non-JSON body
    }
    if (resp.status === 401 && onUnauthorized && !path.startsWith('/auth/')) {
      onUnauthorized()
    }
    throw new ApiError(resp.status, errCode, errMsg)
  }
  return resp.json() as Promise<T>
}

export const api = {
  authStatus: () => request<AuthStatusResp>('/auth/status'),
  bootstrap: (username: string, password: string) =>
    request<{ user: UserInfo }>('/auth/bootstrap', {
      method: 'POST',
      body: JSON.stringify({ username, password }),
    }),
  login: (username: string, password: string) =>
    request<{ user: UserInfo }>('/auth/login', {
      method: 'POST',
      body: JSON.stringify({ username, password }),
    }),
  logout: () => request<{ ok: boolean }>('/auth/logout', { method: 'POST' }),

  home: () => request<HomeResponse>('/home'),
  search: (params: { q: string; scope?: string; ownership?: string; media_type?: string; limit?: number }) => {
    const qs = new URLSearchParams()
    qs.set('q', params.q)
    if (params.scope) qs.set('scope', params.scope)
    if (params.ownership) qs.set('ownership', params.ownership)
    if (params.media_type) qs.set('media_type', params.media_type)
    if (params.limit) qs.set('limit', String(params.limit))
    return request<SearchResponse>(`/search?${qs.toString()}`)
  },
  authors: (params?: { q?: string; filter?: string; sort?: string }) => {
    const qs = new URLSearchParams()
    if (params?.q) qs.set('q', params.q)
    if (params?.filter) qs.set('filter', params.filter)
    if (params?.sort) qs.set('sort', params.sort)
    return request<{ authors: AuthorSummary[] }>(`/authors?${qs.toString()}`)
  },
  authorDetail: (id: number) => request<AuthorDetailResponse>(`/authors/${id}`),
  feed: (params?: { source?: string; kind?: string; importance?: string; unread_only?: boolean; limit?: number; offset?: number }) => {
    const qs = new URLSearchParams()
    if (params?.source) qs.set('source', params.source)
    if (params?.kind) qs.set('kind', params.kind)
    if (params?.importance) qs.set('importance', params.importance)
    if (params?.unread_only) qs.set('unread_only', 'true')
    if (params?.limit) qs.set('limit', String(params.limit))
    if (params?.offset) qs.set('offset', String(params.offset))
    return request<{ items: FeedItem[]; total: number; unread_count: number }>(`/feed?${qs.toString()}`)
  },

  suggestions: () => request<SuggestionsResponse>('/links/suggestions'),
  confirmAuthorLink: (id: number) => request('/links/authors/' + id + '/confirm', { method: 'POST' }),
  rejectAuthorLink: (id: number) => request('/links/authors/' + id + '/reject', { method: 'POST' }),
  manualAuthorLink: (unified_author_id: number, he_creator_key: string) =>
    request('/links/authors/manual', {
      method: 'POST',
      body: JSON.stringify({ unified_author_id, he_creator_key }),
    }),
  confirmWorkLink: (id: number) => request('/links/works/' + id + '/confirm', { method: 'POST' }),
  rejectWorkLink: (id: number) => request('/links/works/' + id + '/reject', { method: 'POST' }),
  manualWorkLink: (mf_group_id: number, he_media_id: number) =>
    request('/links/works/manual', {
      method: 'POST',
      body: JSON.stringify({ mf_group_id, he_media_id }),
    }),
  heCreatorsPicker: (q = '') =>
    request<{ creators: Array<{ creator_key: string; kind: string; screen_name: string | null; display_name: string | null; media_count: number }> }>(
      `/links/he-creators?q=${encodeURIComponent(q)}`,
    ),
  heMediaSearchPicker: (q = '') =>
    request<{ items: HeMediaPickerItem[] }>(`/links/he-media-search?q=${encodeURIComponent(q)}`),

  completenessOverview: () => request<CompletenessOverviewResponse>('/completeness/overview'),
  completenessWorks: (params: { status?: string; author_id?: number; q?: string; limit?: number; offset?: number }) => {
    const qs = new URLSearchParams()
    if (params.status) qs.set('status', params.status)
    if (params.author_id !== undefined) qs.set('author_id', String(params.author_id))
    if (params.q) qs.set('q', params.q)
    if (params.limit) qs.set('limit', String(params.limit))
    if (params.offset) qs.set('offset', String(params.offset))
    return request<{ items: CompletenessWorkItem[]; total: number }>(`/completeness/works?${qs.toString()}`)
  },
  tasksOverview: () => request<TasksOverviewResponse>('/tasks/overview'),

  patchHeMedia: (id: number, payload: { favorite?: boolean; rating?: number; view_status?: string }) =>
    request(`/actions/he-manager/media/${id}`, {
      method: 'PATCH',
      body: JSON.stringify(payload),
    }),
  addHeMediaTag: (id: number, name: string, namespace = 'general') =>
    request(`/actions/he-manager/media/${id}/tags`, {
      method: 'POST',
      body: JSON.stringify({ name, namespace }),
    }),
  removeHeMediaTag: (id: number, tagId: number) =>
    request(`/actions/he-manager/media/${id}/tags/${tagId}`, {
      method: 'DELETE',
    }),
  scanHeFolders: () => request('/actions/he-manager/folders/scan-all', { method: 'POST' }),
  triggerHeAutoSync: (sourceType: string, sourceId: number) =>
    request(`/actions/he-manager/auto-sync/${encodeURIComponent(sourceType)}/${sourceId}/trigger`, {
      method: 'POST',
    }),
  patchMfDiscovery: (id: number, state: 'unread' | 'read' | 'interested' | 'ignored') =>
    request(`/actions/mangafinder/discovery/${id}`, {
      method: 'PATCH',
      body: JSON.stringify({ state }),
    }),
  bulkMfDiscovery: (state: 'read' | 'ignored', author_id?: number, ids?: number[]) =>
    request('/actions/mangafinder/discovery/bulk', {
      method: 'POST',
      body: JSON.stringify({ state, author_id, ids }),
    }),
  patchMfAuthor: (id: number, payload: { aliases?: string[]; circle_names?: string[]; identity_note?: string }) =>
    request(`/actions/mangafinder/authors/${id}`, {
      method: 'PATCH',
      body: JSON.stringify(payload),
    }),
  refreshMfAuthor: (id: number) =>
    request(`/actions/mangafinder/authors/${id}/refresh`, { method: 'POST' }),
  reviewMfSignal: (id: number, decision: 'confirm' | 'reject') =>
    request(`/actions/mangafinder/signals/${id}/review`, {
      method: 'POST',
      body: JSON.stringify({ decision }),
    }),
  markMfSignalRead: (id: number) =>
    request(`/actions/mangafinder/signals/${id}/read`, { method: 'POST' }),
  markMfActivityRead: (id: number) =>
    request(`/actions/mangafinder/activity/${id}/read`, { method: 'POST' }),
  startMfWorkDownload: (workId: number, provider: string, confirmLibraryRisk = false) =>
    request(`/actions/mangafinder/works/${workId}/download`, {
      method: 'POST',
      body: JSON.stringify({ provider, confirm_library_risk: confirmLibraryRisk }),
    }),
  auditLogs: (limit = 100) =>
    request<{ logs: Array<{ id: number; actor_username: string; target_source: string; action: string; target_id: string; payload: Record<string, unknown>; status: string; error_message: string | null; created_at: string }> }>(`/audit-logs?limit=${limit}`),

  getSettings: () => request<PublicSettingsView>('/settings'),
  updateSettings: (payload: Record<string, unknown>) =>
    request<PublicSettingsView>('/settings', {
      method: 'PUT',
      body: JSON.stringify(payload),
    }),
  testSource: (source: 'he_manager' | 'mangafinder' | 'docker') =>
    request<Record<string, unknown>>(`/settings/test/${source}`, { method: 'POST' }),
  syncStatus: () =>
    request<{
      sources: SourceSyncState[]
      counts: Record<string, number>
      writes: { he_manager_enabled: boolean; mangafinder_enabled: boolean; docker_enabled?: boolean }
    }>('/sync/status'),
  triggerSync: (tier: 'tier1' | 'tier2' | 'tier3' | 'all', wait = false) =>
    request(`/sync/trigger${wait ? '?wait=true' : ''}`, {
      method: 'POST',
      body: JSON.stringify({ tier }),
    }),

  aiStatus: () => request<AiStatusResponse>('/ai/status'),
  aiCrossQuery: (query: string, intent?: string) =>
    request<CrossQueryResponse>('/ai/cross-query', {
      method: 'POST',
      body: JSON.stringify({ query, intent }),
    }),
  aiHeRecommend: (payload: {
    query: string
    limit?: number
    preferred_tags?: string[]
    avoid_tags?: string[]
  }) =>
    request<HeRecommendResponse>('/ai/he-manager/recommend', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  aiHeSessions: () =>
    request<{ items: HeAssistantSession[]; total: number }>('/ai/he-manager/sessions'),
  aiHeCreateSession: (title = 'He Desk 对话') =>
    request<HeAssistantSession>('/ai/he-manager/sessions', {
      method: 'POST',
      body: JSON.stringify({ title }),
    }),
  aiHeDeleteSession: (id: string) =>
    request(`/ai/he-manager/sessions/${encodeURIComponent(id)}`, { method: 'DELETE' }),
  aiHeSessionMessages: (id: string) =>
    request<{ items: HeAssistantMessage[]; total: number }>(
      `/ai/he-manager/sessions/${encodeURIComponent(id)}/messages`,
    ),
  aiHeSessionProposals: (id: string) =>
    request<{ items: HeAssistantProposal[]; total: number }>(
      `/ai/he-manager/sessions/${encodeURIComponent(id)}/proposals`,
    ),
  aiHeSubmitRun: (sessionId: string, input: string) =>
    request<HeAssistantRun>(
      `/ai/he-manager/sessions/${encodeURIComponent(sessionId)}/runs`,
      {
        method: 'POST',
        body: JSON.stringify({ input }),
      },
    ),
  aiHeRunStatus: (runId: string) =>
    request<HeAssistantRun>(`/ai/he-manager/runs/${encodeURIComponent(runId)}`),
  aiHeStopRun: (runId: string) =>
    request<HeAssistantRun>(`/ai/he-manager/runs/${encodeURIComponent(runId)}/stop`, {
      method: 'POST',
    }),
  aiHeApprovals: (tab: 'pending' | 'history' = 'pending') =>
    request<{ items: HeAssistantProposal[]; pending_count: number }>(
      `/ai/he-manager/approvals?tab=${tab}`,
    ),
  aiHeConfirmProposal: (id: string, payloadHash: string) =>
    request(`/ai/he-manager/proposals/${encodeURIComponent(id)}/confirm`, {
      method: 'POST',
      body: JSON.stringify({ payload_hash: payloadHash }),
    }),
  aiHeRejectProposal: (id: string) =>
    request(`/ai/he-manager/proposals/${encodeURIComponent(id)}/reject`, {
      method: 'POST',
    }),
  aiMfChat: (messages: MfAssistantMessage[]) =>
    request<MfAssistantChatResponse>('/ai/mangafinder/chat', {
      method: 'POST',
      body: JSON.stringify({ messages }),
    }),
  aiMfConfirmProposal: (id: string) =>
    request<{ message: string; target_type: string; target_id: number }>(
      `/ai/mangafinder/proposals/${encodeURIComponent(id)}/confirm`,
      { method: 'POST' },
    ),

  systemMetrics: () => request<SystemMetricsResponse>('/system/metrics'),
  servicesList: () => request<{ services: NavServiceItem[]; bookmarks: NavBookmarkItem[] }>('/services'),
  createService: (payload: Partial<NavServiceItem>) =>
    request<{ id: number; ok: boolean }>('/services', { method: 'POST', body: JSON.stringify(payload) }),
  updateService: (id: number, payload: Partial<NavServiceItem>) =>
    request<{ ok: boolean }>(`/services/${id}`, { method: 'PUT', body: JSON.stringify(payload) }),
  deleteService: (id: number) =>
    request<{ ok: boolean }>(`/services/${id}`, { method: 'DELETE' }),
  probeServices: () =>
    request<{ results: Record<string, { ok: boolean; status: number | null; latency_ms: number; error?: string }> }>('/services/probe', { method: 'POST' }),
  createBookmark: (payload: { name: string; group_name: string; abbr?: string; url: string; sort_order?: number }) =>
    request<{ id: number; ok: boolean }>('/bookmarks', { method: 'POST', body: JSON.stringify(payload) }),
  deleteBookmark: (id: number) =>
    request<{ ok: boolean }>(`/bookmarks/${id}`, { method: 'DELETE' }),

  stacksList: () =>
    request<{
      stacks_dir: string
      docker_writes_enabled: boolean
      stacks: StackSummaryItem[]
      unmanaged_containers: DockerContainerItem[]
    }>('/stacks'),
  stackDetail: (name: string) =>
    request<StackDetailResponse>(`/stacks/${encodeURIComponent(name)}`),
  createStack: (payload: { name: string; compose_filename?: string; compose_content: string; env_content?: string; deploy?: boolean }) =>
    request<{ ok: boolean; name: string; job_id: string | null }>('/stacks', { method: 'POST', body: JSON.stringify(payload) }),
  saveStack: (name: string, payload: { compose_content: string; env_content?: string; note?: string; deploy?: boolean }) =>
    request<{ saved: boolean; job_id: string | null }>(`/stacks/${encodeURIComponent(name)}`, {
      method: 'PUT',
      body: JSON.stringify(payload),
    }),
  stackRevisions: (name: string) =>
    request<{ revisions: StackRevisionItem[] }>(`/stacks/${encodeURIComponent(name)}/revisions`),
  rollbackStack: (name: string, revId: number) =>
    request<{ ok: boolean }>(`/stacks/${encodeURIComponent(name)}/rollback/${revId}`, { method: 'POST' }),
  stackAction: (name: string, action: 'up' | 'up_build' | 'down' | 'restart' | 'pull' | 'stop' | 'start') =>
    request<{ job_id: string }>(`/stacks/${encodeURIComponent(name)}/action`, {
      method: 'POST',
      body: JSON.stringify({ action }),
    }),
  stackJob: (jobId: string) => request<StackJob>(`/stacks/jobs/${encodeURIComponent(jobId)}`),
  stackLogs: (name: string, tail = 200, service?: string) => {
    const qs = new URLSearchParams({ tail: String(tail) })
    if (service) qs.set('service', service)
    return request<{ logs: string }>(`/stacks/${encodeURIComponent(name)}/logs?${qs.toString()}`)
  },
  deleteStack: (name: string, confirmName: string, removeFiles = false) =>
    request<{ ok: boolean }>(`/stacks/${encodeURIComponent(name)}`, {
      method: 'DELETE',
      body: JSON.stringify({ confirm_name: confirmName, remove_files: removeFiles }),
    }),
  containerAction: (id: string, action: 'start' | 'stop' | 'restart') =>
    request<{ ok: boolean }>(`/docker/containers/${encodeURIComponent(id)}/${action}`, { method: 'POST' }),
  containerLogs: (id: string, tail = 200) =>
    request<{ logs: string }>(`/docker/containers/${encodeURIComponent(id)}/logs?tail=${tail}`),
  dockerStats: () => request<{ stats: Record<string, DockerStatItem> }>('/docker/stats'),
}
