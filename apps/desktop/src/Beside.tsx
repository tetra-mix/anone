import { type ComponentProps, useEffect, useLayoutEffect, useRef } from 'react'
import { host, useHost } from './host.ts'

/** Where the mascot is from here. */
export interface Tail {
  side: 'above' | 'left' | 'right'
  /** From the left in pixels, for the one above. */
  at: number
}

/** Only the side of the app that places the window knows it, and tells it then. */
export const useTail = () => useHost<Tail>('tail', () => new Promise<never>(() => {}))

/** A bubble beside a mascot, in a window of its own. */
export function Beside({ tail, children, ...props }: { tail: Tail | null } & ComponentProps<'div'>) {
  const box = useFittingWindow()
  return (
    <div ref={box} className={`bubble bubble-${tail?.side ?? 'right'}`} style={{ '--at': `${tail?.at ?? 0}px` } as React.CSSProperties} {...props}>
      {children}
    </div>
  )
}

/** The window is as high as what is in it, because what is transparent takes clicks too. */
function useFittingWindow() {
  const box = useRef<HTMLDivElement>(null)
  const fitted = useRef(0)
  const fit = () => {
    const element = box.current
    // The window is not shown before there is something in it.
    if (!element?.childElementCount) return
    const height = Math.ceil(element.offsetTop + element.offsetHeight)
    if (height !== fitted.current) void host.fitBubble((fitted.current = height))
  }
  // An observer hears nothing in a window that is still hidden.
  useLayoutEffect(fit)
  useEffect(() => {
    const observer = new ResizeObserver(fit)
    observer.observe(box.current!)
    return () => observer.disconnect()
  }, [])
  return box
}
