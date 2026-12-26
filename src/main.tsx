import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react'
import { createRoot } from 'react-dom/client'
import {
  AlertCircle,
  ArrowLeft,
  ArrowRight,
  ChevronDown,
  FolderOpen,
  HardDrive,
  LockKeyhole,
  Plus,
} from 'lucide-react'
import { api, failure, type Mode } from './api'
import Workspace from './Workspace'
import { Brand, Password } from './Common'
import vaultArt from './vault.png'
import '@fontsource-variable/noto-sans-kr'
import './style.css'

function Gate({ previous, opened }: { previous: string; opened: (name: string) => void }) {
  const [items, setItems] = useState<string[]>()
  const [name, setName] = useState('')
  const [mode, setMode] = useState<Mode>('create')
  const [password, setPassword] = useState('')
  const [confirmation, confirm] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, fail] = useState('')
  const create = mode === 'create'
  const importing = mode === 'import'

  function change(next: Mode, existing = items || []) {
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
          ? '가져온 금고'
          : existing.length > 0
            ? ''
            : '개인 금고',
    )
  }

  useEffect(() => {
    api
      .lock()
      .then(() => api.vaults())
      .then((names) => {
        setItems(names)
        change(names.length ? 'open' : 'create', names)
      })
      .catch((e) => fail(failure(e)))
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
    if (busy) return
    const title = name.trim()
    if (!title) return fail('금고 이름을 입력해 주세요.')
    if (mode !== 'open' && items?.includes(title))
      return fail('같은 이름의 금고가 있어요. 다른 이름을 입력해 주세요.')
    if (create && ([...password].length < 12 || !password.trim()))
      return fail('마스터 비밀번호를 12자 이상 입력해 주세요.')
    if (!password) return fail('마스터 비밀번호를 입력해 주세요.')
    if (create && password !== confirmation) return fail('두 비밀번호가 일치하지 않아요.')
    fail('')
    setBusy(true)
    try {
      await api.unlock(mode, title, password)
      opened(title)
    } catch (err) {
      fail(failure(err))
      if (!create) setPassword('')
    } finally {
      setBusy(false)
    }
  }

  const hasVault = Boolean(items?.length)
  return (
    <main className="gate">
      <section className="intro">
        <Brand />
        <div className="art">
          <img src={vaultArt} alt="" />
        </div>
        <div className="intro-caption">
          <HardDrive size={18} /> 이 기기에 암호화해 보관해요
        </div>
      </section>
      <section className="gate-body">
        <form onSubmit={submit} autoComplete="off" className="gate-form">
          {(importing || (create && hasVault)) && (
            <button
              disabled={busy}
              className="link back"
              type="button"
              onClick={() => change(hasVault ? 'open' : 'create')}
            >
              <ArrowLeft /> 돌아가기
            </button>
          )}
          <h1>
            {create
              ? hasVault
                ? '새 금고 만들기'
                : '첫 금고 만들기'
              : importing
                ? '금고 가져오기'
                : '금고 잠금 해제'}
          </h1>
          <p className="intro-copy">
            {create
              ? '나만 아는 마스터 비밀번호를 설정하세요.'
              : importing
                ? 'KDBX 4 파일을 이 기기에 복사합니다. 이후 변경은 이 사본에만 저장돼요.'
                : '금고를 선택하고 마스터 비밀번호를 입력하세요.'}
          </p>
          <fieldset disabled={busy || !items} key={mode}>
            <label htmlFor="name">{mode === 'open' ? '내 금고' : '금고 이름'}</label>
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
                  {items?.map((i) => (
                    <option key={i}>{i}</option>
                  ))}
                </select>
                <ChevronDown />
              </div>
            ) : (
              <input
                id="name"
                value={name}
                placeholder="예: 개인 금고"
                maxLength={48}
                onChange={(e) => setName(e.target.value)}
              />
            )}
            <label htmlFor="master">마스터 비밀번호</label>
            <Password
              value={password}
              set={setPassword}
              label="마스터 비밀번호"
              id="master"
              placeholder={create ? '12자 이상 입력' : '비밀번호 입력'}
            />
            {create && (
              <>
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
                비밀번호를 잊으면 금고를 복구할 수 없어요.
              </div>
            )}
            {error && <p role="alert">{error}</p>}
            <button type="submit" className="primary cta">
              {busy ? '처리 중…' : create ? '금고 만들기' : importing ? '사본 가져오기' : '잠금 해제'}
              {mode === 'open' ? <LockKeyhole /> : <ArrowRight />}
            </button>
            {!importing && (
              <div className="other">
                <button type="button" className="link" onClick={pick}>
                  <FolderOpen /> KDBX 파일 가져오기
                </button>
                {mode === 'open' && (
                  <button className="link" type="button" onClick={() => change('create')}>
                    <Plus /> 새 금고
                  </button>
                )}
              </div>
            )}
          </fieldset>
        </form>
      </section>
    </main>
  )
}

function App() {
  const [name, setName] = useState('')
  const previous = useRef('')
  const locked = useCallback(() => setName(''), [])
  useEffect(() => {
    const listener = api.listenLock(locked)
    return () => {
      void listener.then((stop) => stop())
    }
  }, [locked])
  return name ? (
    <Workspace name={name} locked={locked} />
  ) : (
    <Gate
      previous={previous.current}
      opened={(v) => {
        previous.current = v
        setName(v)
      }}
    />
  )
}

createRoot(document.getElementById('root')!).render(<App />)
