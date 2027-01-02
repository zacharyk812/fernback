// The sample timeline on the home page. It keeps what Fernback keeps: weekly, then daily, then hourly backups.
// Moments are hours ago, oldest first.
const range = (from: number, to: number, step: number) => Array.from({ length: Math.round((from - to) / step) + 1 }, (_, i) => from - i * step)
export const parts = [range(24 * 7 * 18, 24 * 7 * 5, 24 * 7), range(24 * 30, 24 * 3, 24), range(47, 0, 1)]
export const moments = parts.flat()
export const start = moments.indexOf(24 * 6)

type Sample = { type: string; versions: [hoursAgo: number, kilobytes: number][]; deleted?: number }
export const samples: Sample[] = [
  { type: '.docx', versions: [[24 * 126, 22], [24 * 40, 25]], deleted: 24 * 4 },
  { type: '.txt', versions: [[24 * 90, 2], [24 * 20, 4], [24 * 5, 5], [6, 6]] },
  { type: '.xlsx', versions: [[24 * 126, 31], [24 * 33, 38], [24 * 9, 44], [27, 46]] },
  { type: '', versions: [[24 * 60, 412000]], deleted: 24 * 13 },
  { type: '', versions: [[24 * 126, 8200], [24 * 16, 9100]] },
  { type: '.txt', versions: [[24 * 11, 1], [24 * 2, 3], [3, 4]] },
]

/** What a file looked like at a moment. */
export function at(sample: Sample, moment: number) {
  const version = sample.versions.filter(([ago]) => ago >= moment).at(-1)
  if (!version) return { state: 'future' as const }
  return { state: sample.deleted !== undefined && moment <= sample.deleted ? ('deleted' as const) : ('here' as const), changed: version[0], size: version[1] }
}

export function formats(locale: string) {
  const relative = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' })
  return {
    ago: (h: number) => (h < 48 ? relative.format(-h, 'hour') : h < 24 * 35 ? relative.format(-Math.round(h / 24), 'day') : relative.format(-Math.round(h / 168), 'week')),
    size: (kb: number) => new Intl.NumberFormat(locale, { style: 'unit', unit: kb < 1000 ? 'kilobyte' : 'megabyte', maximumFractionDigits: 1 }).format(kb < 1000 ? kb : kb / 1000),
  }
}
