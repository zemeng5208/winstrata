import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { setTimeout as wait } from 'node:timers/promises';

export const BLOCK_LABEL = 'merge-blocked';
const STATUS_CONTEXT = 'winstrata/merge-policy';
const SHA = /^[a-f0-9]{40}$/;

const PLAN_FILE = 'docs/roadmap/PLAN.md';

export function roadmapOrder(markdown) {
  const ids = [...markdown.matchAll(/^\| <a id="pr-(\d{3})"><\/a>\1 \|/gm)]
    .map((match) => match[1]);
  if (ids.length === 0 || new Set(ids).size !== ids.length) {
    throw new Error('Roadmap plan IDs are missing or duplicated');
  }
  return ids;
}

// main 上已有的编号必须按原相对顺序保留。新增编号只能是候选路线图多出来的那些。
export function roadmapExtension(baseOrder, headOrder) {
  const base = new Set(baseOrder);
  const head = new Set(headOrder);
  const dropped = baseOrder.find((id) => !head.has(id));
  if (dropped) return `Roadmap drops plan ${dropped}`;
  const kept = headOrder.filter((id) => base.has(id));
  const moved = kept.find((id, index) => id !== baseOrder[index]);
  if (moved) return `Roadmap reorders plan ${moved}`;
  return null;
}

function changesPlan(files) {
  return files.some(({ filename, previous_filename }) =>
    filename === PLAN_FILE || previous_filename === PLAN_FILE);
}

function planId(pull) {
  const branch = /^pr\/(\d{3})-[a-z0-9][a-z0-9-]*$/.exec(pull.head.ref);
  const title = /^PR (\d{3}):\s+\S/.exec(pull.title);
  return branch && branch[1] === title?.[1] ? branch[1] : undefined;
}

export function changesPolicy(files) {
  return files.some(({ filename, previous_filename }) =>
    [filename, previous_filename].some((path) =>
      path?.startsWith('.github/') ||
      path?.startsWith('toolchains/dev/') ||
      path === '.cargo/config.toml' ||
      path === 'AGENTS.md' ||
      path === 'docs/zh-CN/AGENTS.md' ||
      path?.startsWith('docs/standards/') ||
      path?.startsWith('docs/zh-CN/standards/') ||
      path === PLAN_FILE ||
      path === 'docs/zh-CN/roadmap/PLAN.md',
    ),
  );
}

export function approvalText(sha) {
  return `Approve gate policy at ${sha}`;
}

export function policyDecision({ pull, order, merged, blockedIssues, files, comments, ownerId, upToDate }) {
  const id = planId(pull);
  const position = order.indexOf(id);
  if (position < 0) return 'PR title and branch must identify a plan ID in the roadmap';
  if (pull.draft) return 'PR is in draft';
  if (pull.labels.some(({ name }) => name === BLOCK_LABEL)) return 'PR has a merge blocker';
  if (blockedIssues.length > 0) return `Repository has open merge-blocked issue #${blockedIssues[0].number}`;
  if (!upToDate) return 'The PR head must include the current main commit';

  const completed = new Set(merged.filter(({ merged_at }) => merged_at).map(planId));
  if (completed.has(id)) return `Plan ${id} already merged`;
  const missing = order.slice(0, position).find((previous) => !completed.has(previous));
  if (missing) return `Plan ${missing} must merge before plan ${id}`;

  if (files.length !== pull.changed_files) return 'The complete PR file list could not be verified';
  if (changesPolicy(files) && !comments.some(({ user, body }) =>
    user?.id === ownerId && body?.trim() === approvalText(pull.head.sha),
  )) return 'Policy changes require owner confirmation for this exact head SHA';
  return null;
}

export function isMergeCandidate(commit, pull, main) {
  return pull.state === 'open' && pull.base.ref === 'main' && pull.base.sha === main &&
    pull.mergeable === true && SHA.test(pull.merge_commit_sha) &&
    commit.parents.length === 2 &&
    commit.parents[0].sha === main && commit.parents[1].sha === pull.head.sha;
}

function github(repo, token, apiRoot) {
  return async (path, body) => {
    const suffix = path ? `/${path}` : '';
    const response = await fetch(`${apiRoot}/repos/${repo}${suffix}`, {
      method: body ? 'POST' : 'GET',
      headers: {
        accept: 'application/vnd.github+json',
        authorization: `Bearer ${token}`,
        'content-type': 'application/json',
        'x-github-api-version': '2022-11-28',
        'user-agent': 'winstrata-merge-policy',
      },
      body: body && JSON.stringify(body),
      redirect: 'error',
      signal: AbortSignal.timeout(15_000),
    });
    if (!response.ok) {
      const error = new Error(`GitHub ${response.status} for ${path}`);
      error.status = response.status;
      throw error;
    }
    return response.json();
  };
}

async function list(api, path) {
  const pages = [];
  const join = path.includes('?') ? '&' : '?';
  for (let page = 1; ; page += 1) {
    const batch = await api(`${path}${join}per_page=100&page=${page}`);
    pages.push(...batch);
    if (batch.length < 100) return pages;
  }
}

async function roadmapMarkdown(api, sha) {
  if (!SHA.test(sha)) throw new Error('The PR roadmap could not be read');
  const payload = await api(`contents/${PLAN_FILE}?ref=${sha}`);
  if (payload?.encoding !== 'base64' || typeof payload.content !== 'string') {
    throw new Error('The PR roadmap could not be read');
  }
  return Buffer.from(payload.content.replace(/\s/g, ''), 'base64').toString('utf8');
}

async function currentCandidate(api, number, base) {
  // GitHub 在请求 PR 后异步生成测试合并提交。仅接受父提交与当前 PR 相符的候选。
  for (let attempt = 0; attempt < 10; attempt += 1) {
    const pull = await api(`pulls/${number}`);
    if (pull.state !== 'open' || pull.base.ref !== 'main' || pull.mergeable === false) return null;
    if (pull.mergeable === true && SHA.test(pull.merge_commit_sha)) {
      try {
        const commit = await api(`git/commits/${pull.merge_commit_sha}`);
        if (isMergeCandidate(commit, pull, base)) return pull;
      } catch (error) {
        if (error.status !== 404) throw error;
      }
    }
    if (attempt < 9) await wait(2_000);
  }
  throw new Error(`Could not verify the test merge commit for PR #${number}`);
}

async function main() {
  const { GITHUB_REPOSITORY: repo, GITHUB_TOKEN: token, GITHUB_EVENT_NAME: eventName,
    GITHUB_EVENT_PATH: eventFile, GITHUB_RUN_ID: runId } = process.env;
  if (!repo || !token || !eventFile || !runId) throw new Error('Missing GitHub Actions environment');
  const event = JSON.parse(readFileSync(eventFile, 'utf8'));
  // PR 通知只唤醒检查。用 main 和 GitHub 当前状态重算，通知里的 SHA、PR 列表和结论不参与审批。
  if (eventName === 'workflow_run' && (
    event.workflow_run?.event !== 'pull_request' ||
    event.workflow_run.path !== '.github/workflows/pr-notification.yml'
  )) return;
  if (eventName === 'issues' && event.label?.name !== BLOCK_LABEL &&
      !event.issue.labels.some(({ name }) => name === BLOCK_LABEL)) return;
  if (eventName === 'issue_comment' && (
    !event.issue.pull_request || event.comment.user?.id !== event.repository.owner.id
  )) return;

  const api = github(repo, token, process.env.GITHUB_API_URL ?? 'https://api.github.com');
  const targetUrl = `${process.env.GITHUB_SERVER_URL ?? 'https://github.com'}/${repo}/actions/runs/${runId}`;
  const base = execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
  const branch = await api('branches/main');
  if (branch.commit.sha !== base) throw new Error('Main changed during policy checkout; rerun');
  const baseOrder = roadmapOrder(readFileSync(PLAN_FILE, 'utf8'));
  const open = await list(api, 'pulls?state=open&base=main');
  let related = null;
  if (eventName === 'issue_comment') {
    related = open.find(({ number }) => number === event.issue.number);
    if (!related) return;
  }
  const selected = related
    ? open.filter(({ number, head }) => number === related.number || head.sha === related.head.sha)
    : open;
  const candidates = [];
  let errors = 0;
  const status = (sha, state, description) => api(`statuses/${sha}`, {
    state, description, context: STATUS_CONTEXT, target_url: targetUrl,
  });

  for (const { number } of selected) {
    try {
      const pull = await currentCandidate(api, number, base);
      if (!pull) continue;
      // GitHub 将 PR 工作流的检查记录关联到头提交。策略状态使用同一提交。
      await status(pull.head.sha, 'pending', 'Checking merge order and blockers');
      candidates.push(pull);
    } catch (error) {
      errors += 1;
      console.error(`PR #${number}: ${error.message}`);
    }
  }

  if (candidates.length > 0) {
    const [merged, issues, repository] = await Promise.all([
      list(api, 'pulls?state=closed&base=main'),
      list(api, `issues?state=open&labels=${BLOCK_LABEL}`),
      api(''),
    ]);
    const blockedIssues = issues.filter((item) => !item.pull_request);
    for (const pull of candidates) {
      try {
        const [files, comparison] = await Promise.all([
          list(api, `pulls/${pull.number}/files`),
          api(`compare/${base}...${pull.head.sha}?per_page=1`),
        ]);
        const comments = changesPolicy(files)
          ? await list(api, `issues/${pull.number}/comments`)
          : [];
        // 候选代码不执行。PR 修改路线图时，只把测试合并提交里的 PLAN.md 当作数据读取。
        let order = baseOrder;
        let roadmapFailure = null;
        if (changesPlan(files)) {
          try {
            const headOrder = roadmapOrder(await roadmapMarkdown(api, pull.merge_commit_sha));
            roadmapFailure = roadmapExtension(baseOrder, headOrder);
            if (!roadmapFailure) order = headOrder;
          } catch (error) {
            roadmapFailure = error.message === 'Roadmap plan IDs are missing or duplicated'
              ? error.message
              : 'The PR roadmap could not be read';
          }
        }
        const shared = open.some((other) =>
          other.number !== pull.number && other.head.sha === pull.head.sha,
        );
        const failure = shared ? 'Multiple open PRs share this head commit' : roadmapFailure ?? policyDecision({
          pull, order, merged, blockedIssues, files, comments, ownerId: repository.owner.id,
          upToDate: comparison.merge_base_commit?.sha === base,
        });
        const latest = await api(`pulls/${pull.number}`);
        if (latest.state !== 'open' || latest.head.sha !== pull.head.sha ||
            latest.base.sha !== base || latest.merge_commit_sha !== pull.merge_commit_sha) {
          console.log(`PR #${pull.number}: candidate changed; waiting for the next run`);
          continue;
        }
        await status(pull.head.sha, failure ? 'failure' : 'success',
          failure ?? 'Merge order, blockers, and policy files checked');
        console.log(`PR #${pull.number}: ${failure ?? 'merge policy passed'}`);
      } catch (error) {
        errors += 1;
        console.error(`PR #${pull.number}: ${error.message}`);
      }
    }
  }
  if (errors > 0) throw new Error('Merge policy could not verify all candidates');
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
