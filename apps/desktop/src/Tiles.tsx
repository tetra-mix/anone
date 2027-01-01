// What a look is chosen from. None of it knows what it is about.

interface TabsProps {
  label: string
  tabs: { id: string; name: string }[]
  now: string
  choose: (id: string) => void
}

export const Tabs = ({ label, tabs, now, choose }: TabsProps) => (
  <div role="group" aria-label={label} className="flex flex-wrap justify-center gap-1">
    {tabs.map(({ id, name }) => (
      <button
        key={id}
        type="button"
        aria-current={id === now ? 'step' : undefined}
        className="min-h-11 rounded-[14px] px-4 text-base font-semibold transition-colors duration-250 hover:bg-[#f1f1f4] aria-[current=step]:bg-ink aria-[current=step]:text-paper"
        onClick={() => choose(id)}
      >
        {name}
      </button>
    ))}
  </div>
)

interface TileProps {
  name: string
  chosen: boolean
  choose: () => void
  /** A picture, a [`Swatch`] or a word. */
  children: React.ReactNode
}

export const Tile = ({ name, chosen, choose, children }: TileProps) => (
  <button
    type="button"
    aria-label={name}
    aria-pressed={chosen}
    className="flex h-25 items-center justify-center rounded-[18px] bg-[#f1f1f4] text-base font-semibold transition-[background-color,transform] duration-200 hover:-translate-y-0.5 active:scale-94 aria-pressed:bg-own"
    onClick={choose}
  >
    {children}
  </button>
)

export const Swatch = ({ color }: { color: string }) => (
  <span aria-hidden className="block size-15 rounded-full inset-ring inset-ring-ink/15" style={{ background: color }} />
)

export const PartPicture = ({ id }: { id: string }) => (
  <img src={`${import.meta.env.BASE_URL}parts/${id}.png`} alt="" width={84} height={84} draggable={false} className="rounded-xl" />
)
