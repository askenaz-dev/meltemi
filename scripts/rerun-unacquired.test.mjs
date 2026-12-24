// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, sep } from 'node:path';
import test from 'node:test';
import { validateRun } from './automatic-release.mjs';
import { decide, examine, main, neverStarted, parseWaits, read, report, unacquired } from './rerun-unacquired.mjs';

// The shape the API gave on 2026-12-23 for a job that waited fifteen minutes
// and was never taken, and for its two annotations. The ids are not the real
// ones.
const lost = { id: 7, name: 'test (macos-latest)', status: 'completed', conclusion: 'cancelled',
  runner_id: 0, runner_name: '', runner_group_id: 0, runner_group_name: '', steps: [],
  created_at: '2026-12-23T23:21:50Z', started_at: '2026-12-23T23:21:50Z',
  completed_at: '2026-12-23T23:36:51Z', labels: ['macos-latest'], run_attempt: 4 };
const said = [
  { annotation_level: 'failure',
    message: 'The job was not acquired by Runner of type hosted even after multiple attempts' },
  { annotation_level: 'notice',
    message: 'Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times.' },
];
const ran = (id, name, conclusion = 'success') => ({ id, name, status: 'completed', conclusion,
  runner_id: 40 + id, runner_name: `GitHub Actions ${id}`,
  steps: [{ name: 'Set up job', status: 'completed', conclusion: 'success', number: 1 }] });
const repository = { id: 1, full_name: 'owner/repo' };
const failed = { id: 100, path: '.github/workflows/ci.yml', event: 'push', head_branch: 'main',
  status: 'completed', conclusion: 'failure', run_attempt: 1, head_sha: 'a'.repeat(40),
  repository, head_repository: repository };
const jobs = [lost, ran(8, 'test (windows-latest)'), ran(9, 'test (ubuntu-latest)')];
const notes = new Map([[lost.id, said]]);
const waits = parseWaits('0 0 0 45 45 45 45 45 45 45');
const verdict = (run = failed, list = jobs, map = notes) => decide(run, list, map, 'owner/repo', waits);

// Scenario: Un trabajo sin máquina se relanza
test('a run whose only trouble is a job no runner took is re-run', () => {
  const first = verdict();
  assert.equal(first.action, 'rerun');
  assert.equal(first.wait, 0);
  assert.deepEqual(first.lost, [{ name: 'test (macos-latest)', said: said[0].message }]);
  for (const path of ['.github/workflows/build.yml', '.github/workflows/release.yml']) {
    assert.equal(verdict({ ...failed, path }).action, 'rerun');
  }
  // Release is started by CI, and can be recovered by hand.
  for (const event of ['workflow_run', 'workflow_dispatch']) {
    assert.equal(verdict({ ...failed, path: '.github/workflows/release.yml', event }).action, 'rerun');
  }
});

// Scenario: Un trabajo que ejecutó un paso no se relanza
test('a job that ran a step is never taken for one no runner took', () => {
  const stopped = { ...ran(7, 'test (macos-latest)', 'cancelled') };
  assert.equal(neverStarted(stopped), false);
  assert.equal(unacquired(stopped, said), false);
  assert.equal(verdict(failed, [stopped, jobs[1], jobs[2]], new Map([[7, said]])).action, 'none');
  // A runner with no step yet, or steps the API did not send: no proof either.
  assert.equal(unacquired({ ...lost, runner_id: 44, runner_name: 'GitHub Actions 44' }, said), false);
  assert.equal(unacquired({ ...lost, steps: undefined }, said), false);
  assert.equal(unacquired({ ...lost, conclusion: 'failure' }, said), false);
  assert.equal(unacquired({ ...lost, status: 'queued', conclusion: null }, said), false);
});

// Scenario: Sin la declaración de la plataforma no se relanza
test('without the platform saying so, a job that never started is left alone', () => {
  assert.equal(neverStarted(lost), true);
  assert.equal(unacquired(lost, said), true);
  for (const silent of [undefined, [], [said[1]],
    [{ annotation_level: 'failure', message: 'The operation was canceled.' }],
    [{ annotation_level: 'warning', message: said[0].message }],
    [{ annotation_level: 'failure' }]]) {
    assert.equal(unacquired(lost, silent), false);
  }
  const quiet = verdict(failed, jobs, new Map([[lost.id, [said[1]]]]));
  assert.equal(quiet.action, 'none');
  assert.match(quiet.reason, /no job of the run was left without a runner/);
  assert.equal(verdict(failed, jobs, new Map()).action, 'none');
});

// Scenario: Un fallo real junto a un trabajo sin máquina no se relanza
test('a real failure beside a job no runner took is for a person', () => {
  for (const conclusion of ['failure', 'timed_out']) {
    const mixed = verdict(failed, [lost, ran(8, 'test (windows-latest)', conclusion), jobs[2]]);
    assert.equal(mixed.action, 'none');
    assert.match(mixed.reason, /failed on its own: test \(windows-latest\)/);
  }
  // A sibling that fail-fast cancelled, or a job skipped for it, is no failure
  // of its own.
  const collateral = [lost, ran(8, 'release gates (windows-latest)', 'cancelled'),
    { id: 9, name: 'publish the release', status: 'completed', conclusion: 'skipped', steps: [] }];
  assert.equal(verdict(failed, collateral).action, 'rerun');
});

// Scenario: Una ejecución cancelada no se relanza
test('a run that ended cancelled, by a person or by a newer run, is left alone', () => {
  const cancelled = verdict({ ...failed, conclusion: 'cancelled' });
  assert.equal(cancelled.action, 'none');
  assert.match(cancelled.reason, /ended cancelled, not failed/);
  assert.equal(verdict({ ...failed, conclusion: 'success' }).action, 'none');
  assert.equal(verdict({ ...failed, status: 'in_progress', conclusion: null }).action, 'none');
});

// Scenario: Otra rama u otro repositorio no se relanzan
test('only runs of this repository on main are looked at', () => {
  for (const patch of [{ head_branch: 'feature' }, { event: 'pull_request' },
    { event: 'pull_request_target' }, { path: '.github/workflows/retry.yml' },
    { path: '.github/workflows/other.yml' },
    { head_repository: { id: 2, full_name: 'attacker/fork' } },
    { head_repository: { id: 2, full_name: 'owner/repo' } },
    { repository: { id: 3, full_name: 'other/repo' } }, { repository: undefined }]) {
    const other = verdict({ ...failed, ...patch });
    assert.equal(other.action, 'none', JSON.stringify(patch));
    assert.deepEqual(other.lost, []);
  }
  assert.equal(decide(undefined, jobs, notes, 'owner/repo', waits).action, 'none');
});

// Scenario: El máximo agotado se declara
test('past the bound nothing is re-run, and it is said', () => {
  const spent = verdict({ ...failed, run_attempt: 11 });
  assert.equal(spent.action, 'exhausted');
  assert.match(spent.reason, /the 10 automatic re-runs are spent/);
  assert.equal(spent.lost.length, 1);
  assert.equal(verdict({ ...failed, run_attempt: 50 }).action, 'exhausted');
  for (const unknown of [0, -1, 1.5, '2', undefined]) {
    assert.equal(verdict({ ...failed, run_attempt: unknown }).action, 'none');
  }
});

// Scenario: Un relanzamiento hecho por una persona cuenta
test('the attempt that failed picks the wait, whoever asked for it', () => {
  // The run does not say who re-ran it, and the rule does not ask: attempt 4
  // waits the same after three re-runs by hand as after three made here.
  const plan = Array.from({ length: 11 }, (_, index) => verdict({ ...failed, run_attempt: index + 1 }));
  assert.deepEqual(plan.slice(0, 10).map(step => [step.action, step.wait]),
    [0, 0, 0, 45, 45, 45, 45, 45, 45, 45].map(wait => ['rerun', wait]));
  assert.equal(plan[10].action, 'exhausted');
  const byHand = { ...failed, run_attempt: 4, triggering_actor: { type: 'User' } };
  const byToken = { ...failed, run_attempt: 4, triggering_actor: { type: 'Bot' } };
  assert.deepEqual(verdict(byHand), verdict(byToken));
});

// Scenario: La publicación sigue al relanzamiento que termina en verde
test('a re-run that ends green is the same publication authority as a first attempt', () => {
  const workflow = { id: 12, path: '.github/workflows/ci.yml' };
  const green = { ...failed, workflow_id: 12, conclusion: 'success' };
  const first = validateRun(green, workflow, 'owner/repo', green.head_sha);
  const rerun = validateRun({ ...green, run_attempt: 5, triggering_actor: { type: 'Bot' } },
    workflow, 'owner/repo', green.head_sha);
  assert.equal(rerun, first);
  // And a re-run that did not end green opens nothing, like any other.
  assert.throws(() => validateRun({ ...green, run_attempt: 5, conclusion: 'failure' }, workflow, 'owner/repo'));
});

test('the waits are a short list of whole minutes that fit in the job that sleeps', () => {
  assert.deepEqual(parseWaits(' 0  15\n45 '), [0, 15, 45]);
  for (const bad of ['', '   ', undefined, '0 -1', '0 1.5', '0 x', '51', '1e1', '0x10',
    Array(21).fill('0').join(' ')]) {
    assert.throws(() => parseWaits(bad), /1 to 20 waits/, String(bad));
  }
});

// A GitHub that answers from a list of states: every read of the run moves to
// the next one, so a test can say what changed while the script waited.
function remote(...states) {
  const calls = [];
  let at = -1;
  const request = (repo, method, endpoint) => {
    assert.equal(repo, 'owner/repo');
    calls.push(`${method} ${endpoint}`);
    if (method === 'GET' && endpoint === 'actions/runs/100') {
      at = Math.min(at + 1, states.length - 1);
      return states[at].run;
    }
    const page = endpoint.match(/^actions\/runs\/100\/jobs\?filter=latest&per_page=100&page=(\d+)$/);
    if (method === 'GET' && page) return { jobs: states[at].jobs.slice((page[1] - 1) * 100, page[1] * 100) };
    const check = endpoint.match(/^check-runs\/(\d+)\/annotations$/);
    if (method === 'GET' && check) return states[at].notes.get(Number(check[1])) ?? [];
    if (method === 'POST' && endpoint === 'actions/runs/100/rerun-failed-jobs') return null;
    throw new Error(`unexpected ${method} ${endpoint}`);
  };
  return { request, calls, writes: () => calls.filter(call => !call.startsWith('GET ')) };
}
const state = (run = failed, list = jobs, map = notes) => ({ run, jobs: list, notes: map });
const asked = () => { const waited = []; return { waited, pause: async ms => { waited.push(ms); } }; };
const options = (github, clock, more = {}) => ({ repository: 'owner/repo', runId: '100', waits,
  request: github.request, pause: clock.pause, ...more });

test('the failed jobs of the run are re-run, and that is the only write', async () => {
  const github = remote(state()); const clock = asked();
  const result = await examine(options(github, clock));
  assert.equal(result.reran, true);
  assert.deepEqual(clock.waited, []);
  assert.deepEqual(github.writes(), ['POST actions/runs/100/rerun-failed-jobs']);
  // Only the job that never started is asked for its annotations.
  assert.deepEqual(github.calls.filter(call => call.includes('check-runs')), ['GET check-runs/7/annotations']);

  // Past the first hour it waits first, reads again, and then re-runs.
  const late = remote(state({ ...failed, run_attempt: 4 })); const slow = asked();
  assert.equal((await examine(options(late, slow))).reran, true);
  assert.deepEqual(slow.waited, [45 * 60_000]);
  assert.equal(late.calls.filter(call => call === 'GET actions/runs/100').length, 2);
  assert.deepEqual(late.writes(), ['POST actions/runs/100/rerun-failed-jobs']);

  // Nothing to re-run, nothing written.
  for (const quiet of [state({ ...failed, conclusion: 'cancelled' }), state({ ...failed, run_attempt: 11 }),
    state(failed, [ran(7, 'test (macos-latest)', 'failure'), jobs[1], jobs[2]], new Map())]) {
    const still = remote(quiet); const never = asked();
    assert.equal((await examine(options(still, never))).reran, false);
    assert.deepEqual(still.writes(), []);
    assert.deepEqual(never.waited, []);
  }
});

test('a long run is read to its last page of jobs', () => {
  const many = Array.from({ length: 100 }, (_, index) => ran(1000 + index, `job ${index}`));
  const github = remote(state(failed, [...many, lost]));
  const seen = read('owner/repo', '100', github.request);
  assert.equal(seen.jobs.length, 101);
  assert.deepEqual([...seen.annotations.keys()], [7]);
  assert.equal(github.calls.filter(call => call.includes('/jobs?')).length, 2);
  assert.throws(() => read('owner/repo', '100', () => ({ message: 'Not Found' })), /job list/);
});

// Scenario: Si alguien ya la relanzó no se relanza otra vez
test('a run that someone re-ran during the wait is not re-run again', async () => {
  const fourth = { ...failed, run_attempt: 4 };
  for (const now of [{ ...fourth, run_attempt: 5, status: 'in_progress', conclusion: null },
    { ...fourth, run_attempt: 5, status: 'queued', conclusion: null },
    // Re-run by hand and already failed again: that attempt has its own event.
    { ...fourth, run_attempt: 5 },
    { ...fourth, status: 'in_progress', conclusion: null }]) {
    const github = remote(state(fourth), state(now)); const clock = asked();
    const result = await examine(options(github, clock));
    assert.equal(result.reran, false);
    assert.deepEqual(clock.waited, [45 * 60_000]);
    assert.deepEqual(github.writes(), []);
    assert.match(result.verdict.reason, /someone re-ran it during the wait/);
  }
  // What it finds after the wait is judged again, not taken on trust.
  const mended = remote(state(fourth), state({ ...fourth, conclusion: 'success' }));
  assert.equal((await examine(options(mended, asked()))).reran, false);
  assert.deepEqual(mended.writes(), []);
});

// Scenario: El ensayo no relanza
test('a report says what it would do and re-runs nothing', async () => {
  for (const attempt of [1, 4]) {
    const github = remote(state({ ...failed, run_attempt: attempt })); const clock = asked();
    const result = await examine(options(github, clock, { reportOnly: true }));
    assert.equal(result.verdict.action, 'rerun');
    assert.equal(result.reran, false);
    assert.deepEqual(github.writes(), []);
    assert.deepEqual(clock.waited, []);
    assert.match(report(result, waits).at(-1), /^Report only: its failed jobs would be re-run .*Nothing was re-run\.$/);
  }
});

// Scenario: Cada decisión queda escrita
test('every decision is written with the run, the attempt, the jobs and the reason', async () => {
  const done = report(await examine(options(remote(state({ ...failed, run_attempt: 4 })), asked())), waits);
  assert.equal(done[0], `Examined run 100 of .github/workflows/ci.yml: attempt 4 of at most 11, on ${'a'.repeat(40)}.`);
  assert.equal(done[1], `No runner took "test (macos-latest)". GitHub said: ${said[0].message}`);
  assert.match(done[2], /^Re-ran its failed jobs after 45 minutes: /);
  const real = report(await examine(options(remote(
    state(failed, [lost, ran(8, 'test (windows-latest)', 'failure'), jobs[2]])), asked())), waits);
  assert.match(real.at(-1), /^Nothing was re-run: a job failed on its own: test \(windows-latest\)\.$/);
  const spent = report(await examine(options(remote(state({ ...failed, run_attempt: 11 })), asked())), waits);
  assert.match(spent.at(-1), /the 10 automatic re-runs are spent\. The publication of this commit waits/);
  // Whatever GitHub sent stays inside a line that this script opened.
  const odd = [{ annotation_level: 'failure', message: 'x\n::error::The job was not acquired by Runner\n::stop' }];
  const lines = report(await examine(options(remote(state(failed, jobs, new Map([[7, odd]]))), asked())), waits);
  assert.ok(lines.every(line => /^(Examined|No runner took|Re-ran|Report only|Nothing was re-run)/.test(line)));
  assert.ok(lines.every(line => !line.includes('\n')));
});

// Scenario: El máximo agotado se declara
test('the command fails when the bound is spent, and writes its summary either way', async t => {
  const dir = mkdtempSync(join(tmpdir(), 'meltemi-rerun-test-'));
  t.after(() => {
    assert.ok(resolve(dir).startsWith(resolve(tmpdir()) + sep + 'meltemi-rerun-test-'));
    rmSync(dir, { recursive: true, force: true });
  });
  const env = { GITHUB_REPOSITORY: 'owner/repo', GITHUB_REF: 'refs/heads/main', RUN_ID: '100',
    RETRY_WAITS_MINUTES: '0 0 0 45 45 45 45 45 45 45', REPORT_ONLY: 'false',
    GITHUB_STEP_SUMMARY: join(dir, 'summary.md') };
  const spent = remote(state({ ...failed, run_attempt: 11 }));
  await assert.rejects(main(env, spent.request, asked().pause),
    /Run 100 was given no runner in 11 attempts; the publication of its commit waits for a re-run by hand/);
  assert.deepEqual(spent.writes(), []);
  assert.match(readFileSync(env.GITHUB_STEP_SUMMARY, 'utf8'), /the 10 automatic re-runs are spent/);
  // A report of the same run says it and does not fail.
  const told = await main({ ...env, REPORT_ONLY: 'true' }, remote(state({ ...failed, run_attempt: 11 })).request, asked().pause);
  assert.equal(told.verdict.action, 'exhausted');
  // A first failure is re-run and the command ends well.
  const first = remote(state());
  assert.equal((await main(env, first.request, asked().pause)).reran, true);
  assert.deepEqual(first.writes(), ['POST actions/runs/100/rerun-failed-jobs']);
  for (const patch of [{ GITHUB_REF: 'refs/heads/feature' }, { RUN_ID: '100; echo' }, { RUN_ID: '' },
    { GITHUB_REPOSITORY: 'owner' }, { RETRY_WAITS_MINUTES: '' }]) {
    const github = remote(state());
    await assert.rejects(main({ ...env, ...patch }, github.request, asked().pause));
    assert.deepEqual(github.calls, []);
  }
});
