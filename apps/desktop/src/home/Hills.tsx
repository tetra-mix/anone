/** The desktop of the film that introduces anone, without anything on it. */
export const Hills = ({ className = 'h-[392px]' }: { className?: string }) => (
  <svg aria-hidden className={`absolute inset-x-0 top-0 w-full ${className}`} viewBox="0 190 1920 836" preserveAspectRatio="none">
    <defs>
      <linearGradient id="hills-sky" x2="0" y2="1">
        <stop stopColor="#bcdcef" />
        <stop offset="1" stopColor="#e4f1f6" />
      </linearGradient>
      <linearGradient id="hills-far" x2="1" y2="1">
        <stop stopColor="#a9d3ea" />
        <stop offset="1" stopColor="#cfe8f2" />
      </linearGradient>
      <linearGradient id="hills-near" x2="1" y2=".6">
        <stop stopColor="#8dc4e2" />
        <stop offset="1" stopColor="#b9dded" />
      </linearGradient>
    </defs>
    <rect width="1920" height="1080" fill="url(#hills-sky)" />
    <path d="M0 640C330 470 620 560 930 690S1560 800 1920 560V1080H0z" fill="url(#hills-far)" />
    <path d="M0 860C420 700 760 900 1120 870S1660 700 1920 790V1080H0z" fill="url(#hills-near)" opacity=".8" />
  </svg>
)
