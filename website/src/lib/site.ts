import release from '../release.json'
export { release }
export const repo = 'https://github.com/zacharyk812/fernback'
export const systems = { mac: 'Mac', windows: 'Windows', linux: 'Linux' } as const
export type System = keyof typeof systems
