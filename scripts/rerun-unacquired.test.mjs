// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, sep } from 'node:path';
import test from 'node:test';
import { validateRun } from './automatic-release.mjs';
import { decide, examine, main, neverStarted, parseWaits, read, report, unacquired, words } from './rerun-unacquired.mjs';

// The shapes the API gave for this repository's own runs. The ids are not the
// real ones. A job that waited fifteen minutes and was never taken, on
// 2026-12-23, and its two annotations:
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
// A job that waited and was cancelled by a person, or by a newer run, has the
// same shape as a lost one and other words, of this kind.
const byPerson = [{ annotation_level: 'failure', message: 'The run was canceled by @someone.' }];
const byNewerRun = [{ annotation_level: 'failure',
  message: "Canceling since a higher priority waiting request for 'build-refs/heads/main' exists" }];
const ran = (id, name, conclusion = 'success') => ({ id, name, status: 'completed', conclusion,
  runner_id: 40 + id, runner_name: `GitHub Actions ${id}`,
  steps: [{ name: 'Set up job', status: 'completed', conclusion: 'success', number: 1 }] });
// A job that waited on a lost one and never ran: GitHub sends no runner at all.
const skipped = (id, name) => ({ id, name, status: 'completed', conclusion: 'skipped',
  runner_id: null, runner_name: null, steps: [] });
const repository = { id: 1, full_name: 'owner/repo' };
const head = 'a'.repeat(40);
const failed = { id: 100, path: '.github/workflows/ci.yml', event: 'push', head_branch: 'main',
  status: 'completed', conclusion: 'failure', run_attempt: 1, head_sha: head,
  repository, head_repository: repository };
const jobs = [lost, ran(8, 'test (windows-latest)'), ran(9, 'test (ubuntu-latest)')];
const notes = new Map([[lost.id, said]]);
const waits = parseWaits('0 0 0 45 45 45 45 45 45 45');
const verdict = (run = failed, list = jobs, map = notes, tip) =>
  decide(run, list, map, 'owner/repo', waits, tip);

// Scenario: Un trabajo sin máquina se relanza
test('a run whose only trouble is a job no runner took is re-run', () => {
  const first = verdict();
  assert.equal(first.action, 'rerun');
  assert.equal(first.wait, 0);
  assert.deepEqual(first.lost, [{ name: 'test (macos-latest)', said: said[0].message }]);
  // The release of 2026-12-15: its macOS gate was lost, the other gates passed
  // twenty minutes later, and everything after them was skipped.
  const release = { ...failed, path: '.github/workflows/release.yml', event: 'workflow_run' };
  const gates = [{ ...lost, name: 'release gates (macos-latest)' },
    ran(8, 'release gates (ubuntu-latest)'), ran(9, 'release gates (windows-latest)'),
    ran(10, 'reserve the source version'), skipped(11, 'package & checksums (${{ matrix.os }})'),
    skipped(12, 'publish the release'), skipped(13, 'tell the web')];
  assert.equal(verdict(release, gates).action, 'rerun');
  // Release can also be recovered by hand.
  assert.equal(verdict({ ...release, event: 'workflow_dispatch' }, gates).action, 'rerun');
  // Two lost jobs are two lost jobs.
  const both = [lost, { ...lost, id: 6, name: 'unsigned build (macos-latest)' }, jobs[1]];
  assert.equal(verdict(failed, both, new Map([[7, said], [6, said]])).lost.length, 2);
});

// Scenario: Un trabajo que ejecutó un paso no se relanza
test('a job that ran a step is never re-run from here', () => {
  const stopped = ran(7, 'test (macos-latest)', 'cancelled');
  assert.equal(neverStarted(stopped), false);
  assert.equal(unacquired(stopped, said), false);
  assert.equal(verdict(failed, [stopped, jobs[1], jobs[2]], new Map([[7, said]])).action, 'none');
  // Beside a lost job too: re-running the failed jobs would re-run it as well.
  for (const conclusion of ['cancelled', 'neutral', 'action_required', 'stale', 'startup_failure', null]) {
    const beside = verdict(failed, [lost, ran(8, 'test (windows-latest)', conclusion), jobs[2]]);
    assert.equal(beside.action, 'none', String(conclusion));
    assert.match(beside.reason, /another job did not pass: test \(windows-latest\)/);
  }
  // A runner with no step yet, or a field the API did not send: no proof.
  assert.equal(unacquired({ ...lost, runner_id: 44, runner_name: 'GitHub Actions 44' }, said), false);
  assert.equal(unacquired({ ...lost, runner_name: 'GitHub Actions 44' }, said), false);
  assert.equal(unacquired({ ...lost, steps: undefined }, said), false);
  assert.equal(unacquired({ ...lost, runner_id: undefined }, said), false);
  assert.equal(unacquired({ ...lost, runner_name: undefined }, said), false);
  assert.equal(unacquired({ ...lost, conclusion: 'failure' }, said), false);
  assert.equal(unacquired({ ...lost, status: 'queued', conclusion: null }, said), false);
  assert.equal(unacquired(undefined, said), false);
  // Null is how the API writes "none", as much as 0 and the empty string.
  assert.equal(unacquired({ ...lost, runner_id: null, runner_name: null }, said), true);
});

// Scenario: Sin la declaración de la plataforma no se relanza
test('without the platform saying so, a job that never started is left alone', () => {
  assert.equal(neverStarted(lost), true);
  assert.equal(unacquired(lost, said), true);
  assert.equal(words(said), said[0].message);
  for (const silent of [undefined, null, [], [said[1]], byPerson, byNewerRun, [null], [undefined],
    [{ annotation_level: 'warning', message: said[0].message }],
    [{ annotation_level: 'failure' }], [{ annotation_level: 'failure', message: null }],
    [{ annotation_level: 'failure', message: ['not acquired by Runner'] }]]) {
    assert.equal(words(silent), undefined);
    assert.equal(unacquired(lost, silent), false);
  }
  // A lost job among annotations of other kinds is still found, and quoted.
  assert.equal(words([null, said[1], said[0]]), said[0].message);
  const quiet = verdict(failed, jobs, new Map([[lost.id, [said[1]]]]));
  assert.equal(quiet.action, 'none');
  assert.match(quiet.reason, /no job of the run was left without a runner/);
  assert.equal(verdict(failed, jobs, new Map()).action, 'none');
  // A second job with the shape and without the words is one that did not pass.
  const two = [lost, { ...lost, id: 6, name: 'unsigned build (macos-latest)' }, jobs[1]];
  assert.match(verdict(failed, two, new Map([[7, said], [6, byPerson]])).reason, /another job did not pass/);
});

// Scenario: Un fallo real junto a un trabajo sin máquina no se relanza
test('a real failure beside a job no runner took is for a person', () => {
  for (const conclusion of ['failure', 'timed_out']) {
    const mixed = verdict(failed, [lost, ran(8, 'test (windows-latest)', conclusion), jobs[2]]);
    assert.equal(mixed.action, 'none');
    assert.equal(mixed.reason, `another job did not pass: test (windows-latest) (${conclusion})`);
    assert.deepEqual(mixed.lost, []);
  }
});

// Scenario: Una ejecución cancelada no se relanza
test('a run that ended cancelled, by a person or by a newer run, is left alone', () => {
  // Both ways of cancelling a waiting job, with what GitHub writes on each.
  for (const why of [byPerson, byNewerRun]) {
    const cancelled = verdict({ ...failed, conclusion: 'cancelled' }, jobs, new Map([[lost.id, why]]));
    assert.equal(cancelled.action, 'none');
    assert.match(cancelled.reason, /ended cancelled, not failed/);
    // And were such a run ever to read as failed, the words would still stop it.
    assert.equal(verdict(failed, jobs, new Map([[lost.id, why]])).action, 'none');
  }
  // A cancelled run is left alone even when one of its jobs was lost first.
  assert.equal(verdict({ ...failed, conclusion: 'cancelled' }).action, 'none');
  assert.equal(verdict({ ...failed, conclusion: 'success' }).action, 'none');
  assert.equal(verdict({ ...failed, status: 'in_progress', conclusion: null }).action, 'none');
});

// Scenario: Otra rama u otro repositorio no se relanzan
test('only runs of this repository on main are looked at', () => {
  for (const patch of [{ head_branch: 'feature' }, { event: 'pull_request' },
    { event: 'pull_request_target' }, { event: 'schedule' }, { path: '.github/workflows/retry.yml' },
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

// Scenario: Un build que ya no es el último no se relanza
test('a build is re-run only while its commit is the one main points at', () => {
  // A build cancels the build in progress of its branch, so re-running an old
  // one would cancel the newest.
  const build = { ...failed, path: '.github/workflows/build.yml' };
  assert.equal(verdict(build, jobs, notes, head).action, 'rerun');
  for (const tip of ['b'.repeat(40), undefined, null, '', { sha: head }]) {
    const moved = verdict(build, jobs, notes, tip);
    assert.equal(moved.action, 'none', String(tip));
    assert.match(moved.reason, /main has moved on/);
  }
  // CI and Release queue behind a newer run and cancel nothing: their commit
  // still gets its own release, wherever main is by then.
  assert.equal(verdict(failed, jobs, notes, 'b'.repeat(40)).action, 'rerun');
  assert.equal(verdict({ ...failed, path: '.github/workflows/release.yml', event: 'workflow_run' }).action, 'rerun');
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
  // The budget is the run's own count of attempts, which GitHub raises for a
  // re-run by hand as for one made here: after three re-runs of any kind the
  // fourth attempt waits, and after ten there is no eleventh.
  const plan = Array.from({ length: 11 }, (_, index) => verdict({ ...failed, run_attempt: index + 1 }));
  assert.deepEqual(plan.slice(0, 10).map(step => [step.action, step.wait]),
    [0, 0, 0, 45, 45, 45, 45, 45, 45, 45].map(wait => ['rerun', wait]));
  assert.equal(plan[10].action, 'exhausted');
  // Nothing in the rule asks who: a run re-run by a person is judged the same.
  const byHand = { ...failed, run_attempt: 4, triggering_actor: { type: 'User' } };
  const byToken = { ...failed, run_attempt: 4, triggering_actor: { type: 'Bot' } };
  assert.deepEqual(verdict(byHand), verdict(byToken));
});

// Scenario: La publicación sigue al relanzamiento que termina en verde
test('a re-run that ends green is the same publication authority as a first attempt', () => {
  // This proves half of the scenario: the release's own check of a CI run asks
  // neither which attempt it was nor who asked for it. That GitHub starts the
  // release after such a re-run is seen only when it happens (design D8).
  const workflow = { id: 12, path: '.github/workflows/ci.yml' };
  const green = { ...failed, workflow_id: 12, conclusion: 'success' };
  const first = validateRun(green, workflow, 'owner/repo', green.head_sha);
  const rerun = validateRun({ ...green, run_attempt: 5, triggering_actor: { type: 'Bot' } },
    workflow, 'owner/repo', green.head_sha);
  assert.equal(rerun, first);
  assert.throws(() => validateRun({ ...green, run_attempt: 5, conclusion: 'failure' }, workflow, 'owner/repo'));
});

test('the waits are a short list of whole minutes that fit in the job that sleeps', () => {
  assert.deepEqual(parseWaits(' 0  15\n45 '), [0, 15, 45]);
  assert.deepEqual(parseWaits('50'), [50]);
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
    if (method === 'GET' && endpoint === 'git/ref/heads/main') return { object: { sha: states[at].tip } };
    if (method === 'POST' && endpoint === 'actions/runs/100/rerun-failed-jobs') {
      if (states[at].refuses) throw new Error('GitHub API POST failed (HTTP 403) (no credentials are logged)');
      return null;
    }
    throw new Error(`unexpected ${method} ${endpoint}`);
  };
  return { request, calls, writes: () => calls.filter(call => !call.startsWith('GET ')) };
}
const state = (run = failed, list = jobs, map = notes, more = {}) => ({ run, jobs: list, notes: map, ...more });
const asked = () => { const waited = []; return { waited, pause: async ms => { waited.push(ms); } }; };
const options = (github, clock, more = {}) => ({ repository: 'owner/repo', runId: '100', waits,
  reportOnly: false, request: github.request, pause: clock.pause, ...more });

test('the failed jobs of the run are re-run, and that is the only write', async () => {
  const github = remote(state()); const clock = asked();
  const result = await examine(options(github, clock));
  assert.equal(result.reran, true);
  assert.deepEqual(clock.waited, []);
  assert.deepEqual(github.writes(), ['POST actions/runs/100/rerun-failed-jobs']);
  // Only the job that never started is asked for its annotations, and only a
  // build asks where main is.
  assert.deepEqual(github.calls.filter(call => call.includes('check-runs')), ['GET check-runs/7/annotations']);
  assert.equal(github.calls.includes('GET git/ref/heads/main'), false);

  // Past the first hour it waits first, reads again, and then re-runs.
  const late = remote(state({ ...failed, run_attempt: 4 })); const slow = asked();
  assert.equal((await examine(options(late, slow))).reran, true);
  assert.deepEqual(slow.waited, [45 * 60_000]);
  assert.equal(late.calls.filter(call => call === 'GET actions/runs/100').length, 2);
  assert.deepEqual(late.writes(), ['POST actions/runs/100/rerun-failed-jobs']);

  // Nothing to re-run, nothing written.
  for (const quiet of [state({ ...failed, conclusion: 'cancelled' }), state({ ...failed, run_attempt: 11 }),
    state(failed, [ran(7, 'test (macos-latest)', 'failure'), jobs[1], jobs[2]], new Map()),
    state(failed, [lost, ran(8, 'test (windows-latest)', 'cancelled')])]) {
    const still = remote(quiet); const never = asked();
    assert.equal((await examine(options(still, never))).reran, false);
    assert.deepEqual(still.writes(), []);
    assert.deepEqual(never.waited, []);
  }
});

test('a build asks where main is, before the wait and after it', async () => {
  const build = { ...failed, path: '.github/workflows/build.yml', run_attempt: 4 };
  const here = remote(state(build, jobs, notes, { tip: head })); const clock = asked();
  assert.equal((await examine(options(here, clock))).reran, true);
  assert.equal(here.calls.filter(call => call === 'GET git/ref/heads/main').length, 2);
  // A push that lands during the wait has a build of its own: this one stays.
  const moved = remote(state(build, jobs, notes, { tip: head }), state(build, jobs, notes, { tip: 'b'.repeat(40) }));
  const result = await examine(options(moved, asked()));
  assert.equal(result.reran, false);
  assert.deepEqual(moved.writes(), []);
  assert.match(result.verdict.reason, /main has moved on/);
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
  // Left to itself the examination reports: writing has to be asked for.
  const silent = remote(state());
  await examine({ repository: 'owner/repo', runId: '100', waits, request: silent.request, pause: asked().pause });
  assert.deepEqual(silent.writes(), []);
});

// Scenario: Cada decisión queda escrita
test('every decision is written with the run, the attempt, the jobs and the reason', async () => {
  const done = report(await examine(options(remote(state({ ...failed, run_attempt: 4 })), asked())), waits);
  assert.equal(done[0], `Examined run 100 of .github/workflows/ci.yml: attempt 4 of at most 11, on ${head}.`);
  assert.equal(done[1], `No runner took "test (macos-latest)". GitHub said: ${said[0].message}`);
  assert.match(done[2], /^Re-ran its failed jobs after 45 minutes: /);
  const real = report(await examine(options(remote(
    state(failed, [lost, ran(8, 'test (windows-latest)', 'failure'), jobs[2]])), asked())), waits);
  assert.equal(real.at(-1), 'Nothing was re-run: another job did not pass: test (windows-latest) (failure).');
  const spent = await examine(options(remote(state({ ...failed, run_attempt: 11 })), asked()));
  assert.match(report(spent, waits).at(-1), /the 10 automatic re-runs are spent\. The publication of this commit waits/);
  // A build decides no publication, and is not said to.
  const build = { ...failed, path: '.github/workflows/build.yml', run_attempt: 11 };
  const late = await examine(options(remote(state(build, jobs, notes, { tip: head })), asked()));
  assert.match(report(late, waits).at(-1), /spent\. The build of this commit waits for a re-run by hand\.$/);
  // Whatever GitHub sent stays inside a line that this script opened, and out
  // of the lines meant for the log.
  const odd = [{ annotation_level: 'failure', message: 'x\n::error::The job was not acquired by Runner\n##[stop]' }];
  const result = await examine(options(remote(state(failed, jobs, new Map([[7, odd]]))), asked()));
  for (const lines of [report(result, waits), report(result, waits, false)]) {
    assert.ok(lines.every(line => /^(Examined|No runner took|Re-ran|Report only|Nothing was re-run)/.test(line)));
    assert.ok(lines.every(line => !line.includes('\n')));
  }
  assert.ok(report(result, waits).some(line => line.includes('::error::')));
  assert.ok(report(result, waits, false).every(line => !line.includes('::') && !line.includes('##[')));
  assert.equal(report(result, waits, false)[1], 'No runner took "test (macos-latest)".');
});

// Scenario: El máximo agotado se declara
test('the command fails when the bound is spent, and writes its summary either way', async t => {
  const dir = mkdtempSync(join(tmpdir(), 'meltemi-rerun-test-'));
  t.after(() => {
    assert.ok(resolve(dir).startsWith(resolve(tmpdir()) + sep + 'meltemi-rerun-test-'));
    rmSync(dir, { recursive: true, force: true });
  });
  let file = 0;
  const env = () => ({ GITHUB_REPOSITORY: 'owner/repo', GITHUB_REF: 'refs/heads/main', RUN_ID: '100',
    RETRY_WAITS_MINUTES: '0 0 0 45 45 45 45 45 45 45', REPORT_ONLY: 'false',
    GITHUB_STEP_SUMMARY: join(dir, `summary-${++file}.md`) });
  const run = (vars, github, said = []) => main(vars, github.request, asked().pause, text => said.push(text));

  const spent = remote(state({ ...failed, run_attempt: 11 })); const first = env();
  await assert.rejects(run(first, spent), /Run 100 was given no runner in 11 attempts; it waits for a re-run by hand/);
  assert.deepEqual(spent.writes(), []);
  assert.match(readFileSync(first.GITHUB_STEP_SUMMARY, 'utf8'), /the 10 automatic re-runs are spent/);
  // A report of the same run says it and does not fail.
  const told = await run({ ...env(), REPORT_ONLY: 'true' }, remote(state({ ...failed, run_attempt: 11 })));
  assert.equal(told.verdict.action, 'exhausted');

  // A first failure is re-run and the command ends well. The log carries the
  // decision without GitHub's words; the summary carries them.
  const once = remote(state()); const second = env(); const log = [];
  assert.equal((await run(second, once, log)).reran, true);
  assert.deepEqual(once.writes(), ['POST actions/runs/100/rerun-failed-jobs']);
  assert.match(log.join('\n'), /No runner took "test \(macos-latest\)"\.\nRe-ran its failed jobs at once/);
  assert.equal(log.join('\n').includes(said[0].message), false);
  assert.match(readFileSync(second.GITHUB_STEP_SUMMARY, 'utf8'), /GitHub said: The job was not acquired by Runner/);

  // Anything but `REPORT_ONLY=false`, and a variable that is not there, is a
  // report: the same run, and nothing written.
  for (const value of ['true', 'TRUE', 'False', '0', '', undefined]) {
    const github = remote(state()); const vars = env();
    if (value === undefined) delete vars.REPORT_ONLY; else vars.REPORT_ONLY = value;
    const result = await run(vars, github);
    assert.equal(result.verdict.action, 'rerun', String(value));
    assert.deepEqual(github.writes(), [], String(value));
  }

  // A re-run GitHub refuses is said in the summary, and fails.
  const refused = remote(state(failed, jobs, notes, { refuses: true })); const third = env();
  await assert.rejects(run(third, refused), /HTTP 403/);
  assert.match(readFileSync(third.GITHUB_STEP_SUMMARY, 'utf8'), /^Could not examine or re-run run 100: .*HTTP 403/);

  for (const patch of [{ GITHUB_REF: 'refs/heads/feature' }, { RUN_ID: '100; echo' }, { RUN_ID: '' },
    { GITHUB_REPOSITORY: 'owner' }, { RETRY_WAITS_MINUTES: '' }]) {
    const github = remote(state());
    await assert.rejects(run({ ...env(), ...patch }, github));
    assert.deepEqual(github.calls, []);
  }
});
