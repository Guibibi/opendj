// GET /api/stats: the public totals behind /stats/, from the USAGE_DB
// database (see usage.js). Only counts per week come out; rows are never
// listed one by one. Cached for an hour.

export async function onRequestGet({ env }) {
  const db = env.USAGE_DB;
  if (!db) return json({ ready: false });
  const q = (sql) => db.prepare(sql).all().then((r) => r.results);
  const weeks = await q(
    "SELECT week, COUNT(*) AS installs, SUM(long_sets) AS long_sets FROM reports GROUP BY week ORDER BY week DESC LIMIT 26",
  );
  const latest = weeks[0]?.week;
  const by = (col) =>
    db
      .prepare(`SELECT ${col} AS name, COUNT(*) AS n FROM reports WHERE week = ? GROUP BY ${col} ORDER BY n DESC`)
      .bind(latest)
      .all()
      .then((r) => r.results);
  const items = (kind) =>
    db
      .prepare(
        "SELECT name, COUNT(*) AS n FROM report_items WHERE week = ? AND kind = ? GROUP BY name ORDER BY n DESC LIMIT 30",
      )
      .bind(latest, kind)
      .all()
      .then((r) => r.results);
  const body = latest
    ? {
        ready: true,
        week: latest,
        weeks,
        version: await by("version"),
        os: await by("os"),
        minutes_played: await by("minutes_played"),
        dropouts: await by("dropouts"),
        crashes: await by("crashes"),
        layouts: await items("layout"),
        features: await items("feature"),
        controllers: await items("controller"),
      }
    : { ready: true, weeks: [] };
  return json(body);
}

function json(body) {
  return new Response(JSON.stringify(body), {
    headers: { "content-type": "application/json", "cache-control": "public, max-age=3600" },
  });
}
