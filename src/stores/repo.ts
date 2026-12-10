import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import type { Branch, Commit, CommitDetail, Graph, RepoInfo, Tag } from '@/types/git'
import { IS_TAURI, commitDetail, loadGraph, openRepository } from '@/api/bridge'

export const useRepoStore = defineStore('repo', () => {
  const repo = ref<RepoInfo | null>(null)
  const graph = ref<Graph | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)
  const detail = ref<CommitDetail | null>(null)
  const detailLoading = ref(false)

  const commits = computed<Commit[]>(() => graph.value?.commits ?? [])
  const branches = computed<Branch[]>(() => graph.value?.branches ?? [])
  const localBranches = computed(() => branches.value.filter((b) => !b.isRemote))
  const remoteBranches = computed(() => branches.value.filter((b) => b.isRemote))
  const tags = computed<Tag[]>(() => graph.value?.tags ?? [])
  const status = computed(() => graph.value?.repositoryStatus ?? null)
  const head = computed(() => graph.value?.head ?? null)
  const currentBranch = computed(() => graph.value?.currentBranch ?? null)
  const isDetached = computed(() => head.value?.mode === 'detached')

  const commitMap = computed(() => {
    const map = new Map<string, Commit>()
    commits.value.forEach((c) => map.set(c.hash, c))
    return map
  })

  const branchMap = computed(() => {
    const map = new Map<string, Branch>()
    branches.value.forEach((b) => map.set(b.name, b))
    return map
  })

  const tagMap = computed(() => {
    const map = new Map<string, Tag>()
    tags.value.forEach((t) => map.set(t.name, t))
    return map
  })

  const canRewriteHistory = computed(() => {
    if (!status.value) return false
    return !status.value.isDirty && !status.value.inProgress
  })

  function reset() {
    repo.value = null
    graph.value = null
    detail.value = null
    error.value = null
  }

  async function openRepo(path: string) {
    loading.value = true
    error.value = null
    try {
      const info = await openRepository(path)
      const g = await loadGraph(info.path)
      repo.value = info
      graph.value = g
      detail.value = null
      return true
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      graph.value = null
      repo.value = null
      return false
    } finally {
      loading.value = false
    }
  }

  async function refresh(silent = false) {
    if (!repo.value) return
    if (!silent) loading.value = true
    try {
      graph.value = await loadGraph(repo.value.path)
      error.value = null
      if (detail.value) {
        const stillThere = graph.value.commits.some((c) => c.hash === detail.value?.hash)
        if (stillThere) {
          detail.value = await commitDetail(repo.value.path, detail.value.hash)
        } else {
          detail.value = null
        }
      }
      return true
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      return false
    } finally {
      loading.value = false
    }
  }

  async function loadDetail(hash: string) {
    if (!repo.value) return
    detailLoading.value = true
    try {
      detail.value = await commitDetail(repo.value.path, hash)
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      detail.value = null
    } finally {
      detailLoading.value = false
    }
  }

  function commitOf(hash: string | null | undefined): Commit | null {
    if (!hash) return null
    return commitMap.value.get(hash) ?? null
  }

  function branchOf(name: string | null | undefined): Branch | null {
    if (!name) return null
    return branchMap.value.get(name) ?? null
  }

  return {
    repo,
    graph,
    loading,
    error,
    detail,
    detailLoading,
    commits,
    branches,
    localBranches,
    remoteBranches,
    tags,
    status,
    head,
    currentBranch,
    isDetached,
    commitMap,
    branchMap,
    tagMap,
    canRewriteHistory,
    isBrowserPreview: !IS_TAURI,
    reset,
    openRepo,
    refresh,
    loadDetail,
    commitOf,
    branchOf
  }
})
