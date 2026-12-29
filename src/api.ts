import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type Category = 'login' | 'card' | 'identity' | 'note'
export type Entry = {
  id: string
  category: Category
  favorite: boolean
  title: string
  username: string
  password: string
  url: string
  notes: string
}
export type Mode = 'open' | 'create' | 'import'
export type BoxFolder = {
  folder?: string | null
  isDefault: boolean
  names: string[]
  error: string | null
}

export const api = {
  folder: (action: 'load' | 'choose' | 'reset' | 'relocate') =>
    invoke<BoxFolder | null>('box_folder', { action }),
  pick: () => invoke<boolean>('pick_import'),
  unlock: (mode: Mode, name: string, password: string) =>
    invoke<void>('unlock', { mode, name, password }),
  lock: () => invoke<void>('lock'),
  active: () => invoke<boolean>('touch'),
  listenLock: (fn: () => void) => listen('vault-locked', fn),
  list: () => invoke<Entry[]>('list_entries'),
  detail: (id: string) => invoke<Entry>('details', { id }),
  save: (entry: Entry) => invoke<string>('save_entry', { entry }),
  remove: (id: string) => invoke<void>('delete_entry', { id }),
  copy: (id: string, field: string) => invoke<void>('copy_field', { id, field }),
  generate: () => invoke<string>('generate_password'),
  export: () => invoke<boolean>('export_vault'),
}

export const failure = (error: unknown) =>
  typeof error === 'string' ? error : '작업을 완료하지 못했어요. 다시 시도해 주세요.'
