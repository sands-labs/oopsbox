import { useEffect, useState } from 'react'
import { Eye, EyeOff } from 'lucide-react'
import logo from './brand.svg'

export function Brand() {
  return (
    <div className="brand">
      <img src={logo} alt="" />
      <span>깜빡함</span>
    </div>
  )
}

export function Password({
  value,
  set,
  id,
  label,
  describedBy,
  placeholder,
  autoFocus = false,
}: {
  value: string
  set: (v: string) => void
  id: string
  label: string
  describedBy?: string
  placeholder?: string
  autoFocus?: boolean
}) {
  const [visible, show] = useState(false)
  useEffect(() => {
    const hide = () => show(false)
    window.addEventListener('blur', hide)
    return () => window.removeEventListener('blur', hide)
  }, [])
  return (
    <div className="password">
      <input
        id={id}
        aria-label={label}
        aria-describedby={describedBy}
        autoFocus={autoFocus}
        type={visible ? 'text' : 'password'}
        autoComplete="off"
        autoCorrect="off"
        autoCapitalize="none"
        spellCheck={false}
        value={value}
        placeholder={placeholder}
        onChange={(e) => set(e.target.value)}
      />
      <button
        className="icon"
        type="button"
        title={visible ? '숨기기' : '표시'}
        onClick={() => show(!visible)}
      >
        {visible ? <EyeOff /> : <Eye />}
      </button>
    </div>
  )
}
