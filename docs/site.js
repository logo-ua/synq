(() => {
  const root = document.documentElement
  const all = (s, r = document) => [...r.querySelectorAll(s)]
  const one = (s, r = document) => r.querySelector(s)

  // the language that was chosen is kept for all the sites of Gamer Centre
  for (const a of all('.lang a')) a.addEventListener('click', () => { try { localStorage.setItem('gc-lang', a.hreflang) } catch {} })

  // on a phone an installer for Windows is of no use: the link goes to the computer instead
  const ua = navigator.userAgent
  const phone = /Android|iPhone|iPad|iPod/.test(ua) || (/Mac/.test(ua) && navigator.maxTouchPoints > 1)
  if (phone) {
    root.classList.add('phone')
    for (const b of all('.get .pc')) one('span', b).textContent = b.dataset.phone
    for (const b of all('.share')) b.addEventListener('click', async () => {
      const link = location.href.split('#')[0]
      try {
        if (navigator.share) return await navigator.share({ title: document.title, url: link })
        await navigator.clipboard.writeText(link)
        one('span', b).textContent = b.dataset.done
      } catch {}
    })
  }

  // the stage: a switch below, the program above
  const stage = one('.stage'), app = document.body.dataset.app
  const seg = one('.seg'), buttons = all('.seg button'), stills = all('.view img[data-state], .tel img[data-state]'), cap = one('.cap span')
  let state = 0, act = null
  function show(n, by) {
    state = n
    buttons.forEach((b, i) => { b.setAttribute('aria-checked', i === n); b.tabIndex = i === n ? 0 : -1 })
    stills.forEach(i => {
      const on = +i.dataset.state === n
      if (on && i.dataset.src) { i.src = i.dataset.src; delete i.dataset.src }
      i.classList.toggle('on', on)
    })
    if (cap) cap.textContent = buttons[n].dataset.cap
    if (act && by) act(n)
  }
  buttons.forEach((b, i) => b.addEventListener('click', () => show(i, true)))
  seg?.addEventListener('keydown', e => {
    const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key]
    if (!by) return
    e.preventDefault()
    const n = (state + by + buttons.length) % buttons.length
    show(n, true)
    buttons[n].focus({ preventScroll: true })
  })
  if (buttons.length) show(0)

  const nap = ms => new Promise(r => setTimeout(r, ms))
  /** The program itself, in a frame. Pictures stay where there is no room for it. */
  window.gcLive = async (src, { drive, ready, wide = 900 }) => {
    if (phone || innerWidth < wide) return
    const view = one('.view'), frame = document.createElement('iframe')
    frame.title = view.dataset.title
    frame.src = src
    view.append(frame)
    await new Promise(r => frame.addEventListener('load', r, { once: true }))
    const w = frame.contentWindow
    // the wheel turns the page unless something under the pointer can be scrolled itself
    w.addEventListener('wheel', e => {
      if (e.ctrlKey) return
      for (let n = e.target; n instanceof w.Element; n = n.parentElement) {
        const y = w.getComputedStyle(n).overflowY
        if ((y === 'auto' || y === 'scroll') && n.scrollHeight > n.clientHeight + 1 && (e.deltaY > 0 ? n.scrollTop + n.clientHeight < n.scrollHeight - 1 : n.scrollTop > 0)) return
      }
      scrollBy({ top: e.deltaMode ? e.deltaY * 32 : e.deltaY, behavior: 'instant' })
    }, { passive: true })
    for (let i = 0; i < 80 && !ready(w); i++) await nap(50)
    let turn = 0
    act = async n => {
      const mine = ++turn, y = scrollY, held = document.activeElement
      await drive(w, n, () => mine === turn)
      if (held && held !== document.body) held.focus({ preventScroll: true })
      scrollTo({ top: y, behavior: 'instant' })
    }
    if (state) await act(state)
    stage.classList.add('live')
    return w
  }
  window.gcTools = {
    nap, one, all, phone,
    key: (w, o) => (w.document.activeElement ?? w.document.body).dispatchEvent(new w.KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...o })),
  }
})()

/* SYNQ: the plate is drawn as in src/paint.rs and keeps its times from src/stage.rs */
{
  const { one, all } = gcTools
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches
  const box = one('.case'), plate = one('.plate'), cap = one('.cap span'), words = JSON.parse(one('.stage').dataset.words)
  const SOUND = [0.3, 0.68, 1, 0.68, 0.3], QUIET = [0, 0, 0, 0, 0]
  const running = t => QUIET.map((_, i) => { const s = Math.sin(t * 7.4 - i * 0.95) * 0.5 + 0.5; return 0.06 + 0.72 * s * s })
  const ease = k => 1 - (1 - Math.min(1, Math.max(0, k))) ** 3
  const bar = (x, y, w, h, c) => `M${x + c} ${y}H${x + w}V${y + h - c}L${x + w - c} ${y + h}H${x}V${y + c}Z`
  const draw = (paths, h, x, y, height, w, gap) => paths.forEach((p, i) => { const t = w + (height - w) * h[i]; p.setAttribute('d', bar(x + i * (w + gap), y + (height - t) / 2, w, t, w / 2)) })
  const mine = all('.plate .bars path'), tray = all('.tray .bars path'), beam = one('.plate .beam'), run = one('.plate .run'), line = one('.plate .say')
  const W = +plate.dataset.w - 15
  let open = false, since = 0, stay = true, loop = 0
  function frame(now) {
    const t = (now - since) / 1000, linked = t > 1.75
    const heights = !open || t < 0.35 ? QUIET : linked ? running(1.4).map((a, i) => a + (SOUND[i] - a) * ease((t - 1.75) / 0.38)) : running(t - 0.35)
    draw(mine, heights, 21, 16, 26, 3.8, 2.6)
    draw(tray, heights, 0, 0, 14, 2, 1)
    line.textContent = linked ? words.connected : words.connecting
    const at = ((t * 0.62) % 1) * 1.5 - 0.25
    run.setAttribute('x', at * W - W * 0.22)
    run.style.opacity = linked ? 0 : 1
    beam.setAttribute('width', linked ? W * ease((t - 1.75) / 0.38) : 0)
    plate.classList.toggle('here', open && t > 0.35 && (stay || t < 4))
    if (open && t < 4.4) loop = requestAnimationFrame(frame)
  }
  function set(to, keep) {
    open = to; stay = keep
    box.classList.toggle('open', to)
    box.setAttribute('aria-label', to ? words.close : words.open)
    cap.textContent = words.cap[to ? 1 : 0]
    cancelAnimationFrame(loop)
    since = still ? performance.now() - 3e3 : performance.now()
    if (to) loop = requestAnimationFrame(frame)
    else { plate.classList.remove('here'); draw(tray, QUIET, 0, 0, 14, 2, 1) }
  }
  draw(mine, QUIET, 21, 16, 26, 3.8, 2.6); draw(tray, QUIET, 0, 0, 14, 2, 1)
  box.addEventListener('click', () => set(!open, still))
  // the first time it opens by itself, and the plate stays
  const eye = new IntersectionObserver(([e]) => { if (e.isIntersecting) { eye.disconnect(); setTimeout(() => open || set(true, true), still ? 0 : 900) } }, { threshold: 0.7 })
  eye.observe(box)
}
