// Walk gui/src-ui/i18n/{en,ru,zh}.json and compare key trees. Prints any
// path that exists in one file but not another, and any leaf value that
// is still equal to the English source in a translated locale (a strong
// hint that a string never got localised).
//
// Designed to be run from `pnpm i18n:check`; exits non-zero on missing
// keys so it can be wired into CI later.

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const dir = path.resolve(here, '../src-ui/i18n');

const LOCALES = ['en', 'ru', 'zh'];
const REFERENCE = 'en';

// Values that legitimately stay the same across locales: names and units.
const SHARED_VALUES = new Set([
  'app.name',
  'led.preset.ping',
  'battery.watts',
  'battery.fact.volts',
  'battery.fact.watt_hours',
]);

function readLocale(code) {
  const file = path.join(dir, `${code}.json`);
  return JSON.parse(fs.readFileSync(file, 'utf8'));
}

function collectKeys(obj, prefix = '') {
  const out = new Map();
  for (const [k, v] of Object.entries(obj)) {
    const p = prefix ? `${prefix}.${k}` : k;
    if (v !== null && typeof v === 'object') {
      for (const [pp, vv] of collectKeys(v, p)) out.set(pp, vv);
    } else {
      out.set(p, v);
    }
  }
  return out;
}

const tables = Object.fromEntries(
  LOCALES.map((c) => [c, collectKeys(readLocale(c))]),
);

const refKeys = new Set(tables[REFERENCE].keys());

let problems = 0;

for (const code of LOCALES) {
  if (code === REFERENCE) continue;

  const localeKeys = new Set(tables[code].keys());

  const missing = [...refKeys].filter((k) => !localeKeys.has(k));
  const extra = [...localeKeys].filter((k) => !refKeys.has(k));
  const untranslated = [...refKeys]
    .filter((k) => localeKeys.has(k))
    .filter((k) => !SHARED_VALUES.has(k))
    .filter((k) => tables[REFERENCE].get(k) === tables[code].get(k));

  if (missing.length) {
    problems += missing.length;
    console.log(`\n[${code}] missing ${missing.length} keys from ${REFERENCE}:`);
    for (const k of missing) console.log(`  - ${k}`);
  }
  if (extra.length) {
    problems += extra.length;
    console.log(`\n[${code}] has ${extra.length} keys not present in ${REFERENCE}:`);
    for (const k of extra) console.log(`  - ${k}`);
  }
  if (untranslated.length) {
    // Doesn't bump `problems` — these are warnings, not errors.
    console.log(
      `\n[${code}] ${untranslated.length} keys are identical to ${REFERENCE} (possibly untranslated):`,
    );
    for (const k of untranslated.slice(0, 20)) {
      console.log(`  - ${k} = "${tables[code].get(k)}"`);
    }
    if (untranslated.length > 20) {
      console.log(`  ... and ${untranslated.length - 20} more`);
    }
  }
}

// Keys the code asks for. Template keys only count up to the first ${}.
const srcDir = path.resolve(here, '../src-ui');
const sources = fs
  .readdirSync(srcDir, { recursive: true })
  .filter((f) => /\.tsx?$/.test(f) && !f.includes('.test.'))
  .map((f) => fs.readFileSync(path.join(srcDir, f), 'utf8'))
  .join('\n');
const literal = new Set([...sources.matchAll(/'([a-z_]+(?:\.[a-z_0-9]+)+)'/g)].map((m) => m[1]));
const prefixes = [...sources.matchAll(/`([a-z_]+(?:\.[a-z_0-9]+)*\.)\$\{/g)].map((m) => m[1]);
const roots = new Set([...refKeys].map((k) => k.split('.')[0]));

for (const k of literal) {
  if (roots.has(k.split('.')[0]) && !refKeys.has(k)) {
    problems += 1;
    console.log(`used in the code but missing from ${REFERENCE}: ${k}`);
  }
}
for (const k of refKeys) {
  if (!literal.has(k) && !prefixes.some((p) => k.startsWith(p))) {
    problems += 1;
    console.log(`never used: ${k}`);
  }
}

if (problems === 0) {
  console.log('All locales have the same key set as the English reference.');
  process.exit(0);
}
console.log(`\n${problems} structural problems found.`);
process.exit(1);
