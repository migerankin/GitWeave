import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import type { Commit } from '@/types/git'
import { useRepoStore } from './repo'

export type ThemeMode = 'light' | 'dark'
export type SelectionKind = 'none' | 'commit' | 'branch' | 'tag' | 'edge' | 'multi'

export const useViewStore = defineStore('view', () => {
  const repo = useRepoStore()

  const theme = ref<ThemeMode>('light')
  const searchQuery = ref('')
  const zoom = ref(1)
  const emptySelection: {
    kind: SelectionKind
    hash: string | null
    branch: string | null
    tag: string | null
    edgeId: string | null
    hashes: string[]
  } = {
    kind: 'none',
    hash: null,
    branch: null,
    tag: null,
    edgeId: null,
    hashes: []
  }
  const selectionState = ref({ ...emptySelection })
  const showPreview = ref(false)
  const showOperationLog = ref(false)
  const pendingCount = ref(0)

  const branchDialog = ref<{
    open: boolean
    mode: 'create' | 'rename'
    hash: string | null
    currentName: string
    name: string
  }>({ open: false, mode: 'create', hash: null, currentName: '', name: '' })

  const tagDialog = ref<{
    open: boolean
    hash: string | null
    name: string
    annotated: boolean
    message: string
  }>({ open: false, hash: null, name: '', annotated: false, message: '' })

  function openCreateBranch(hash: string) {
    branchDialog.value = { open: true, mode: 'create', hash, currentName: '', name: '' }
  }

  function openRenameBranch(name: string) {
    branchDialog.value = { open: true, mode: 'rename', hash: null, currentName: name, name }
  }

  function openCreateTag(hash: string) {
    tagDialog.value = { open: true, hash, name: '', annotated: false, message: '' }
  }

  const selectedHashes = computed(() => selectionState.value.hashes)
  const primaryHash = computed(() => selectionState.value.hash)
  const selectedBranch = computed(() => selectionState.value.branch)
  const selectedTag = computed(() => selectionState.value.tag)
  const selectedEdgeId = computed(() => selectionState.value.edgeId)
  const selectedCommit = computed<Commit | null>(() => repo.commitOf(selectionState.value.hash))

  /** 选中提交按时间从旧到新排序，用于批量操作 */
  const selectedCommits = computed<Commit[]>(() => {
    const list = selectionState.value.hashes
      .map((h) => repo.commitOf(h))
      .filter((c): c is Commit => c !== null)
    return [...list].sort((a, b) => a.timestamp - b.timestamp)
  })

  const multiSelected = computed(() => selectionState.value.hashes.length > 1)

  function clearSelection() {
    selectionState.value = { kind: 'none', hash: null, branch: null, tag: null, edgeId: null, hashes: [] }
  }

  function selectCommit(hash: string, additive = false) {
    const current = selectionState.value
    if (additive && current.hashes.length > 0) {
      const hashes = current.hashes.includes(hash)
        ? current.hashes.filter((h) => h !== hash)
        : [...current.hashes, hash]
      selectionState.value = {
        kind: hashes.length > 1 ? 'multi' : 'commit',
        hash: hashes.includes(hash) ? hash : hashes[hashes.length - 1] ?? null,
        branch: null,
        tag: null,
        edgeId: null,
        hashes
      }
      return
    }
    selectionState.value = { kind: 'commit', hash, branch: null, tag: null, edgeId: null, hashes: [hash] }
  }

  function selectBranch(name: string) {
    selectionState.value = {
      kind: 'branch',
      hash: repo.branchOf(name)?.commitHash ?? null,
      branch: name,
      tag: null,
      edgeId: null,
      hashes: []
    }
  }

  function selectTag(name: string) {
    const tag = repo.tagMap.get(name)
    selectionState.value = {
      kind: 'tag',
      hash: tag?.commitHash ?? null,
      branch: null,
      tag: name,
      edgeId: null,
      hashes: []
    }
  }

  function selectEdge(edgeId: string) {
    selectionState.value = { kind: 'edge', hash: null, branch: null, tag: null, edgeId, hashes: [] }
  }

  function toggleTheme() {
    theme.value = theme.value === 'light' ? 'dark' : 'light'
  }

  const matchesSearch = computed(() => {
    const q = searchQuery.value.trim().toLowerCase()
    if (!q) return new Set<string>()
    const set = new Set<string>()
    repo.commits.forEach((c) => {
      if (
        c.hash.toLowerCase().includes(q) ||
        c.shortHash.toLowerCase().includes(q) ||
        c.message.toLowerCase().includes(q) ||
        c.author.toLowerCase().includes(q)
      ) {
        set.add(c.hash)
      }
    })
    return set
  })

  return {
    theme,
    searchQuery,
    zoom,
    selectionState,
    showPreview,
    showOperationLog,
    pendingCount,
    branchDialog,
    tagDialog,
    openCreateBranch,
    openRenameBranch,
    openCreateTag,
    selectedHashes,
    primaryHash,
    selectedBranch,
    selectedTag,
    selectedEdgeId,
    selectedCommit,
    selectedCommits,
    multiSelected,
    matchesSearch,
    clearSelection,
    selectCommit,
    selectBranch,
    selectTag,
    selectEdge,
    toggleTheme
  }
})
