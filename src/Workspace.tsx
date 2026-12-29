import { useEffect, useMemo, useRef, useState, type FormEvent } from 'react'
import {
  ArrowLeft,
  Check,
  ChevronRight,
  Copy,
  CreditCard,
  Download,
  Eye,
  EyeOff,
  FileKey,
  FolderLock,
  FolderInput,
  IdCard,
  KeyRound,
  LayoutGrid,
  LockKeyhole,
  Menu,
  Pencil,
  Plus,
  RefreshCw,
  Search,
  Star,
  StickyNote,
  Trash2,
  X,
  type LucideIcon,
} from 'lucide-react'
import { api, failure, type Category, type Entry } from './api'
import { Brand, Password } from './Common'

const kinds = {
  login: {
    name: '로그인',
    icon: KeyRound,
    user: '아이디 또는 이메일',
    password: '비밀번호',
    url: '웹사이트',
  },
  card: {
    name: '카드',
    icon: CreditCard,
    user: '카드 번호',
    password: '보안 코드',
    url: '유효 기간',
  },
  identity: {
    name: '개인정보',
    icon: IdCard,
    user: '이름',
    password: '식별 번호',
    url: '발급 기관',
  },
  note: {
    name: '보안 메모',
    icon: StickyNote,
    user: '아이디',
    password: '비밀번호',
    url: '웹사이트',
  },
}
const categories = Object.keys(kinds) as Category[]
const groups = {
  all: { name: '전체 항목', icon: LayoutGrid },
  starred: { name: '즐겨찾기', icon: Star },
  ...kinds,
}
type Filter = keyof typeof groups
const filters = Object.keys(groups) as Filter[]
const empty: Entry = {
  id: '',
  title: '',
  category: 'login',
  favorite: false,
  username: '',
  url: '',
  password: '',
  notes: '',
}

function Tile({ kind, large = false }: { kind: Category; large?: boolean }) {
  const Icon = kinds[kind].icon
  return (
    <span className={'tile ' + kind + (large ? ' large' : '')}>
      <Icon />
    </span>
  )
}

function Btn({
  icon: Icon,
  label,
  click,
  active = false,
  danger = false,
  disabled = false,
}: {
  icon: LucideIcon
  label: string
  click: () => void
  active?: boolean
  danger?: boolean
  disabled?: boolean
}) {
  return (
    <button
      type="button"
      className={'icon' + (active ? ' active' : '') + (danger ? ' danger' : '')}
      disabled={disabled}
      onClick={click}
      title={label}
      aria-label={label}
    >
      <Icon fill={active ? 'currentColor' : 'none'} />
    </button>
  )
}

function Field({
  label,
  value,
  secret,
  copy,
}: {
  label: string
  value: string
  secret?: boolean
  copy: () => Promise<boolean>
}) {
  const [reveal, setReveal] = useState(false)
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    const hide = () => setReveal(false)
    window.addEventListener('blur', hide)
    return () => window.removeEventListener('blur', hide)
  }, [])
  useEffect(() => {
    if (!copied) return
    const timer = window.setTimeout(() => setCopied(false), 1500)
    return () => clearTimeout(timer)
  }, [copied])
  if (!value) return null
  return (
    <div className="field">
      <div>
        <span>{label}</span>
        <p className={secret ? 'mono' : ''}>{secret && !reveal ? '••••••••••••' : value}</p>
      </div>
      {secret && (
        <Btn
          icon={reveal ? EyeOff : Eye}
          label={label + (reveal ? ' 숨기기' : ' 표시')}
          click={() => setReveal(!reveal)}
        />
      )}
      <Btn
        icon={copied ? Check : Copy}
        label={label + ' 복사'}
        click={async () => setCopied(await copy())}
      />
    </div>
  )
}

function Detail({
  entry: e,
  back,
  change,
  edit,
  remove,
  copy,
}: {
  entry: Entry
  back: () => void
  change: (entry: Entry) => void
  edit: () => void
  remove: () => void
  copy: (key: string) => Promise<boolean>
}) {
  const kind = kinds[e.category]
  return (
    <section className="detail">
      <div className="detail-actions">
        <button className="mobile link" onClick={back}>
          <ArrowLeft /> 목록
        </button>
        <div className="grow" />
        <Btn
          icon={Star}
          label={e.favorite ? '즐겨찾기 해제' : '즐겨찾기 추가'}
          active={e.favorite}
          click={() => change({ ...e, favorite: !e.favorite })}
        />
        <Btn icon={Pencil} label="수정" click={edit} />
        <Btn icon={Trash2} label="삭제" danger click={remove} />
      </div>
      <div className="detail-head">
        <Tile large kind={e.category} />
        <div>
          <span>{kind.name}</span>
          <h2>{e.title || '제목 없음'}</h2>
        </div>
      </div>
      <div className="fields">
        <Field
          label={kind.user}
          secret={e.category === 'card'}
          value={e.username}
          copy={() => copy('username')}
        />
        <Field label={kind.password} secret value={e.password} copy={() => copy('password')} />
        <Field label={kind.url} value={e.url} copy={() => copy('url')} />
        <Field label="메모" value={e.notes} copy={() => copy('notes')} />
      </div>
    </section>
  )
}

function Editor({
  item,
  save,
  close,
  saving,
  error,
}: {
  item: Entry
  save: (e: Entry) => void
  close: () => void
  saving: boolean
  error: string
}) {
  const [e, update] = useState(item)
  const kind = kinds[e.category]
  const [generated, setGenerated] = useState('')
  const fields = e.category !== 'note' || !!(e.username || e.password || e.url)
  async function generate() {
    const password = await api.generate()
    update((prev) => ({ ...prev, password }))
    setGenerated(password)
  }
  function submit(event: FormEvent) {
    event.preventDefault()
    if (!saving && e.title.trim()) save({ ...e, title: e.title.trim() })
  }
  return (
    <form
      onSubmit={submit}
      className="editor"
      autoComplete="off"
      autoCorrect="off"
      spellCheck={false}
      autoCapitalize="none"
    >
      <header>
        <h2>{item.id ? '항목 수정' : '새 항목'}</h2>
        <Btn icon={X} label="편집 닫기" click={close} disabled={saving} />
      </header>
      <fieldset disabled={saving}>
        <div className="choices">
          {categories.map((c) => (
            <button
              type="button"
              key={c}
              onClick={() => update({ ...e, category: c })}
              aria-pressed={c === e.category}
            >
              {kinds[c].name}
            </button>
          ))}
        </div>
        <label htmlFor="title">제목</label>
        <input
          id="title"
          placeholder="항목 이름"
          autoFocus
          value={e.title}
          onChange={(ev) => update({ ...e, title: ev.target.value })}
          required
        />
        {fields && (
          <>
            <label htmlFor="user">{kind.user}</label>
            <input
              id="user"
              value={e.username}
              onChange={(ev) => update({ ...e, username: ev.target.value })}
            />
            <div className="pair">
              <label htmlFor="secret">{kind.password}</label>
              {e.category === 'login' && (
                <button type="button" className="link generate" onClick={generate}>
                  <RefreshCw />
                  {generated && e.password === generated
                    ? '24자리 생성됨 · 다시 생성'
                    : '자동 생성'}
                </button>
              )}
            </div>
            <Password
              label={kind.password}
              id="secret"
              value={e.password}
              set={(password) => update({ ...e, password })}
            />
            <label htmlFor="url">{kind.url}</label>
            <input
              id="url"
              value={e.url}
              onChange={(ev) => update({ ...e, url: ev.target.value })}
            />
          </>
        )}
        <label htmlFor="notes">메모</label>
        <textarea
          id="notes"
          rows={fields ? 3 : 9}
          value={e.notes}
          placeholder="필요한 내용을 적어 두세요."
          onChange={(ev) => update({ ...e, notes: ev.target.value })}
        />
      </fieldset>
      {error && <p role="alert">{error}</p>}
      <footer>
        <button type="button" className="secondary" onClick={close} disabled={saving}>
          취소
        </button>
        <button type="submit" className="primary" disabled={saving || !e.title.trim()}>
          {saving ? '저장 중…' : '저장'}
        </button>
      </footer>
    </form>
  )
}

function Workspace({
  name,
  folder,
  moved,
  locked,
}: {
  name: string
  folder?: string
  moved: (folder: string) => void
  locked: () => void
}) {
  const [entries, setEntries] = useState<Entry[]>([])
  const [filter, setFilter] = useState<Filter>('all')
  const [query, setQuery] = useState('')
  const [id, select] = useState('')
  const [item, setItem] = useState<Entry>()
  const [draft, setDraft] = useState<Entry>()
  const [deleting, confirmDelete] = useState(false)
  const [moving, confirmMove] = useState(false)
  const [busy, setBusy] = useState(false)
  const [pane, setPane] = useState<'list' | 'detail' | 'nav'>('list')
  const [notice, notify] = useState('')
  const [error, fail] = useState('')
  const [ready, setReady] = useState(false)
  const search = useRef<HTMLInputElement>(null)
  const exporting = useRef(false)

  const rows = useMemo(() => {
    const q = query.trim().toLocaleLowerCase()
    return entries.filter(
      (e) =>
        (filter === 'all' || (filter === 'starred' ? e.favorite : e.category === filter)) &&
        (!q || [e.title, e.username, e.url].some((v) => v.toLocaleLowerCase().includes(q))),
    )
  }, [entries, filter, query])
  const selected = rows.find((e) => e.id === id) || rows[0]
  const [wide, setWide] = useState(window.innerWidth > 760)
  useEffect(() => {
    const resize = () => setWide(window.innerWidth > 760)
    window.addEventListener('resize', resize)
    return () => window.removeEventListener('resize', resize)
  }, [])
  const view = selected && (pane === 'detail' || wide) ? selected.id : ''

  async function refresh() {
    const items = await api.list()
    setEntries(items.sort((a, b) => a.title.localeCompare(b.title, 'ko')))
    setReady(true)
  }
  async function lock() {
    await api.lock()
    locked()
  }
  function create() {
    fail('')
    setDraft({
      ...empty,
      category: filter === 'all' || filter === 'starred' ? 'login' : filter,
      favorite: filter === 'starred',
    })
  }
  function closeEditor() {
    setDraft(undefined)
    fail('')
  }

  useEffect(() => {
    refresh().catch((e) => fail(failure(e)))
    let last = 0
    const activity = () => {
      if (Date.now() - last < 5000) return
      last = Date.now()
      api
        .active()
        .then((active) => {
          if (!active) locked()
        })
        .catch(locked)
    }
    const hidden = () => {
      if (document.hidden && !exporting.current && /Android|iPhone|iPad/i.test(navigator.userAgent))
        void lock()
      else if (!document.hidden) activity()
    }
    document.addEventListener('visibilitychange', hidden)
    hidden()
    const events = ['pointerdown', 'pointermove', 'keydown', 'wheel', 'touchstart']
    events.forEach((ev) => window.addEventListener(ev, activity, { passive: true }))
    return () => {
      document.removeEventListener('visibilitychange', hidden)
      events.forEach((ev) => window.removeEventListener(ev, activity))
    }
  }, [])
  useEffect(() => {
    let current = true
    setItem(undefined)
    if (view)
      api
        .detail(view)
        .then((e) => {
          if (current) setItem(e)
        })
        .catch((err) => {
          if (current) fail(failure(err))
        })
    return () => {
      current = false
    }
  }, [view, entries])
  useEffect(() => {
    if (!notice) return
    const timer = setTimeout(() => notify(''), 2800)
    return () => clearTimeout(timer)
  }, [notice])
  useEffect(() => {
    function key(event: KeyboardEvent) {
      if (event.ctrlKey || event.metaKey) {
        if (event.key.toLowerCase() === 'l') {
          event.preventDefault()
          void lock()
        } else if (!draft && !deleting && !moving && event.key.toLowerCase() === 'f') {
          event.preventDefault()
          search.current?.focus()
        } else if (!draft && !deleting && !moving && event.key.toLowerCase() === 'n') {
          event.preventDefault()
          create()
        }
      }
      if (event.key === 'Escape' && !busy) {
        if (moving) confirmMove(false)
        else if (deleting) confirmDelete(false)
        else if (draft) closeEditor()
        else if (pane !== 'list') setPane('list')
        else setQuery('')
      }
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  })

  async function save(entry: Entry) {
    if (busy) return
    setBusy(true)
    fail('')
    try {
      const saved = await api.save(entry)
      await refresh()
      if (draft) {
        if (filter !== 'all' && filter !== 'starred' && entry.category !== filter)
          setFilter(entry.category)
        setQuery('')
        setPane('detail')
      } else if (filter === 'starred' && !entry.favorite) setPane('list')
      select(saved)
      setDraft(undefined)
      if (draft) notify('깜빡함에 저장했어요.')
    } catch (e) {
      fail(failure(e))
    } finally {
      setBusy(false)
    }
  }
  async function remove() {
    if (!item || busy) return
    setBusy(true)
    try {
      await api.remove(item.id)
      await refresh()
      setPane('list')
      select('')
      notify('휴지통으로 이동했어요.')
    } catch (e) {
      fail(failure(e))
    } finally {
      confirmDelete(false)
      setBusy(false)
    }
  }
  async function relocate() {
    if (busy) return
    setBusy(true)
    fail('')
    try {
      const result = await api.folder('relocate')
      if (result?.folder) {
        moved(result.folder)
        notify('이제 새 폴더에 저장해요. 원본은 그대로 남겨 뒀어요.')
      }
    } catch (e) {
      fail(failure(e))
    } finally {
      confirmMove(false)
      setBusy(false)
    }
  }
  async function backup() {
    if (exporting.current) return
    exporting.current = true
    setPane('list')
    try {
      if (await api.export()) notify('암호화한 KDBX 사본을 저장했어요.')
    } catch (e) {
      fail(failure(e))
    } finally {
      exporting.current = false
    }
  }
  async function copy(key: string) {
    if (!item) return false
    try {
      await api.copy(item.id, key)
      notify('복사했어요. 20초 후 삭제를 시도해요.')
      return true
    } catch (e) {
      fail(failure(e))
      return false
    }
  }
  const total = (f: Filter) =>
    entries.filter((e) => f === 'all' || e.category === f || (f === 'starred' && e.favorite)).length
  return (
    <main className={'workspace show-' + pane}>
      <div className="panes" inert={Boolean(draft || deleting || moving)}>
        <aside>
          <div className="aside-brand">
            <Brand />
            <button className="mobile icon" onClick={() => setPane('list')} title="메뉴 닫기">
              <X />
            </button>
          </div>
          <div className="vault-name" title={folder ? name + '\n' + folder : name}>
            <FolderLock />
            <div className="grow">
              <span>{name}</span>
              {folder && (
                <span className="current-folder" dir="ltr">
                  {folder}
                </span>
              )}
            </div>
          </div>
          <nav>
            {filters.map((f) => {
              const Icon = groups[f].icon
              return (
                <button
                  key={f}
                  aria-pressed={filter === f}
                  onClick={() => {
                    setFilter(f)
                    setQuery('')
                    select('')
                    setPane('list')
                  }}
                >
                  <Icon />
                  <span>{groups[f].name}</span>
                  <small>{total(f)}</small>
                </button>
              )
            })}
          </nav>
          <div className="nav-foot">
            {folder && (
              <button onClick={() => confirmMove(true)} disabled={busy}>
                <FolderInput />
                저장 위치 이전
              </button>
            )}
            <button onClick={backup}>
              <Download />
              깜빡함 내보내기
            </button>
            <button className="lock" onClick={lock}>
              <LockKeyhole />
              잠그기 <kbd>Ctrl L</kbd>
            </button>
          </div>
        </aside>
        <section className="list">
          <header>
            <button className="mobile icon" title="메뉴" onClick={() => setPane('nav')}>
              <Menu />
            </button>
            <h2>{groups[filter].name}</h2>
            <button className="mobile icon" title="깜빡함 잠그기" onClick={lock}>
              <LockKeyhole />
            </button>
            <button className="primary add" onClick={create}>
              <Plus />
              추가
            </button>
          </header>
          <div className="search">
            <Search />
            <input
              ref={search}
              value={query}
              placeholder="제목, 아이디, 웹사이트 검색"
              aria-label="깜빡함 안에서 검색"
              spellCheck={false}
              autoComplete="off"
              onChange={(e) => {
                setQuery(e.target.value)
                select('')
              }}
            />
            {query && <Btn icon={X} label="검색어 지우기" click={() => setQuery('')} />}
          </div>
          <div className="rows">
            {rows.map((e) => (
              <button
                key={e.id}
                className="row"
                aria-pressed={selected?.id === e.id}
                onClick={() => {
                  select(e.id)
                  setPane('detail')
                  fail('')
                }}
              >
                <Tile kind={e.category} />
                <div className="grow">
                  <b>{e.title || '제목 없음'}</b>
                  <span>{e.username || kinds[e.category].name}</span>
                </div>
                {e.favorite && <Star size={16} fill="currentColor" className="active" />}
                <ChevronRight className="mobile" />
              </button>
            ))}
            {ready && !rows.length && (
              <div className="zero">
                <FileKey />
                <b>
                  {query
                    ? '일치하는 항목이 없어요'
                    : filter === 'starred'
                      ? '즐겨찾기가 비어 있어요'
                      : '아직 저장한 항목이 없어요'}
                </b>
                <p>
                  {query
                    ? '검색어를 바꿔 보세요.'
                    : filter === 'starred'
                      ? '항목의 별을 눌러 추가하세요.'
                      : '자주 쓰는 정보를 추가해 보세요.'}
                </p>
                {!query && filter !== 'starred' && (
                  <button className="mobile secondary" onClick={create}>
                    항목 추가
                  </button>
                )}
              </div>
            )}
          </div>
        </section>
        <div className="right">
          {item && item.id === view ? (
            <Detail
              key={item.id}
              entry={item}
              change={save}
              back={() => setPane('list')}
              edit={() => {
                fail('')
                setDraft(item)
              }}
              remove={() => confirmDelete(true)}
              copy={copy}
            />
          ) : (
            <div className="blank">
              <div className="blank-art">
                <FolderLock />
              </div>
              <h2>
                {query
                  ? '검색 결과가 없어요'
                  : filter === 'starred'
                    ? '즐겨찾기'
                    : entries.length
                      ? '새 항목을 추가해 보세요'
                      : '첫 항목을 추가해 보세요'}
              </h2>
              <p>
                {query
                  ? '다른 단어로 검색해 보세요.'
                  : filter === 'starred'
                    ? '별을 표시한 항목을 모아볼 수 있어요.'
                    : '로그인 정보, 카드, 개인정보, 메모를 보관할 수 있어요.'}
              </p>
              {!query && filter !== 'starred' && (
                <button className="primary" onClick={create}>
                  <Plus />
                  항목 추가
                </button>
              )}
            </div>
          )}
        </div>
      </div>
      {draft && (
        <div className="shade" role="dialog" aria-modal="true" aria-label="항목 편집">
          <Editor item={draft} save={save} close={closeEditor} saving={busy} error={error} />
        </div>
      )}
      {moving && (
        <div className="shade" role="dialog" aria-modal="true" aria-labelledby="move-title">
          <div className="confirm move">
            <h2 id="move-title">저장 위치 이전</h2>
            <p>
              ‘{name}’의 암호화된 사본을 새 폴더에 만들고, 앞으로는 그곳에만 저장해요. 원본은 그대로
              남고 두 파일은 동기화되지 않아요.
            </p>
            <strong>현재 저장 위치</strong>
            <p className="folder-path" dir="ltr">
              {folder}
            </p>
            <footer>
              <button
                className="secondary"
                autoFocus
                disabled={busy}
                onClick={() => confirmMove(false)}
              >
                취소
              </button>
              <button className="primary" onClick={relocate} disabled={busy}>
                {busy ? '처리 중…' : '새 폴더 선택'}
              </button>
            </footer>
          </div>
        </div>
      )}
      {deleting && (
        <div className="shade" role="alertdialog" aria-modal="true">
          <div className="confirm">
            <h2>항목을 삭제할까요?</h2>
            <p>깜빡함 안의 휴지통으로 이동합니다. 복원은 KeePassXC에서 할 수 있어요.</p>
            <footer>
              <button className="secondary" autoFocus onClick={() => confirmDelete(false)}>
                취소
              </button>
              <button className="primary red" onClick={remove} disabled={busy}>
                삭제
              </button>
            </footer>
          </div>
        </div>
      )}
      {error && !draft && (
        <button className="toast error" role="alert" onClick={() => fail('')}>
          {error}
          <X />
        </button>
      )}
      {notice && !error && (
        <div className="toast" role="status">
          {notice}
        </div>
      )}
    </main>
  )
}
export default Workspace
