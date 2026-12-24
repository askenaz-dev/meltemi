// SPDX-License-Identifier: Apache-2.0
// Re-runs, with a bound, the jobs of a run on main that no runner took
// (maquina-que-no-llega). The rule lives in pure functions that touch nothing.
// No dependency, no token logging, no shell evaluation.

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
