import { spawn } from 'node:child_process';
import { watchBundle } from '../compiler/build-bundle.mjs';
import { resolveEngineBinaryPath } from '../workspace/resolve-engine-binary.mjs';
import { resolveWorkspaceProject } from '../workspace/workspace-resolver.mjs';

function extractCliFlagValue(argv, flag) {
  const prefix = `${flag}=`;
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg.startsWith(prefix)) {
      return arg.slice(prefix.length).trim() || undefined;
    }
    if (arg === flag && i + 1 < argv.length && !argv[i + 1].startsWith('--')) {
      return argv[i + 1].trim() || undefined;
    }
  }
  return undefined;
}

const configPath = extractCliFlagValue(process.argv.slice(2), '--config');
const projectName = extractCliFlagValue(process.argv.slice(2), '--project');
const workspace = resolveWorkspaceProject({ configPath, projectName });
const watcher = watchBundle({
  cwd: workspace.workspaceRoot,
  configPath: workspace.configFile,
  projectName: workspace.projectName,
});

const resolvedEngine = resolveEngineBinaryPath({
  cwd: process.cwd(),
  workspaceRoot: workspace.workspaceRoot,
});

const engineArgs = [
  ...resolvedEngine.args,
  `--config=${workspace.configFile}`,
  `--project=${workspace.projectName}`,
  '--hmr',
];

process.stdout.write(
  `[NgDesktop Dev Server] Launching '${workspace.projectName}' via ${resolvedEngine.source} (${resolvedEngine.command})...\n`,
);
const engineProc = spawn(resolvedEngine.command, engineArgs, {
  cwd: workspace.workspaceRoot,
  stdio: 'inherit',
  env: process.env,
});

function shutdown(code = 0) {
  watcher.close();
  if (!engineProc.killed) {
    engineProc.kill('SIGTERM');
  }
  process.exit(code);
}

engineProc.on('exit', (code) => {
  watcher.close();
  process.exit(code ?? 0);
});

process.on('SIGINT', () => shutdown(0));
process.on('SIGTERM', () => shutdown(0));
