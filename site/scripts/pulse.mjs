// Asks GitHub how the program lives and writes what the first page says about it: node scripts/pulse.mjs (after a release; it needs `gh`, signed in)
// src/data/pulse.json then holds the hour of every version, every request that was fulfilled and the version that brought it, how many people wrote them, how old the same
// wishes are at qBittorrent, and how many tests stood behind the last version. Nobody's name is taken, only numbers, hours and the titles of the requests.
import { execFile } from 'node:child_process';
import { readFile, writeFile } from 'node:fs/promises';
import { promisify } from 'node:util';

const REPO = 'Piwqust/BoltTorrent', FILE = 'src/data/pulse.json';
/** The same wish at qBittorrent, by its number there. The first page sets each beside ours (src/data/home.ts). */
const THEIRS = [257, 5191, 5779, 13556, 18168];

const run = promisify(execFile), gh = async (...args) => (await run('gh', args, { maxBuffer: 256e6 })).stdout, api = async (path) => JSON.parse(await gh('api', path));
const hours = (a, b) => (new Date(b) - new Date(a)) / 36e5;

const releases = (await api(`repos/${REPO}/releases?per_page=100`)).filter((r) => !r.draft && !r.prerelease);
const versions = releases.map((r) => ({ v: r.tag_name.replace(/^v/, ''), at: r.published_at })).sort((a, b) => (a.at < b.at ? -1 : 1));

const all = [];
for (let page = 1; ; page++) { const some = await api(`repos/${REPO}/issues?state=all&per_page=100&page=${page}`); all.push(...some); if (some.length < 100) break; }
const issues = all.filter((i) => !i.pull_request), done = issues.filter((i) => i.state === 'closed' && i.state_reason === 'completed');
// An issue is closed by the commit of the version that has it, an hour or so before that version is out, or right after
const asks = done.map((i) => ({ n: i.number, t: i.title.slice(0, 90), asked: i.created_at, v: versions.find((x) => hours(i.closed_at, x.at) > -1.5)?.v })).filter((i) => i.v).sort((a, b) => (a.asked < b.asked ? -1 : 1));

const elsewhere = [];
for (const n of THEIRS) { const i = await api(`repos/qbittorrent/qBittorrent/issues/${n}`); elsewhere.push({ n, asked: i.created_at, open: i.state === 'open', votes: i.reactions['+1'] }); }

/** The tests of the last version, as the machines of GitHub counted them. The run of its commit has a job for each part and system, and each ends with "== 1768 tests in 318 s: all passed". */
async function tests() {
  const tag = releases[0].tag_name, ref = await api(`repos/${REPO}/git/ref/tags/${tag}`), sha = ref.object.type === 'tag' ? (await api(`repos/${REPO}/git/tags/${ref.object.sha}`)).object.sha : ref.object.sha;
  const runs = JSON.parse(await gh('run', 'list', '-R', REPO, '--workflow', 'CI', '--commit', sha, '--status', 'success', '--limit', '1', '--json', 'databaseId')); if (!runs[0]) return;
  const log = await gh('run', 'view', String(runs[0].databaseId), '-R', REPO, '--log'), sum = { windows: 0, linux: 0, mac: 0 };
  for (const [, job, n] of log.matchAll(/^([^\t]+)\t.*== (\d+) tests in \d+ s: all passed/gm)) { const on = /\((Windows|Linux|macOS)\)/.exec(job)?.[1]; if (on) sum[on === 'macOS' ? 'mac' : on.toLowerCase()] += +n; }
  if (Object.values(sum).every(Boolean)) return { of: tag.replace(/^v/, ''), ...sum };
}
const was = await readFile(FILE, 'utf8').then(JSON.parse, () => ({})), counted = await tests();
if (!counted) console.log('No tests were counted for this version, so the numbers stay those of', was.tests?.of);

const { stargazers_count: stars } = await api(`repos/${REPO}`);
const data = { stars, taken: new Date().toISOString().slice(0, 10), versions, asked: issues.length, people: new Set(issues.map((i) => i.user.login)).size, answered: issues.filter((i) => i.state === 'closed').length, asks, elsewhere, tests: counted ?? was.tests };
await writeFile(FILE, JSON.stringify(data, null, 1) + '\n');

const took = asks.map((a) => hours(a.asked, versions.find((x) => x.v === a.v).at)).sort((a, b) => a - b), half = took.length >> 1;
console.log(versions.length, 'versions in', Math.round(hours(versions[0].at, versions.at(-1).at) / 24), 'days;', data.asked, 'requests of', data.people, 'people,', asks.length, 'fulfilled, half of them within', took[half].toFixed(1), 'hours,', took.filter((h) => h <= 24).length, 'within a day, the longest', took.at(-1).toFixed(0));
console.log('tests', JSON.stringify(data.tests), '| elsewhere', elsewhere.map((e) => `#${e.n} ${e.asked.slice(0, 10)} ${e.open ? 'open' : 'closed'}`).join(', '));
