// Runs in <head>, before anything is drawn. ?os=windows shows another system, for links and for testing.
// A choice made with the switch is remembered.
const all = ['mac', 'windows', 'linux'], asked = new URLSearchParams(location.search).get('os')
let saved = null
try { saved = localStorage.getItem('os') } catch {}
const agent = navigator.userAgent
const own = /Windows/.test(agent) ? 'windows' : /Linux|X11|CrOS/.test(agent) && !/Android/.test(agent) ? 'linux' : 'mac'
const show = os => {
  document.documentElement.dataset.os = os
  document.querySelectorAll('[data-show]').forEach(b => b.setAttribute('aria-pressed', b.dataset.show === os))
}
show([asked, saved, own].find(os => all.includes(os)))
addEventListener('DOMContentLoaded', () => show(document.documentElement.dataset.os))
addEventListener('click', event => {
  const os = event.target.closest?.('[data-show]')?.dataset.show
  if (!os) return
  show(os)
  try { localStorage.setItem('os', os) } catch {}
})
