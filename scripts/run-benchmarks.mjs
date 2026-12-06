#!/usr/bin/env node
import { spawnSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { analyzeProjectPermissions } from '../packages/builders-native/src/permission-analyzer.mjs';
import { parseStylesCss } from '../packages/builders-native/src/style-compiler.mjs';
import { sortGridRows } from '../packages/grid-native/src/grid-model.ts';
import { FenwickOffsetTree } from '../packages/platform-native/src/virtual-layout.ts';
import { LIBRARY_PACKAGES } from './packages-manifest.mjs';

const __dirname = dirname(fileURLToPath(import.meta.url));
const ROOT_DIR = resolve(__dirname, '..');

function parseArgs(argv) {
  let json = false;
  let strict = false;
  let withRust = false;
  let outFile = null;

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--json') json = true;
    else if (arg === '--strict') strict = true;
    else if (arg === '--with-rust') withRust = true;
    else if (arg.startsWith('--out=')) outFile = resolve(ROOT_DIR, arg.slice('--out='.length));
    else if (arg === '--out' && i + 1 < argv.length) {
      outFile = resolve(ROOT_DIR, argv[i + 1]);
      i += 1;
    }
  }
  return { json, strict, withRust, outFile };
}

function measureSecurity() {
  const apps = [
    { name: 'counter-app', root: resolve(ROOT_DIR, 'examples/counter-app/src') },
    { name: 'workbench-app', root: resolve(ROOT_DIR, 'examples/workbench-app/src') },
    { name: 'canvas-studio-app', root: resolve(ROOT_DIR, 'examples/canvas-studio-app/src') },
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

  let rustBinaryMb = null;
  for (const candidate of [
    resolve(ROOT_DIR, 'target/release/ng-native-engine'),
    resolve(ROOT_DIR, 'target/debug/ng-native-engine'),
  ]) {
    if (existsSync(candidate)) {
      rustBinaryMb = Number((statSync(candidate).size / (1024 * 1024)).toFixed(2));
      break;
    }
  }

  const passed = bundles.every((b) => b.passed);
  const summary =
    bundles.length > 0
      ? bundles.map((b) => `${b.name}: ${b.rawKb}KB raw / ${b.gzipKb}KB gz`).join('; ')
      : 'no native dist/* bundles built yet (run pnpm run build)';

  return {
    pillar: 'App Weight',
    passed,
    bundles,
    packageSizesKb,
    rustBinaryMb,
    summary,
  };
}

function measurePerformanceAndConsumption() {
  const heapBefore = process.memoryUsage().heapUsed;

  // 1. FenwickOffsetTree 100k rows + 10k updates + 10k offset lookups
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

  // 2. 10k-row multi-column sortGridRows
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

  // 3. CSS compiler throughput (1,000 parses)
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

function runRustBenchmarks() {
  const res = spawnSync(
    'cargo',
    ['test', '--test', 'test_benchmarks', '--', '--nocapture', '--test-threads=1'],
    { cwd: ROOT_DIR, encoding: 'utf8' },
  );
  return {
    pillar: 'Rust Engine Benchmarks',
    passed: res.status === 0,
    exitCode: res.status,
    output: (res.stdout || '') + (res.stderr || ''),
    summary:
      res.status === 0
        ? 'Rust Arena/Codec/Canvas/Permissions/VmRSS checks passed'
        : 'Rust benchmark suite failed',
  };
}

const args = parseArgs(process.argv.slice(2));
const security = measureSecurity();
const weight = measureWeight();
const { performance: perf, consumption } = measurePerformanceAndConsumption();
const quality = measureQuality();
const sections = [security, weight, perf, consumption, quality];
if (args.withRust) {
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

if (args.json) {
  process.stdout.write(JSON.stringify(report, null, 2) + '\n');
} else {
  console.log('\n=== ng-native-engine Multi-Dimensional Validation & Benchmark Scorecard ===');
  for (const section of sections) {
    const badge = section.passed ? 'PASS' : 'FAIL';
    console.log(`[${badge}] ${section.pillar}: ${section.summary}`);
  }
  if (args.withRust) {
    const rustSection = sections.at(-1);
    const benchLines = (rustSection?.output ?? '')
      .split('\n')
      .filter((line) => line.includes('[Bench Rust]'));
    for (const line of benchLines) {
      console.log(`  ${line}`);
    }
  }
  console.log(`Overall: ${allPassed ? 'ALL BUDGETS PASSED' : 'BUDGET VIOLATION'}\n`);
}

if (args.strict && !allPassed) {
  process.exit(1);
}
