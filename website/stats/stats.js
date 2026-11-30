// Draws /stats/ from /api/stats: installs per week, then the latest week's
// versions, systems, layouts, features and controllers as bars.
(async () => {
  const el = document.getElementById("stats");
  let data;
  try {
    data = await (await fetch("/api/stats")).json();
  } catch {
    el.innerHTML = '<p class="muted">The stats couldn’t be loaded.</p>';
    return;
  }
  if (!data.ready || !data.weeks?.length) {
    el.innerHTML = '<p class="muted">No stats yet: the first weekly totals arrive a week after a release that sends them.</p>';
    return;
  }
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  const bars = (title, rows, total) => {
    if (!rows?.length) return "";
    const max = Math.max(...rows.map((r) => r.n));
    return `<h2>${esc(title)}</h2><table class="stats-bars">${rows
      .map(
        (r) => `<tr><th>${esc(r.name ?? "unknown")}</th><td><span style="display:inline-block;height:10px;border-radius:5px;background:#B69CFF;width:${Math.max(2, (r.n / max) * 100)}%"></span></td><td>${total ? Math.round((r.n / total) * 100) + "%" : r.n}</td></tr>`,
      )
      .join("")}</table>`;
  };
  const installs = data.weeks[0].installs;
  const weekly = data.weeks.slice().reverse().map((w) => ({ name: w.week, n: w.installs }));
  el.innerHTML =
    `<p><strong>${installs.toLocaleString("en-US")}</strong> installs shared stats in the week of ${esc(data.week)}.</p>` +
    bars("Installs per week", weekly) +
    bars("Versions", data.version, installs) +
    bars("Systems", data.os, installs) +
    bars("Minutes played that week", data.minutes_played, installs) +
    bars("Layouts used", data.layouts, installs) +
    bars("Features used", data.features, installs) +
    bars("Controllers", data.controllers, installs) +
    bars("Audio dropouts", data.dropouts, installs) +
    bars("Crashes", data.crashes, installs);
})();
