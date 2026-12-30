import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react'
import { createRoot } from 'react-dom/client'
import {
  AlertCircle,
  ArrowLeft,
  ArrowRight,
  ChevronDown,
  Folder,
  FolderOpen,
  LockKeyhole,
  Plus,
  ShieldCheck,
} from 'lucide-react'
import { api, failure, type BoxFolder, type Mode } from './api'
import Workspace from './Workspace'
import { Brand, Password } from './Common'
import boxArt from './box.png'
import '@fontsource-variable/noto-sans-kr'
import './style.css'

function Gate({
  previous,
  opened,
}: {
  previous: string
  opened: (name: string, folder?: string) => void
}) {
  const [location, setLocation] = useState<BoxFolder>()
  const items = location?.names ?? []
  const [name, setName] = useState('')
  const [mode, setMode] = useState<Mode>('create')
  const [password, setPassword] = useState('')
  const [confirmation, confirm] = useState('')
  const [busy, setBusy] = useState(true)
  const [error, fail] = useState('')
  const create = mode === 'create'
  const importing = mode === 'import'
  const unavailable = !location || !!location.error
  const hasBoxes = items.length > 0

  function change(next: Mode, existing = items) {
    setMode(next)
    fail('')
    setPassword('')
    confirm('')
    setName(
      next === 'open'
        ? existing.includes(previous)
          ? previous
          : existing[0]
        : next === 'import'
          ? '가져온 깜빡함'
          : existing.length > 0
            ? ''
            : '내 깜빡함',
    )
  }

  async function selectFolder(action: 'load' | 'choose' | 'reset') {
    setBusy(true)
    fail('')
    try {
      if (action === 'load') await api.lock()
      const result = await api.folder(action)
      if (!result) return
      setLocation(result)
      // A folder chosen during creation or import is the destination. Keep
      // the entered name and password, even if it already has other files.
      const untouched = create && !hasBoxes && name === '내 깜빡함' && !password && !confirmation
      if (action === 'load' || mode === 'open' || unavailable || untouched)
        change(result.names.length ? 'open' : 'create', result.names)
    } catch (e) {
      fail(failure(e))
    } finally {
      setBusy(false)
    }
  }

  useEffect(() => {
    void selectFolder('load')
  }, [])

  async function pick() {
    setBusy(true)
    try {
      if (await api.pick()) change('import')
    } catch (e) {
      fail(failure(e))
    } finally {
      setBusy(false)
    }
  }

  async function submit(e: FormEvent) {
    e.preventDefault()
    if (busy || unavailable) return
    const title = name.trim()
    if (!title) return fail('깜빡함 이름을 입력해 주세요.')
    if (mode !== 'open' && items.includes(title))
      return fail('같은 이름의 깜빡함이 있어요. 다른 이름을 입력해 주세요.')
    if (create && [...password].length < 4)
      return fail('마스터 비밀번호를 4자 이상 입력해 주세요.')
    if (create && !password.trim())
      return fail('마스터 비밀번호는 공백만으로 설정할 수 없어요.')
    if (!password) return fail('마스터 비밀번호를 입력해 주세요.')
    if (create && password !== confirmation) return fail('두 비밀번호가 일치하지 않아요.')
    fail('')
    setBusy(true)
    try {
      await api.unlock(mode, title, password)
      opened(title, location.folder ?? undefined)
    } catch (err) {
      fail(failure(err))
      if (!create) setPassword('')
    } finally {
      setBusy(false)
    }
  }

  return (
    <main className="gate">
      <section className="intro">
        <Brand />
        <div className="art">
          <img src={boxArt} alt="" />
        </div>
        <div className="intro-caption">
          <ShieldCheck size={18} />
          민감한 정보를 암호화해 안전하게 보관해요
        </div>
      </section>
      <section className="gate-body">
        <form onSubmit={submit} autoComplete="off" className="gate-form">
          {(importing || (create && hasBoxes)) && (
            <button
              disabled={busy}
              className="link back"
              type="button"
              onClick={() => change(hasBoxes ? 'open' : 'create')}
            >
              <ArrowLeft /> {hasBoxes ? '기존 깜빡함 열기' : '돌아가기'}
            </button>
          )}
          <h1>
            {unavailable
              ? '저장 위치 확인하기'
              : create
                ? '깜빡함 이름 정하기'
                : importing
                  ? '깜빡함 가져오기'
                  : '깜빡함 열기'}
          </h1>
          <p className="intro-copy">
            {unavailable
              ? busy
                ? '저장 위치를 확인하고 있어요.'
                : '폴더를 다시 연결하거나 다른 위치를 선택해 주세요.'
              : create
                ? '깜빡하기 쉬운 비밀번호와 카드 정보를 나만의 함에 담아 두세요.'
                : importing
                  ? 'KDBX 4 파일을 복사합니다. 이후 변경은 사본에만 저장돼요.'
                  : '열고 싶은 깜빡함을 선택하고 마스터 비밀번호를 입력하세요.'}
          </p>
          {!unavailable && (
            <fieldset disabled={busy} key={mode}>
              <label htmlFor="name">{mode === 'open' ? '내 깜빡함' : '깜빡함 이름'}</label>
              {mode === 'open' ? (
                <div className="select">
                  <select
                    id="name"
                    value={name}
                    onChange={(e) => {
                      setName(e.target.value)
                      setPassword('')
                      fail('')
                    }}
                  >
                    {items.map((i) => (
                      <option key={i}>{i}</option>
                    ))}
                  </select>
                  <ChevronDown />
                </div>
              ) : (
                <input
                  id="name"
                  value={name}
                  placeholder="예: 개인용, 업무용"
                  maxLength={48}
                  onChange={(e) => setName(e.target.value)}
                />
              )}
            </fieldset>
          )}
          {location?.folder !== undefined && (
            <div className="location" role="group" aria-label="저장 위치">
              <div className="pair">
                <span>저장 위치</span>
                <div>
                  {!location.isDefault && (
                    <button
                      type="button"
                      className="link"
                      disabled={busy}
                      onClick={() => selectFolder('reset')}
                    >
                      기본값
                    </button>
                  )}
                  <button
                    type="button"
                    className="link"
                    disabled={busy}
                    onClick={() => selectFolder('choose')}
                  >
                    변경
                  </button>
                </div>
              </div>
              <div className="folder-path" dir="ltr">
                <Folder size={16} />
                <span>{location.folder || '폴더를 선택해 주세요.'}</span>
              </div>
            </div>
          )}
          {unavailable && !busy && (
            <button type="button" className="link" onClick={() => selectFolder('load')}>
              다시 확인
            </button>
          )}
          {unavailable && !busy && <p role="alert">{error || location?.error}</p>}
          {!unavailable && (
            <fieldset disabled={busy} key={'password-' + mode}>
              <label htmlFor="master" className="pair">
                마스터 비밀번호
                {create && <span id="master-min">최소 4자</span>}
              </label>
              <Password
                value={password}
                set={setPassword}
                label="마스터 비밀번호"
                id="master"
                describedBy={create ? 'master-min master-hint' : undefined}
                placeholder="비밀번호 입력"
              />
              {create && (
                <>
                  <p id="master-hint">8자 이상, 대문자·소문자·특수문자 조합 권장</p>
                  <label htmlFor="confirm">비밀번호 확인</label>
                  <Password
                    id="confirm"
                    label="비밀번호 확인"
                    value={confirmation}
                    set={confirm}
                    placeholder="다시 한 번 입력"
                  />
                </>
              )}
              {create && (
                <div className="help">
                  <AlertCircle />
                  마스터 비밀번호를 잊으면 깜빡함을 열 수 없어요.
                </div>
              )}
              {error && <p role="alert">{error}</p>}
              <button type="submit" className="primary cta">
                {busy
                  ? '처리 중…'
                  : create
                    ? '깜빡함 만들기'
                    : importing
                      ? '사본 가져오기'
                      : '깜빡함 열기'}
                {mode === 'open' ? <LockKeyhole /> : <ArrowRight />}
              </button>
              {!importing && (
                <div className="other">
                  <button type="button" className="link" onClick={pick}>
                    <FolderOpen /> KDBX 파일 가져오기
                  </button>
                  {mode === 'open' && (
                    <button className="link" type="button" onClick={() => change('create')}>
                      <Plus /> 새 깜빡함
                    </button>
                  )}
                </div>
              )}
            </fieldset>
          )}
        </form>
      </section>
    </main>
  )
}

function App() {
  const [name, setName] = useState('')
  const [folder, setFolder] = useState<string>()
  const previous = useRef('')
  const locked = useCallback(() => setName(''), [])
  useEffect(() => {
    const listener = api.listenLock(locked)
    return () => {
      void listener.then((stop) => stop())
    }
  }, [locked])
  return name ? (
    <Workspace name={name} folder={folder} moved={setFolder} locked={locked} />
  ) : (
    <Gate
      previous={previous.current}
      opened={(v, path) => {
        previous.current = v
        setFolder(path)
        setName(v)
      }}
    />
  )
}

createRoot(document.getElementById('root')!).render(<App />)
