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

export const WORKFLOWS = ['.github/workflows/ci.yml', '.github/workflows/build.yml',
  '.github/workflows/release.yml'];
const EVENTS = ['push', 'workflow_run', 'workflow_dispatch'];
// GitHub's own words on a job that no runner took. A job a person cancels
// while it waits has the same shape and not this annotation, so the words are
// the only thing that tells them apart. If GitHub rewords them, nothing is
// re-run and a person does it, as before: never one re-run too many (D2).
export const NOT_ACQUIRED = 'not acquired by Runner';

// The half of the proof the job itself carries: it ended without a runner and
// without a step.
export function neverStarted(job) {
  return job?.status === 'completed' && job.conclusion === 'cancelled' &&
    Array.isArray(job.steps) && job.steps.length === 0 && !job.runner_id && !job.runner_name;
}
export function unacquired(job, annotations) {
  return neverStarted(job) && Array.isArray(annotations) && annotations.some(note =>
    note?.annotation_level === 'failure' && String(note.message ?? '').includes(NOT_ACQUIRED));
}
// One wait, in minutes, before each automatic re-run. Its length is the bound.
// A wait must fit in the job that sleeps through it.
export function parseWaits(text) {
  const words = String(text ?? '').trim().split(/\s+/).filter(Boolean);
  const waits = words.map(Number);
  if (!waits.length || waits.length > 20 ||
      words.some((word, index) => !/^\d+$/.test(word) || waits[index] > 50)) {
    throw new Error('Expected 1 to 20 waits, each of 0 to 50 minutes');
  }
  return waits;
}
// What to do with an ended run, and why. `annotations` maps a job id to that
// job's annotations. The attempt that just failed picks the wait, so a re-run
// made by a person spends the same budget as one made here (D4).
export function decide(run, jobs, annotations, repository, waits) {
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
  const lost = jobs.filter(job => unacquired(job, annotations.get(job.id))).map(job => ({
    name: job.name,
    said: annotations.get(job.id).find(note => String(note.message ?? '').includes(NOT_ACQUIRED)).message,
  }));
  if (!lost.length) return none('no job of the run was left without a runner');
  const failed = jobs.filter(job => ['failure', 'timed_out'].includes(job.conclusion));
  if (failed.length) {
    return none(`a job failed on its own: ${failed.map(job => job.name).join(', ')}`);
  }
  const attempt = run.run_attempt;
  if (!Number.isSafeInteger(attempt) || attempt < 1) return none('the run does not say which attempt it is');
  if (attempt > waits.length) {
    return { action: 'exhausted', reason: `the ${waits.length} automatic re-runs are spent`, wait: 0, lost };
  }
  return { action: 'rerun', reason: 'no runner took a job and nothing else failed', wait: waits[attempt - 1], lost };
}

// The run, the jobs of its latest attempt, and the annotations of those that
// never started: nobody else's annotations are needed, so they are not asked.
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
  return { run, jobs, annotations };
}
// Reads, decides, waits, reads again and re-runs. After the wait the run must
// still be the attempt that failed: if a person re-ran it meanwhile, that
// attempt is theirs and this one does nothing (D4). With `reportOnly` it
// decides and never writes (D10).
export async function examine({ repository, runId, waits, reportOnly = false, request = api, pause = sleep }) {
  let seen = read(repository, runId, request);
  let verdict = decide(seen.run, seen.jobs, seen.annotations, repository, waits);
  let reran = false;
  if (verdict.action === 'rerun' && !reportOnly) {
    if (verdict.wait > 0) {
      const attempt = seen.run.run_attempt;
      await pause(verdict.wait * 60_000);
      seen = read(repository, runId, request);
      verdict = seen.run.status !== 'completed' || seen.run.run_attempt !== attempt
        ? { action: 'none', reason: 'someone re-ran it during the wait', wait: 0, lost: [] }
        : decide(seen.run, seen.jobs, seen.annotations, repository, waits);
    }
    if (verdict.action === 'rerun') {
      request(repository, 'POST', `actions/runs/${runId}/rerun-failed-jobs`);
      reran = true;
    }
  }
  return { run: seen.run, verdict, reran, reportOnly };
}
// What was looked at and what was decided, one fact per line (D6). Every line
// opens with words of this script, so nothing GitHub sent can open one.
export function report({ run, verdict, reran, reportOnly }, waits) {
  const flat = text => String(text ?? '').replace(/\s+/g, ' ').trim();
  const lines = [`Examined run ${flat(run?.id)} of ${flat(run?.path)}: attempt ${flat(run?.run_attempt)} ` +
    `of at most ${waits.length + 1}, on ${flat(run?.head_sha)}.`];
  for (const job of verdict.lost) lines.push(`No runner took "${flat(job.name)}". GitHub said: ${flat(job.said)}`);
  const after = verdict.wait ? `after ${verdict.wait} minutes` : 'at once';
  if (reran) lines.push(`Re-ran its failed jobs ${after}: ${verdict.reason}.`);
  else if (verdict.action === 'rerun') {
    lines.push(`Report only: its failed jobs would be re-run ${after}. Nothing was re-run.`);
  } else if (verdict.action === 'exhausted') {
    lines.push(`Nothing was re-run: ${verdict.reason}. The publication of this commit waits for a re-run by hand.`);
  } else lines.push(`Nothing was re-run: ${verdict.reason}.`);
  return lines;
}
export async function main(env = process.env, request = api, pause = sleep) {
  const repository = env.GITHUB_REPOSITORY;
  if (!/^[\w.-]+\/[\w.-]+$/.test(repository ?? '')) throw new Error('Expected GITHUB_REPOSITORY');
  if (env.GITHUB_REF !== 'refs/heads/main') throw new Error('Runs are examined from main only');
  const runId = env.RUN_ID;
  if (!/^[1-9]\d*$/.test(runId ?? '')) throw new Error('Expected a numeric run id');
  const waits = parseWaits(env.RETRY_WAITS_MINUTES);
  const reportOnly = env.REPORT_ONLY === 'true';
  const result = await examine({ repository, runId, waits, reportOnly, request, pause });
  const lines = report(result, waits);
  console.log(lines.join('\n'));
  if (env.GITHUB_STEP_SUMMARY) appendFileSync(env.GITHUB_STEP_SUMMARY, lines.join('\n\n') + '\n');
  // The failure is the notice: it shows in the list of runs (D6).
  if (result.verdict.action === 'exhausted' && !reportOnly) {
    throw new Error(`Run ${runId} was given no runner in ${waits.length + 1} attempts; ` +
      'the publication of its commit waits for a re-run by hand');
  }
  return result;
}
if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main().catch(error => { console.error(`::error::${error.message}`); process.exitCode = 1; });
}
