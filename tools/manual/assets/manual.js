// The PeroxIDE manual: search, copy buttons, the contents on small screens, and the
// "on this page" highlight.
(() => {
  const root = document.body.dataset.root || "./";
  const q = document.getElementById("q");
  const box = document.getElementById("results");
  let index = null, loading = null, picked = -1, shown = [];

  const load = () => loading || (loading = fetch(root + "search.json")
    .then(r => r.json()).then(d => {
      index = d.map(e => ({ ...e, lp: e.p.toLowerCase(), lh: e.h.toLowerCase(), lt: e.t.toLowerCase() }));
    }).catch(() => { index = []; }));

  const words = s => s.toLowerCase().split(/[^\p{L}\p{N}_.:]+/u).filter(Boolean);
  const esc = s => s.replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
  const mark = (text, ws) => {
    let out = esc(text);
    for (const w of ws) {
      if (w.length < 2) continue;
      const re = new RegExp("(" + w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&") + ")", "ig");
      out = out.replace(re, "<mark>$1</mark>");
    }
    return out;
  };
  const snippet = (text, ws) => {
    const lt = text.toLowerCase();
    let at = -1;
    for (const w of ws) { at = lt.indexOf(w); if (at >= 0) break; }
    if (at < 60) return text.slice(0, 160);
    return "…" + text.slice(at - 50, at + 110);
  };

  function score(e, ws, phrase) {
    let s = 0;
    for (const w of ws) {
      let hit = 0;
      if (e.lh === w || e.lp === w) hit = 60;
      else if (e.lh.startsWith(w) || e.lp.startsWith(w)) hit = 30;
      else if (e.lh.includes(w)) hit = 18;
      else if (e.lp.includes(w)) hit = 12;
      else if (e.lt.includes(w)) hit = 4;
      if (!hit) return 0;
      s += hit;
    }
    if (phrase.length > 3 && (e.lh + " " + e.lt).includes(phrase)) s += 15;
    if (!e.h) s += 2;
    return s;
  }

  function search() {
    const text = q.value.trim();
    if (!text) { box.hidden = true; return; }
    if (!index) { load().then(search); return; }
    const ws = words(text), phrase = text.toLowerCase();
    shown = index.map(e => [score(e, ws, phrase), e]).filter(x => x[0] > 0)
      .sort((a, b) => b[0] - a[0]).slice(0, 12).map(x => x[1]);
    picked = shown.length ? 0 : -1;
    box.innerHTML = shown.length ? shown.map((e, i) =>
      `<a href="${root}${e.u}" role="option" aria-selected="${i === picked}">` +
      `<div class="r-where">${esc(e.s)}${e.h ? " · " + esc(e.p) : ""}</div>` +
      `<div class="r-title">${mark(e.h || e.p, ws)}</div>` +
      `<div class="r-text">${mark(snippet(e.t, ws), ws)}</div></a>`).join("")
      : `<div class="none">Nothing found for “${esc(text)}”.</div>`;
    box.hidden = false;
  }

  function move(d) {
    const links = box.querySelectorAll("a");
    if (!links.length) return;
    picked = (picked + d + links.length) % links.length;
    links.forEach((a, i) => a.setAttribute("aria-selected", i === picked));
    links[picked].scrollIntoView({ block: "nearest" });
  }

  q.addEventListener("focus", load);
  q.addEventListener("input", search);
  q.addEventListener("keydown", e => {
    if (e.key === "ArrowDown") { e.preventDefault(); move(1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); move(-1); }
    else if (e.key === "Enter" && picked >= 0) { const a = box.querySelectorAll("a")[picked]; if (a) location.href = a.href; }
    else if (e.key === "Escape") { q.value = ""; box.hidden = true; q.blur(); }
  });
  document.addEventListener("click", e => { if (!e.target.closest(".search")) box.hidden = true; });
  document.addEventListener("keydown", e => {
    if (e.key === "/" && document.activeElement !== q && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)) {
      e.preventDefault(); q.focus();
    }
  });
  // ?q=… opens with a search (and lets search engines link to one).
  const initial = new URLSearchParams(location.search).get("q");
  if (initial) { q.value = initial; search(); q.focus(); }

  // Copy buttons.
  document.querySelectorAll(".code .copy").forEach(b => b.addEventListener("click", () => {
    const code = b.closest(".code").querySelector("code").innerText;
    navigator.clipboard.writeText(code).then(() => {
      b.textContent = "Copied"; setTimeout(() => { b.textContent = "Copy"; }, 1400);
    });
  }));

  // The contents, on small screens.
  const menu = document.querySelector(".menu");
  menu.addEventListener("click", () => {
    const open = document.body.classList.toggle("nav-open");
    menu.setAttribute("aria-expanded", open);
  });
  document.querySelector(".content").addEventListener("click", () => document.body.classList.remove("nav-open"));
  const current = document.querySelector('.sidebar [aria-current="page"]');
  if (current) {
    const sb = document.getElementById("sidebar"), r = current.getBoundingClientRect();
    if (r.bottom > innerHeight - 40) sb.scrollTop += r.top - innerHeight / 2;
  }

  // On this page: highlight the section being read.
  const toc = [...document.querySelectorAll(".toc a")];
  if (toc.length) {
    const heads = toc.map(a => document.getElementById(a.getAttribute("href").slice(1))).filter(Boolean);
    const on = () => {
      let at = 0;
      heads.forEach((h, i) => { if (h.getBoundingClientRect().top < 120) at = i; });
      toc.forEach((a, i) => a.classList.toggle("on", i === at));
    };
    addEventListener("scroll", on, { passive: true });
    on();
  }
})();
