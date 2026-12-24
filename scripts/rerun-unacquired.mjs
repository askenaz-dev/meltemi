// SPDX-License-Identifier: Apache-2.0
// Re-runs, with a bound, the jobs of a run on main that no runner took
// (maquina-que-no-llega). The rule lives in pure functions that touch nothing.
// The only write this script ever makes is re-running the failed jobs of the
// run it examined: it starts no workflow, and cancels or deletes nothing.
// No dependency, no token logging, no shell evaluation.
import { appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { pathToFileURL } from 'node:url';
import { api } from './automatic-release.mjs';

const BUILD = '.github/workflows/build.yml';
export const WORKFLOWS = ['.github/workflows/ci.yml', BUILD, '.github/workflows/release.yml'];
const EVENTS = ['push', 'workflow_run', 'workflow_dispatch'];
// GitHub's own words on a job that no runner took. A job a person cancels
// while it waits has the same shape and not this annotation, so the words are
// the only thing that tells them apart. If GitHub rewords them, nothing is
// re-run and a person does it, as before: never one re-run too many (D2).
export const NOT_ACQUIRED = 'not acquired by Runner';

// The half of the proof the job itself carries: it ended without a runner and
// without a step. A field the API did not send proves nothing.
export function neverStarted(job) {
  return job?.status === 'completed' && job.conclusion === 'cancelled' &&
    Array.isArray(job.steps) && job.steps.length === 0 &&
    (job.runner_id === 0 || job.runner_id === null) &&
    (job.runner_name === '' || job.runner_name === null);
}
// The other half: what GitHub said of the job, when it said no runner took it.
export function words(annotations) {
  if (!Array.isArray(annotations)) return undefined;
  return annotations.find(note => note?.annotation_level === 'failure' &&
    typeof note.message === 'string' && note.message.includes(NOT_ACQUIRED))?.message;
}
export function unacquired(job, annotations) {
  return neverStarted(job) && words(annotations) !== undefined;
}
// One wait, in minutes, before each automatic re-run. Its length is the bound.
// A wait must fit in the job that sleeps through it.
export function parseWaits(text) {
  const entries = String(text ?? '').trim().split(/\s+/).filter(Boolean);
  const waits = entries.map(Number);
  if (!waits.length || waits.length > 20 ||
      entries.some((entry, index) => !/^\d+$/.test(entry) || waits[index] > 50)) {
    throw new Error('Expected 1 to 20 waits, each of 0 to 50 minutes');
  }
  return waits;
}
// What to do with an ended run, and why. `annotations` maps a job id to that
// job's annotations; `tip` is the commit main points at, asked only for a
// build. The attempt that just failed picks the wait, so a re-run made by a
// person spends the same budget as one made here (D4).
export function decide(run, jobs, annotations, repository, waits, tip) {
  const none = reason => ({ action: 'none', reason, wait: 0, lost: [] });
  if (!run?.repository?.id || run.repository.full_name !== repository ||
      run.head_repository?.full_name !== repository || run.repository.id !== run.head_repository.id) {
    return none('the run does not come from this repository');
  }
  if (!WORKFLOWS.includes(run.path)) return none('the run is of a workflow that is not re-run');
  if (run.head_branch !== 'main' || !EVENTS.includes(run.event)) {
    return none('the run is not of the main branch');
  }
  if (run.status !== 'completed') return none('the run has not ended');
  if (run.conclusion !== 'failure') return none(`the run ended ${run.conclusion}, not failed`);
  const taken = jobs.filter(job => !unacquired(job, annotations.get(job.id)));
  const lost = jobs.filter(job => !taken.includes(job))
    .map(job => ({ name: job.name, said: words(annotations.get(job.id)) }));
  if (!lost.length) return none('no job of the run was left without a runner');
  // Re-running the failed jobs re-runs every job that did not pass. So every
  // other job must have passed, or have been skipped for waiting on a lost one:
  // a job that ran a step and did not pass is never re-run from here.
  const other = taken.filter(job => !['success', 'skipped'].includes(job.conclusion));
  if (other.length) {
    return none(`another job did not pass: ${other.map(job => `${job.name} (${job.conclusion})`).join(', ')}`);
  }
  // A build cancels the build in progress of its branch. Re-running an old one
  // would cancel the newest, so a build is re-run only while its commit is
  // still the one main points at (D3).
  if (run.path === BUILD && (typeof tip !== 'string' || tip !== run.head_sha)) {
    return none('main has moved on, and its newest commit has a build of its own');
  }
  const attempt = run.run_attempt;
  if (!Number.isSafeInteger(attempt) || attempt < 1) return none('the run does not say which attempt it is');
  if (attempt > waits.length) {
    return { action: 'exhausted', reason: `the ${waits.length} automatic re-runs are spent`, wait: 0, lost };
  }
  return { action: 'rerun', reason: 'no runner took a job and every other job passed', wait: waits[attempt - 1], lost };
}

// The run, the jobs of its latest attempt, the annotations of those that never
// started, and for a build the commit main points at. Nothing else is asked.
export function read(repository, runId, request = api) {
  const run = request(repository, 'GET', `actions/runs/${runId}`);
  const jobs = [];
  for (let page = 1; ; page++) {
    const body = request(repository, 'GET', `actions/runs/${runId}/jobs?filter=latest&per_page=100&page=${page}`);
    if (!Array.isArray(body?.jobs)) throw new Error('Expected a GitHub job list');
    jobs.push(...body.jobs);
    if (body.jobs.length < 100) break;
  }
  const annotations = new Map();
  for (const job of jobs.filter(neverStarted)) {
    const notes = request(repository, 'GET', `check-runs/${job.id}/annotations`);
    annotations.set(job.id, Array.isArray(notes) ? notes : []);
  }
  const tip = run?.path === BUILD ? request(repository, 'GET', 'git/ref/heads/main')?.object?.sha : undefined;
  return { run, jobs, annotations, tip };
}
// Reads, decides, waits, reads again and re-runs. After the wait the run must
// still be the attempt that failed: if a person re-ran it meanwhile, that
// attempt is theirs and this one does nothing (D4). With `reportOnly` it
// decides and never writes (D10).
export async function examine({ repository, runId, waits, reportOnly = true, request = api, pause = sleep }) {
  const judge = seen => decide(seen.run, seen.jobs, seen.annotations, repository, waits, seen.tip);
  let seen = read(repository, runId, request);
  let verdict = judge(seen);
  let reran = false;
  if (verdict.action === 'rerun' && !reportOnly) {
    if (verdict.wait > 0) {
      const attempt = seen.run.run_attempt;
      await pause(verdict.wait * 60_000);
      seen = read(repository, runId, request);
      verdict = seen.run.status !== 'completed' || seen.run.run_attempt !== attempt
        ? { action: 'none', reason: 'someone re-ran it during the wait', wait: 0, lost: [] }
        : judge(seen);
    }
    if (verdict.action === 'rerun') {
      request(repository, 'POST', `actions/runs/${runId}/rerun-failed-jobs`);
      reran = true;
    }
  }
  return { run: seen.run, verdict, reran, reportOnly };
}
// What was looked at and what was decided, one fact per line (D6). Every line
// opens with words of this script. `quote` adds what GitHub said of each job:
// that goes to the summary and never to the log, where a runner reads commands.
export function report({ run, verdict, reran }, waits, quote = true) {
  const flat = text => String(text ?? '').replace(/\s+/g, ' ').trim();
  const lines = [`Examined run ${flat(run?.id)} of ${flat(run?.path)}: attempt ${flat(run?.run_attempt)} ` +
    `of at most ${waits.length + 1}, on ${flat(run?.head_sha)}.`];
  for (const job of verdict.lost) {
    lines.push(`No runner took "${flat(job.name)}".${quote ? ` GitHub said: ${flat(job.said)}` : ''}`);
  }
  const after = verdict.wait ? `after ${verdict.wait} minutes` : 'at once';
  const stake = run?.path === BUILD ? 'The build of this commit' : 'The publication of this commit';
  if (reran) lines.push(`Re-ran its failed jobs ${after}: ${verdict.reason}.`);
  else if (verdict.action === 'rerun') {
    lines.push(`Report only: its failed jobs would be re-run ${after}. Nothing was re-run.`);
  } else if (verdict.action === 'exhausted') {
    lines.push(`Nothing was re-run: ${verdict.reason}. ${stake} waits for a re-run by hand.`);
  } else lines.push(`Nothing was re-run: ${verdict.reason}.`);
  return lines;
}
// It writes only when told `REPORT_ONLY=false` in so many words: anything
// else, and a variable that is not there, is a report.
export async function main(env = process.env, request = api, pause = sleep, say = console.log) {
  const repository = env.GITHUB_REPOSITORY;
  if (!/^[\w.-]+\/[\w.-]+$/.test(repository ?? '')) throw new Error('Expected GITHUB_REPOSITORY');
  if (env.GITHUB_REF !== 'refs/heads/main') throw new Error('Runs are examined from main only');
  const runId = env.RUN_ID;
  if (!/^[1-9]\d*$/.test(runId ?? '')) throw new Error('Expected a numeric run id');
  const waits = parseWaits(env.RETRY_WAITS_MINUTES);
  const reportOnly = env.REPORT_ONLY !== 'false';
  const summary = lines => {
    if (env.GITHUB_STEP_SUMMARY) appendFileSync(env.GITHUB_STEP_SUMMARY, lines.join('\n\n') + '\n');
  };
  let result;
  try {
    result = await examine({ repository, runId, waits, reportOnly, request, pause });
  } catch (error) {
    // A run that could not be read, or a re-run GitHub refused: said where the
    // decisions are said, and failed, so a person looks.
    summary([`Could not examine or re-run run ${runId}: ${error.message}`]);
    throw error;
  }
  say(report(result, waits, false).join('\n'));
  summary(report(result, waits));
  // The failure is the notice: it shows in the list of runs (D6).
  if (result.verdict.action === 'exhausted' && !reportOnly) {
    throw new Error(`Run ${runId} was given no runner in ${waits.length + 1} attempts; it waits for a re-run by hand`);
  }
  return result;
}
if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main().catch(error => { console.error(`::error::${error.message}`); process.exitCode = 1; });
}
