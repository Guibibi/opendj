// POST /api/usage: openDJ's weekly usage stats (see /privacy/ and
// crates/app/src/usage.rs). The payload is checked field by field
// (_schema.js) and stored in the D1 database bound as USAGE_DB
// (usage-schema.sql) with the week it came in. No IP address, header or
// time finer than the week is kept. Until the database is bound, payloads
// are checked and dropped.

import { check, week } from "./_schema.js";

// The largest payload taken; a real one is well under 1 KB.
const MAX_BYTES = 4096;

export async function onRequestPost({ request, env }) {
  const text = await request.text();
  if (text.length > MAX_BYTES) return new Response(null, { status: 413 });
  let payload;
  try {
    payload = check(JSON.parse(text));
  } catch {
    payload = null;
  }
  if (!payload) return new Response(null, { status: 400 });
  const db = env.USAGE_DB;
  if (db) {
    const w = week(new Date());
    const report = await db
      .prepare(
        `INSERT INTO reports (week, version, channel, os, arch, install_age, minutes_played,
           long_sets, buffer, sample_rate, graphics, dropouts, crashes)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id`,
      )
      .bind(
        w, payload.version, payload.channel, payload.os, payload.arch, payload.install_age,
        payload.minutes_played, payload.long_sets, payload.buffer, payload.sample_rate,
        payload.graphics, payload.dropouts, payload.crashes,
      )
      .first();
    const items = [
      ...payload.layouts.map((n) => ["layout", n]),
      ...payload.features.map((n) => ["feature", n]),
      ...payload.controllers.map((n) => ["controller", n]),
    ];
    if (items.length) {
      await db.batch(
        items.map(([kind, name]) =>
          db
            .prepare("INSERT INTO report_items (report, week, kind, name) VALUES (?, ?, ?, ?)")
            .bind(report.id, w, kind, name),
        ),
      );
    }
  }
  return new Response(null, { status: 204 });
}
