// The usage stats payload openDJ sends (crates/app/src/usage.rs), field by
// field. Anything else is turned away, so a change to what the app sends
// is a change here too, in public.

export const SCHEMA = 1;

const BUCKETS = {
  install_age: ["1", "2-4", "5-12", "13+"],
  minutes_played: ["0", "1-59", "60-299", "300-1199", "1200+"],
  dropouts: ["0", "1-9", "10-99", "100+"],
  crashes: ["0", "1", "2-5", "6+"],
};
const OS = ["macos", "linux", "windows", "freebsd"];
const ARCH = ["x86_64", "aarch64", "x86", "arm"];
const CHANNEL = ["release", "dev"];
const GRAPHICS = ["Metal", "Vulkan", "Dx12", "Gl"];
const LAYOUTS = ["Player", "2-Deck", "4-Deck", "Prep", "2-Deck Basic"];
const FEATURES = [
  "automix", "sync", "loops", "slip", "slicer", "sampler", "recording", "external_mixer",
];
const BUFFERS = [32, 64, 128, 256, 512, 1024, 2048, 4096];
const RATES = [44100, 48000, 88200, 96000, 176400, 192000];
const FIELDS = [
  "schema", "version", "channel", "os", "arch", "install_age", "minutes_played", "long_sets",
  "layouts", "features", "controllers", "buffer", "sample_rate", "graphics", "dropouts",
  "crashes",
];

const oneOf = (list, v) => list.includes(v);
const listOf = (list, v) =>
  Array.isArray(v) && v.length <= list.length && v.every((x) => list.includes(x));
// Names of openDJ's own controller mappings, or "other".
const controllerName = (v) =>
  typeof v === "string" && v.length > 0 && v.length <= 80 && /^[A-Za-z0-9 .+\-&()/']+$/.test(v);

// The payload, checked, or null if anything in it is off.
export function check(p) {
  if (!p || typeof p !== "object" || Array.isArray(p)) return null;
  if (Object.keys(p).some((k) => !FIELDS.includes(k))) return null;
  if (p.schema !== SCHEMA) return null;
  if (typeof p.version !== "string" || !/^\d+\.\d+\.\d+([-.+][0-9A-Za-z.\-]{1,40})?$/.test(p.version))
    return null;
  if (!oneOf(CHANNEL, p.channel) || !oneOf(OS, p.os) || !oneOf(ARCH, p.arch)) return null;
  for (const [k, list] of Object.entries(BUCKETS)) if (!oneOf(list, p[k])) return null;
  if (!Number.isInteger(p.long_sets) || p.long_sets < 0 || p.long_sets > 20) return null;
  if (!listOf(LAYOUTS, p.layouts) || !listOf(FEATURES, p.features)) return null;
  if (!Array.isArray(p.controllers) || p.controllers.length > 8 || !p.controllers.every(controllerName))
    return null;
  if (p.buffer !== null && !oneOf(BUFFERS, p.buffer)) return null;
  if (p.sample_rate !== null && !oneOf(RATES, p.sample_rate)) return null;
  if (p.graphics !== null && !oneOf(GRAPHICS, p.graphics)) return null;
  return p;
}

// The Monday (UTC) of the week a time falls in, as YYYY-MM-DD.
export function week(date) {
  const d = new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate()));
  d.setUTCDate(d.getUTCDate() - ((d.getUTCDay() + 6) % 7));
  return d.toISOString().slice(0, 10);
}
