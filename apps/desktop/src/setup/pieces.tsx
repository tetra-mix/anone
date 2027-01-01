import type { ComponentProps } from 'react'
import { Name } from '../ui.tsx'

export const Middle = ({ top, children }: { top: number; children: React.ReactNode[] }) => (
  <div className="absolute inset-x-15 flex flex-col items-center text-center" style={{ top }}>
    {children.map((child, i) => (
      <Up key={i} i={i}>
        {child}
      </Up>
    ))}
  </div>
)

/** Comes up into its place, one after the other. */
export const Up = ({ i = 0, children }: { i?: number; children: React.ReactNode }) => (
  <div className="setup-up" style={{ '--i': i } as React.CSSProperties}>
    {children}
  </div>
)

export const Foot = ({ children }: { children: React.ReactNode }) => (
  <div className="absolute inset-x-7 bottom-7 flex items-center justify-between">{children}</div>
)

export const Heading = ({ size, children }: { size: number; children: React.ReactNode }) => (
  <h1 className="leading-[1.3] font-bold tracking-[-0.01em]" style={{ fontSize: size }}>
    {children}
  </h1>
)

export const Text = ({ size, children }: { size: number; children: React.ReactNode }) => (
  <p className="mt-3 leading-[1.75] text-sub" style={{ fontSize: size }}>
    {children}
  </p>
)

/** It keeps its place while there is nothing to say, so that what is below does not jump. */
export const Note = ({ children }: { children: React.ReactNode }) => <p className="mt-1 min-h-5 text-sm text-sub">{children}</p>

export const Tag = ({ children }: { children: React.ReactNode }) => (
  <span className="rounded-xl bg-paper px-3 py-0.5 text-sm font-semibold ring ring-line">
    <Name>{children}</Name>
  </span>
)

const Round = ({ className, ...props }: ComponentProps<'button'>) => (
  <button
    type="button"
    className={`rounded-full px-6.5 font-semibold whitespace-nowrap transition-[background-color,transform,opacity] active:scale-96 disabled:opacity-35 ${className}`}
    {...props}
  />
)
const STRONG = 'bg-ink text-paper hover:bg-ink/85'
const SOFT = 'bg-quiet hover:bg-line'
export const Strong = (props: ComponentProps<'button'>) => <Round className={`h-12 min-w-31 ${STRONG}`} {...props} />
export const Soft = (props: ComponentProps<'button'>) => <Round className={`h-12 min-w-31 ${SOFT}`} {...props} />
export const Big = ({ soft, className = '', ...props }: ComponentProps<'button'> & { soft?: boolean }) => (
  <Round className={`h-13.5 min-w-45 text-lg ${soft ? SOFT : STRONG} ${className}`} {...props} />
)
