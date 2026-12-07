#!/usr/bin/env node
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { cpus, release as osRelease, type as osType, arch as osArch } from 'node:os';
import { dirname, resolve } from 'node:path';
import { performance } from 'node:perf_hooks';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { analyzeProjectPermissions } from '../packages/builders-native/src/workspace/permission-analyzer.mjs';
import { parseStylesCss } from '../packages/builders-native/src/compiler/style-compiler.mjs';
import { sortGridRows } from '../packages/grid-native/src/grid-model.ts';
import { FenwickOffsetTree } from '../packages/platform-native/src/virtualization/virtual-layout.ts';
import { LIBRARY_PACKAGES } from './packages-manifest.mjs';

const __dirname = dirname(fileURLToPath(import.meta.url));
const ROOT_DIR = resolve(__dirname, '..');

function parseArgs(argv) {
  let json = false;
  let strict = false;
  let withRust = false;
  let writeDoc = false;
  let outFile = null;

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--json') json = true;
    else if (arg === '--strict') strict = true;
    else if (arg === '--with-rust') withRust = true;
    else if (arg === '--write-doc') writeDoc = true;
    else if (arg.startsWith('--out=')) outFile = resolve(ROOT_DIR, arg.slice('--out='.length));
    else if (arg === '--out' && i + 1 < argv.length) {
      outFile = resolve(ROOT_DIR, argv[i + 1]);
      i += 1;
    }
  }
  return { json, strict, withRust, writeDoc, outFile };
}

function median(values) {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
}

function readProcVmRssMb(pid) {
  try {
    const status = readFileSync(`/proc/${pid}/status`, 'utf8');
    const match = status.match(/^VmRSS:\s+(\d+)\s+kB/m);
    if (!match) return null;
    return Number((Number(match[1]) / 1024).toFixed(2));
  } catch {
    return null;
  }
}

function readProcCpuTicks(pid) {
  try {
    const stat = readFileSync(`/proc/${pid}/stat`, 'utf8');
    const rparen = stat.lastIndexOf(')');
    if (rparen < 0) return null;
    const fields = stat
      .slice(rparen + 2)
      .trim()
      .split(/\s+/);
    // utime is field 14 (index 11 after ')'), stime is field 15 (index 12 after ')')
    const utime = Number(fields[11] ?? 0);
    const stime = Number(fields[12] ?? 0);
    return utime + stime;
  } catch {
    return null;
  }
}

function measureSecurity() {
  const apps = [
    { name: 'counter-app', root: resolve(ROOT_DIR, 'examples/counter-app/src') },
    { name: 'workbench-app', root: resolve(ROOT_DIR, 'examples/workbench-app/src') },
    { name: 'canvas-studio-app', root: resolve(ROOT_DIR, 'examples/canvas-studio-app/src') },
    { name: 'enterprise-grid-app', root: resolve(ROOT_DIR, 'examples/enterprise-grid-app/src') },
  ];

  const appReports = apps.map((app) => {
    const result = analyzeProjectPermissions(app.root, {
      mode: 'auto',
      deny: ['full-system-access'],
    });
    return {
      app: app.name,
      fullSystemAccess: Boolean(result.capabilities.fullSystemAccess),
      network: Boolean(result.capabilities.network),
      sqlite: Boolean(result.capabilities.sqlite),
      computeThreads: Boolean(result.capabilities.computeThreads),
      secureStorage: Boolean(result.capabilities.secureStorage),
      passed: !result.capabilities.fullSystemAccess,
    };
  });

  const passed = appReports.every((r) => r.passed);
  return {
    pillar: 'Security',
    passed,
    details: appReports,
    summary: `${appReports.filter((r) => r.passed).length}/${appReports.length} apps free of full-system-access`,
  };
}

function measureWeight() {
  const distTargets = [
    { name: 'ng-linux-counter', dir: resolve(ROOT_DIR, 'dist/ng-linux-counter'), budgetKb: 5120 },
    {
      name: 'ng-desktop-workbench',
      dir: resolve(ROOT_DIR, 'dist/ng-desktop-workbench'),
      budgetKb: 5120,
    },
    { name: 'ng-canvas-studio', dir: resolve(ROOT_DIR, 'dist/ng-canvas-studio'), budgetKb: 5120 },
    {
      name: 'ng-enterprise-grid',
      dir: resolve(ROOT_DIR, 'dist/ng-enterprise-grid'),
      budgetKb: 5120,
    },
  ];

  const bundles = [];
  for (const target of distTargets) {
    const bundlePath = resolve(target.dir, 'app.bundle.js');
    const ngbPath = resolve(target.dir, 'main.ngb');
    if (existsSync(bundlePath)) {
      const raw = readFileSync(bundlePath);
      const gz = gzipSync(raw);
      const rawKb = Number((raw.byteLength / 1024).toFixed(1));
      const gzKb = Number((gz.byteLength / 1024).toFixed(1));
      const ngbKb = existsSync(ngbPath) ? Number((statSync(ngbPath).size / 1024).toFixed(1)) : 0;
      bundles.push({
        name: target.name,
        rawKb,
        gzipKb: gzKb,
        ngbKb,
        budgetKb: target.budgetKb,
        passed: rawKb <= target.budgetKb,
      });
    }
  }

  const distPkgDir = resolve(ROOT_DIR, 'dist/packages');
  const packageSizesKb = {};
  if (existsSync(distPkgDir)) {
    for (const pkg of LIBRARY_PACKAGES) {
      const dir = resolve(distPkgDir, pkg.dir);
      if (existsSync(dir)) {
        let bytes = 0;
        const walk = (d) => {
          for (const entry of readdirSync(d)) {
            const p = resolve(d, entry);
            const st = statSync(p);
            if (st.isDirectory()) walk(p);
            else bytes += st.size;
          }
        };
        walk(dir);
        packageSizesKb[pkg.name] = Number((bytes / 1024).toFixed(1));
      }
    }
  }

  let releaseBinaryMb = null;
  let releaseBinaryGzipMb = null;
  const releaseBinPath = resolve(ROOT_DIR, 'target/release/ng-native-engine');
  if (existsSync(releaseBinPath)) {
    const binBuf = readFileSync(releaseBinPath);
    releaseBinaryMb = Number((binBuf.byteLength / (1024 * 1024)).toFixed(2));
    releaseBinaryGzipMb = Number((gzipSync(binBuf).byteLength / (1024 * 1024)).toFixed(2));
  }

  const passed =
    bundles.every((b) => b.passed) && (releaseBinaryMb === null || releaseBinaryMb <= 20);
  const binNote =
    releaseBinaryMb !== null
      ? ` | Engine --release: ${releaseBinaryMb} MB (${releaseBinaryGzipMb} MB gz)`
      : '';
  const summary =
    (bundles.length > 0
      ? bundles.map((b) => `${b.name}: ${b.rawKb}KB raw / ${b.gzipKb}KB gz`).join('; ')
      : 'no native dist/* bundles built yet') + binNote;

  return {
    pillar: 'App Weight',
    passed,
    bundles,
    packageSizesKb,
    releaseBinaryMb,
    releaseBinaryGzipMb,
    summary,
  };
}

function measurePerformanceAndConsumption() {
  const heapBefore = process.memoryUsage().heapUsed;

  const t0 = performance.now();
  const tree = new FenwickOffsetTree(100_000, 36);
  for (let i = 0; i < 10_000; i += 1) {
    tree.setSize((i * 7) % 100_000, 32 + (i % 40));
  }
  let offsetSink = 0;
  for (let i = 0; i < 10_000; i += 1) {
    offsetSink += tree.offsetOf((i * 9) % 100_000);
  }
  const fenwickMs = Number((performance.now() - t0).toFixed(2));

  const rows = Array.from({ length: 10_000 }, (_, i) => ({
    id: i,
    group: i % 16,
    name: `Item ${10_000 - i}`,
    score: (i * 37) % 1000,
  }));
  const columns = [
    { id: 'group', header: 'Group', accessorKey: 'group' },
    { id: 'score', header: 'Score', accessorKey: 'score' },
    { id: 'name', header: 'Name', accessorKey: 'name' },
  ];
  const t1 = performance.now();
  const sorted = sortGridRows(rows, columns, [
    { columnId: 'group', direction: 'asc' },
    { columnId: 'score', direction: 'desc' },
  ]);
  const gridSortMs = Number((performance.now() - t1).toFixed(2));

  const cssSample = `
    .card { padding: 12px; border-radius: 8px; opacity: 0.96; background: #1e293b; }
    .card:hover { opacity: 1; }
    @media (prefers-color-scheme: dark) { .card { color: #f8fafc; } }
  `;
  const t2 = performance.now();
  let ruleCount = 0;
  for (let i = 0; i < 1000; i += 1) {
    ruleCount += parseStylesCss(cssSample).length;
  }
  const cssParseMs = Number((performance.now() - t2).toFixed(2));

  const heapAfter = process.memoryUsage().heapUsed;
  const heapDeltaMb = Number(Math.max(0, (heapAfter - heapBefore) / (1024 * 1024)).toFixed(2));

  const budgets = {
    fenwickMaxMs: 250,
    gridSortMaxMs: 350,
    cssParseMaxMs: 400,
    heapDeltaMaxMb: 64,
  };

  const perfPassed =
    fenwickMs <= budgets.fenwickMaxMs &&
    gridSortMs <= budgets.gridSortMaxMs &&
    cssParseMs <= budgets.cssParseMaxMs &&
    sorted.length === 10_000 &&
    offsetSink > 0 &&
    ruleCount > 0;

  const memPassed = heapDeltaMb <= budgets.heapDeltaMaxMb;

  return {
    performance: {
      pillar: 'Performance (TS)',
      passed: perfPassed,
      fenwick100kMs: fenwickMs,
      gridSort10kMs: gridSortMs,
      cssParse1kMs: cssParseMs,
      budgets,
      summary: `Fenwick 100k: ${fenwickMs}ms | Grid sort 10k: ${gridSortMs}ms | CSS 1k: ${cssParseMs}ms`,
    },
    consumption: {
      pillar: 'Consumption (TS)',
      passed: memPassed,
      heapDeltaMb,
      budgetMb: budgets.heapDeltaMaxMb,
      summary: `Heap delta (100k Fenwick + 10k Grid): ${heapDeltaMb} MB (budget <= ${budgets.heapDeltaMaxMb} MB)`,
    },
  };
}

function measureQuality() {
  const tsconfigSrc = readFileSync(resolve(ROOT_DIR, 'tsconfig.json'), 'utf8');
  const missingInTsconfig = LIBRARY_PACKAGES.filter(
    (p) => !tsconfigSrc.includes(`"${p.name}"`),
  ).map((p) => p.name);

  const catalogSrc = readFileSync(
    resolve(ROOT_DIR, 'docs-site/src/app/data/packages-catalog.data.ts'),
    'utf8',
  );
  const missingInCatalog = LIBRARY_PACKAGES.filter((p) => !catalogSrc.includes(p.name)).map(
    (p) => p.name,
  );

  const passed = missingInTsconfig.length === 0 && missingInCatalog.length === 0;
  return {
    pillar: 'Quality & Parity',
    passed,
    packageCount: LIBRARY_PACKAGES.length,
    missingInTsconfig,
    missingInCatalog,
    summary: `${LIBRARY_PACKAGES.length} canonical packages aligned across manifest, tsconfig, and docs catalog`,
  };
}

async function runSingleEngineSession(binPath, configPath, measureIdleAndIpc) {
  return new Promise((resolvePromise, rejectPromise) => {
    const startMs = performance.now();
    const child = spawn(binPath, ['--headless', '--test-ipc=stdio', '--config', configPath], {
      cwd: ROOT_DIR,
      stdio: ['pipe', 'pipe', 'pipe'],
    });

    const timeout = setTimeout(() => {
      child.kill('SIGKILL');
      rejectPromise(new Error('Engine benchmark session timed out'));
    }, 15_000);

    const rl = createInterface({ input: child.stdout });
    let phase = 'banner';
    let coldStartMs = 0;
    let ipcCount = 0;
    let ipcStartMs = 0;
    let ipcAvgMs = null;
    let rssMb = null;
    let idleCpuPct = null;

    const finish = () => {
      try {
        child.stdin.write('{"cmd":"quit"}\n');
      } catch {
        // ignore if already closing
      }
    };

    rl.on('line', async (line) => {
      const trimmed = line.trim();
      if (!trimmed) return;

      if (phase === 'banner') {
        coldStartMs = Number((performance.now() - startMs).toFixed(2));
        if (!measureIdleAndIpc) {
          phase = 'quit';
          finish();
          return;
        }
        rssMb = readProcVmRssMb(child.pid);
        const ticks0 = readProcCpuTicks(child.pid);
        const idleStart = performance.now();
        await new Promise((r) => setTimeout(r, 500));
        const ticks1 = readProcCpuTicks(child.pid);
        const idleElapsedSec = (performance.now() - idleStart) / 1000;
        if (ticks0 !== null && ticks1 !== null && idleElapsedSec > 0) {
          // Linux USER_HZ is typically 100 ticks/sec
          const cpuSec = (ticks1 - ticks0) / 100;
          idleCpuPct = Number(Math.max(0, (cpuSec / idleElapsedSec) * 100).toFixed(2));
        }

        phase = 'ipc';
        ipcStartMs = performance.now();
        child.stdin.write('{"cmd":"eval","code":"1+1"}\n');
        return;
      }

      if (phase === 'ipc') {
        ipcCount += 1;
        if (ipcCount < 50) {
          child.stdin.write('{"cmd":"eval","code":"1+1"}\n');
        } else {
          ipcAvgMs = Number(((performance.now() - ipcStartMs) / 50).toFixed(3));
          phase = 'quit';
          finish();
        }
      }
    });

    child.on('exit', () => {
      clearTimeout(timeout);
      rl.close();
      resolvePromise({ coldStartMs, rssMb, idleCpuPct, ipcAvgMs });
    });

    child.on('error', (err) => {
      clearTimeout(timeout);
      rl.close();
      rejectPromise(err);
    });
  });
}

async function measureLiveReleaseProcess() {
  const binPath = resolve(ROOT_DIR, 'target/release/ng-native-engine');
  const configPath = resolve(ROOT_DIR, 'dist/ng-linux-counter/ng-desktop.runtime.json');
  if (!existsSync(binPath) || !existsSync(configPath)) {
    return {
      pillar: 'Live Release Process (Pokédex)',
      passed: true,
      skipped: true,
      summary:
        'skipped (missing target/release/ng-native-engine or dist/ng-linux-counter/ng-desktop.runtime.json)',
    };
  }

  const coldStarts = [];
  let rssMb = null;
  let idleCpuPct = null;
  let ipcAvgMs = null;

  for (let i = 0; i < 3; i += 1) {
    const res = await runSingleEngineSession(binPath, configPath, i === 2);
    coldStarts.push(res.coldStartMs);
    if (i === 2) {
      rssMb = res.rssMb;
      idleCpuPct = res.idleCpuPct;
      ipcAvgMs = res.ipcAvgMs;
    }
  }

  const coldStartMedianMs = Number(median(coldStarts).toFixed(2));
  const passed =
    coldStartMedianMs <= 1000 &&
    (rssMb === null || rssMb <= 128) &&
    (idleCpuPct === null || idleCpuPct <= 5.0);

  return {
    pillar: 'Live Release Process (Pokédex)',
    passed,
    coldStartRunsMs: coldStarts,
    coldStartMedianMs,
    rssMb,
    idleCpuPct,
    ipcAvgMs,
    summary: `Cold start median: ${coldStartMedianMs}ms | Live VmRSS: ${rssMb ?? 'n/a'} MB | Idle CPU: ${idleCpuPct ?? 'n/a'}% | IPC eval: ${ipcAvgMs ?? 'n/a'}ms`,
  };
}

function runRustBenchmarks() {
  const res = spawnSync(
    'cargo',
    ['test', '--release', '--test', 'test_benchmarks', '--', '--nocapture', '--test-threads=1'],
    { cwd: ROOT_DIR, encoding: 'utf8' },
  );
  const output = (res.stdout || '') + (res.stderr || '');
  const line = output.split('\n').find((l) => l.includes('[Bench Rust]')) ?? '';
  const metrics = {};
  for (const token of line.split(/\s+/)) {
    const eq = token.indexOf('=');
    if (eq > 0) {
      metrics[token.slice(0, eq)] = token.slice(eq + 1);
    }
  }

  return {
    pillar: 'Rust Engine Benchmarks (--release)',
    passed: res.status === 0,
    exitCode: res.status,
    metrics,
    output,
    summary:
      res.status === 0
        ? `Arena 10k: ${metrics['arena_10k_ms'] ?? '?'}ms | Codec 10k: ${metrics['codec_10k_ms'] ?? '?'}ms | Canvas2D 5k: ${metrics['canvas2d_5k_ms'] ?? '?'}ms | GPU 1k: ${metrics['canvas_gpu_1k_ms'] ?? '?'}ms | SQLite 1k: ${metrics['sqlite_1k_ms'] ?? '?'}ms | VmRSS: ${metrics['vm_rss_kb'] ?? '?'}KB`
        : 'Rust --release benchmark suite failed',
  };
}

function renderBenchmarksMarkdown(report) {
  const cpuList = cpus();
  const cpuModel = cpuList[0]?.model?.trim() || 'Unknown CPU';
  const rustVer = spawnSync('rustc', ['--version'], { encoding: 'utf8' }).stdout?.trim() || 'rustc';
  const weight = report.sections.find((s) => s.pillar === 'App Weight');
  const perf = report.sections.find((s) => s.pillar === 'Performance (TS)');
  const mem = report.sections.find((s) => s.pillar === 'Consumption (TS)');
  const sec = report.sections.find((s) => s.pillar === 'Security');
  const qual = report.sections.find((s) => s.pillar === 'Quality & Parity');
  const live = report.sections.find((s) => s.pillar === 'Live Release Process (Pokédex)');
  const rust = report.sections.find((s) => s.pillar === 'Rust Engine Benchmarks (--release)');

  const bundleRows = (weight?.bundles ?? [])
    .map(
      (b) =>
        `| \`${b.name}\` | ${b.rawKb} KB | ${b.gzipKb} KB | ${b.ngbKb} KB | <= ${b.budgetKb} KB | ${b.passed ? 'PASS' : 'FAIL'} |`,
    )
    .join('\n');

  const rm = rust?.metrics ?? {};

  return `# ng-desktop-engine — Reproducible Benchmark & Validation Scorecard

> Generated automatically by \`pnpm run bench:doc\` (\`scripts/run-benchmarks.mjs --with-rust --strict --write-doc\`).

## Environment

- **Date (UTC):** \`${report.timestamp}\`
- **OS / Arch:** \`${osType()} ${osRelease()} (${osArch()})\`
- **CPU:** \`${cpuModel}\` (${cpuList.length} logical cores)
- **Node.js:** \`${process.version}\`
- **Rust:** \`${rustVer}\` (\`--release\` profile)

---

## 1. Binary & App Weight

- **Rust Engine Binary (\`target/release/ng-native-engine\`):** \`${weight?.releaseBinaryMb ?? 'n/a'} MB\` raw (\`${weight?.releaseBinaryGzipMb ?? 'n/a'} MB\` gzipped)

| App Bundle | \`app.bundle.js\` (Raw) | \`app.bundle.js\` (Gzip) | \`main.ngb\` | Budget (Raw) | Status |
| :--- | ---: | ---: | ---: | ---: | :---: |
${bundleRows}

---

## 2. Live \`--release\` Process Metrics (Booted Angular Ivy Pokédex)

Measured by spawning \`target/release/ng-native-engine --headless --test-ipc=stdio --config dist/ng-linux-counter/ng-desktop.runtime.json\`:

| Metric | Measured Value | Budget | Status |
| :--- | ---: | ---: | :---: |
| **Cold Start (3-run median)** | \`${live?.coldStartMedianMs ?? 'n/a'} ms\` (runs: ${(live?.coldStartRunsMs ?? []).join(', ')} ms) | <= 1000 ms | ${live?.passed ? 'PASS' : 'FAIL'} |
| **Live Process Memory (\`VmRSS\`)** | \`${live?.rssMb ?? 'n/a'} MB\` | <= 128 MB | ${live?.passed ? 'PASS' : 'FAIL'} |
| **Idle CPU Usage (500ms quiet window)** | \`${live?.idleCpuPct ?? 'n/a'}%\` | <= 5.0% | ${live?.passed ? 'PASS' : 'FAIL'} |
| **Stdio IPC \`eval\` Latency (50-call avg)** | \`${live?.ipcAvgMs ?? 'n/a'} ms/op\` | — | INFO |

---

## 3. Rust Core Engine Throughput (\`cargo test --release --test test_benchmarks\`)

| Subsystem Benchmark | Measured Time / Value | Budget | Status |
| :--- | ---: | ---: | :---: |
| \`Arena\` 10,000 widget inserts + borrow-checked lookups | \`${rm['arena_10k_ms'] ?? 'n/a'} ms\` | < 200 ms | ${rust?.passed ? 'PASS' : 'FAIL'} |
| \`BinaryOpCodec\` 10,000 WireOps encode + decode | \`${rm['codec_10k_ms'] ?? 'n/a'} ms\` (${rm['codec_bytes'] ?? '?'} bytes) | < 250 ms | ${rust?.passed ? 'PASS' : 'FAIL'} |
| \`parse_canvas_commands\` 5,000 2D vector draw ops | \`${rm['canvas2d_5k_ms'] ?? 'n/a'} ms\` | < 250 ms | ${rust?.passed ? 'PASS' : 'FAIL'} |
| \`parse_gpu_commands\` 1,000 WGSL GPU draw ops | \`${rm['canvas_gpu_1k_ms'] ?? 'n/a'} ms\` | < 200 ms | ${rust?.passed ? 'PASS' : 'FAIL'} |
| \`NativeSqliteDatabase\` 1,000 transactional inserts + \`COUNT(*)\` | \`${rm['sqlite_1k_ms'] ?? 'n/a'} ms\` | — | ${rust?.passed ? 'PASS' : 'FAIL'} |
| \`AppPermissions\` 100,000 scoped network/FS checks | \`${rm['security_100k_ms'] ?? 'n/a'} ms\` | — | ${rust?.passed ? 'PASS' : 'FAIL'} |
| Test Runner \`VmRSS\` | \`${rm['vm_rss_kb'] ?? 'n/a'} KB\` | — | INFO |

---

## 4. TypeScript / Angular Framework Throughput & Heap Consumption

| Benchmark | Measured Value | Budget | Status |
| :--- | ---: | ---: | :---: |
| \`FenwickOffsetTree\` 100k rows + 10k \`setSize\` + 10k \`offsetOf\` | \`${perf?.fenwick100kMs ?? 'n/a'} ms\` | <= ${perf?.budgets?.fenwickMaxMs ?? 250} ms | ${perf?.passed ? 'PASS' : 'FAIL'} |
| \`sortGridRows\` 10,000 rows multi-column stable sort | \`${perf?.gridSort10kMs ?? 'n/a'} ms\` | <= ${perf?.budgets?.gridSortMaxMs ?? 350} ms | ${perf?.passed ? 'PASS' : 'FAIL'} |
| \`parseStylesCss\` 1,000 CSS + \`@media\` parses | \`${perf?.cssParse1kMs ?? 'n/a'} ms\` | <= ${perf?.budgets?.cssParseMaxMs ?? 400} ms | ${perf?.passed ? 'PASS' : 'FAIL'} |
| V8 Heap Delta (100k Fenwick + 10k Grid) | \`${mem?.heapDeltaMb ?? 'n/a'} MB\` | <= ${mem?.budgetMb ?? 64} MB | ${mem?.passed ? 'PASS' : 'FAIL'} |

---

## 5. Security & Quality Parity

- **Static Permission Analysis (\`analyzeProjectPermissions\`):** ${sec?.summary} (${sec?.passed ? 'PASS' : 'FAIL'})
- **Monorepo Package Parity (\`scripts/packages-manifest.mjs\`):** ${qual?.summary} (${qual?.passed ? 'PASS' : 'FAIL'})

## Reproducing Locally

\`\`\`bash
pnpm run build
cargo build --release
pnpm run bench:full
\`\`\`
`;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const security = measureSecurity();
  const weight = measureWeight();
  const { performance: perf, consumption } = measurePerformanceAndConsumption();
  const quality = measureQuality();
  const sections = [security, weight, perf, consumption, quality];
  if (args.withRust) {
    sections.push(await measureLiveReleaseProcess());
    sections.push(runRustBenchmarks());
  }

  const allPassed = sections.every((s) => s.passed);
  const report = {
    timestamp: new Date().toISOString(),
    allPassed,
    sections,
  };

  if (args.outFile) {
    writeFileSync(args.outFile, JSON.stringify(report, null, 2) + '\n', 'utf8');
  }
  if (args.writeDoc) {
    writeFileSync(
      resolve(ROOT_DIR, 'docs/BENCHMARKS.md'),
      renderBenchmarksMarkdown(report),
      'utf8',
    );
  }

  if (args.json) {
    process.stdout.write(JSON.stringify(report, null, 2) + '\n');
  } else {
    console.log('\n=== ng-native-engine Multi-Dimensional Validation & Benchmark Scorecard ===');
    for (const section of sections) {
      const badge = section.passed ? 'PASS' : 'FAIL';
      console.log(`[${badge}] ${section.pillar}: ${section.summary}`);
    }
    console.log(`Overall: ${allPassed ? 'ALL BUDGETS PASSED' : 'BUDGET VIOLATION'}\n`);
  }

  if (args.strict && !allPassed) {
    process.exit(1);
  }
}

await main();
