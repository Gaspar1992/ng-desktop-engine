import { execFileSync } from 'node:child_process';
import {
  copyFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { ENGINE_BINARY_PACKAGES } from '../packages/builders-native/src/workspace/resolve-engine-binary.mjs';
import { LIBRARY_PACKAGES } from './packages-manifest.mjs';

const __dirname = dirname(fileURLToPath(import.meta.url));
const ROOT_DIR = resolve(__dirname, '..');
const DIST_PACKAGES_DIR = resolve(ROOT_DIR, 'dist/packages');
const TMP_TSC_DIR = resolve(ROOT_DIR, 'out-tsc/packages');
const REPO_URL = 'git+https://github.com/Gaspar1992/ng-desktop-engine.git';
const HOMEPAGE_URL = 'https://github.com/Gaspar1992/ng-desktop-engine';
const BUGS_URL = 'https://github.com/Gaspar1992/ng-desktop-engine/issues';

const PACKAGE_ORDER = LIBRARY_PACKAGES;

function rewriteRelativeEsmImports(dirPath) {
  for (const entry of readdirSync(dirPath)) {
    const full = resolve(dirPath, entry);
    const stat = statSync(full);
    if (stat.isDirectory()) {
      rewriteRelativeEsmImports(full);
      continue;
    }
    if (!entry.endsWith('.js')) continue;

    const original = readFileSync(full, 'utf8');
    const rewritten = original.replace(
      /(\b(?:from|import)\s*['"])(\.\.?\/[^'"]+)(['"])/g,
      (match, prefix, spec, suffix) => {
        if (
          spec.endsWith('.js') ||
          spec.endsWith('.mjs') ||
          spec.endsWith('.cjs') ||
          spec.endsWith('.json')
        ) {
          return match;
        }
        return `${prefix}${spec}.js${suffix}`;
      },
    );
    if (rewritten !== original) {
      writeFileSync(full, rewritten, 'utf8');
    }
  }
}

function resolveTargetVersion(defaultVersion) {
  const prefix = '--version=';
  for (let i = 0; i < process.argv.length; i += 1) {
    const arg = process.argv[i];
    if (arg.startsWith(prefix)) {
      const val = arg.slice(prefix.length).trim();
      if (val) return val;
    } else if (arg === '--version' && i + 1 < process.argv.length) {
      const val = process.argv[i + 1].trim();
      if (val) return val;
    }
  }
  const envVer = process.env['NG_DESKTOP_APP_VERSION']?.trim();
  return envVer || defaultVersion;
}

function generatePackageReadme(npmName, description, pkgDir) {
  return [
    `# ${npmName}`,
    '',
    description,
    '',
    'Part of **[NgDesktop Engine](https://github.com/Gaspar1992/ng-desktop-engine)** — Native desktop rendering engine for Angular 22+ (`GTK4`, `WinUI 3`, `AppKit`).',
    '',
    '## Installation',
    '',
    '```bash',
    `pnpm add ${npmName}`,
    '```',
    '',
    `- Repository path: \`packages/${pkgDir}\``,
    `- Documentation & Ecosystem Guide: ${HOMEPAGE_URL}/blob/main/docs/ECOSYSTEM_COMPATIBILITY.md`,
    '',
  ].join('\n');
}

function buildSinglePackage(pkgConfig, builtPackages) {
  const pkgSrcRoot = resolve(ROOT_DIR, 'packages', pkgConfig.dir);
  const pkgOutDir = resolve(DIST_PACKAGES_DIR, pkgConfig.dir);
  const fesmOutDir = resolve(pkgOutDir, 'fesm2022');
  const tscWorkDir = resolve(TMP_TSC_DIR, pkgConfig.dir);

  rmSync(pkgOutDir, { recursive: true, force: true });
  rmSync(tscWorkDir, { recursive: true, force: true });
  mkdirSync(fesmOutDir, { recursive: true });
  mkdirSync(tscWorkDir, { recursive: true });

  const pathMappings = {};
  for (const built of builtPackages) {
    pathMappings[built.npmName] = [resolve(built.outDir, 'fesm2022/index.d.ts')];
  }

  const tsconfig = {
    extends: resolve(ROOT_DIR, 'tsconfig.lib.json'),
    compilerOptions: {
      rootDir: resolve(pkgSrcRoot, 'src'),
      outDir: fesmOutDir,
      paths: pathMappings,
      ...(pkgConfig.compiler === 'tsc' ? { types: ['node'] } : {}),
    },
    files: [resolve(pkgSrcRoot, 'src/index.ts')],
  };

  const tsconfigPath = resolve(tscWorkDir, 'tsconfig.json');
  writeFileSync(tsconfigPath, `${JSON.stringify(tsconfig, null, 2)}\n`, 'utf8');

  const compilerEntry =
    pkgConfig.compiler === 'ngc'
      ? resolve(ROOT_DIR, 'node_modules/@angular/compiler-cli/bundles/src/bin/ngc.js')
      : resolve(ROOT_DIR, 'node_modules/typescript/bin/tsc');
  execFileSync(process.execPath, [compilerEntry, '-p', tsconfigPath], {
    cwd: ROOT_DIR,
    stdio: 'inherit',
  });

  if (pkgConfig.dir === 'builders-native') {
    const srcDir = resolve(pkgSrcRoot, 'src');
    const copyRuntimeModules = (fromDir, toDir) => {
      mkdirSync(toDir, { recursive: true });
      for (const entry of readdirSync(fromDir, { withFileTypes: true })) {
        const fromPath = resolve(fromDir, entry.name);
        const toPath = resolve(toDir, entry.name);
        if (entry.isDirectory()) {
          copyRuntimeModules(fromPath, toPath);
        } else if (entry.name.endsWith('.mjs') || entry.name.endsWith('.d.mts')) {
          copyFileSync(fromPath, toPath);
        }
      }
    };
    copyRuntimeModules(srcDir, fesmOutDir);
    for (const extraDir of ['schema', 'bin', 'schematics']) {
      const from = resolve(pkgSrcRoot, extraDir);
      if (existsSync(from)) {
        cpSync(from, resolve(pkgOutDir, extraDir), { recursive: true });
      }
    }
    const buildersJson = resolve(pkgSrcRoot, 'builders.json');
    if (existsSync(buildersJson)) {
      copyFileSync(buildersJson, resolve(pkgOutDir, 'builders.json'));
    }
  }

  rewriteRelativeEsmImports(fesmOutDir);

  const rawPkg = JSON.parse(readFileSync(resolve(pkgSrcRoot, 'package.json'), 'utf8'));
  const resolvedVersion = resolveTargetVersion(rawPkg.version);
  const exportsMap = {
    '.': {
      types: './fesm2022/index.d.ts',
      default: './fesm2022/index.js',
    },
    './package.json': {
      default: './package.json',
    },
  };
  if (pkgConfig.dir === 'builders-native') {
    exportsMap['./schema/*'] = { default: './schema/*' };
    exportsMap['./schematics'] = { default: './schematics/collection.json' };
    exportsMap['./builders'] = { default: './builders.json' };
    exportsMap['./eslint'] = {
      types: './fesm2022/lint/eslint-plugin.d.mts',
      default: './fesm2022/lint/eslint-plugin.mjs',
    };
    exportsMap['./oxlint'] = {
      types: './fesm2022/lint/eslint-plugin.d.mts',
      default: './fesm2022/lint/eslint-plugin.mjs',
    };
  }

  const optionalEngineDeps = {};
  if (pkgConfig.dir === 'builders-native') {
    for (const meta of Object.values(ENGINE_BINARY_PACKAGES)) {
      optionalEngineDeps[meta.pkgName] = resolvedVersion;
    }
  }

  const description = rawPkg.description ?? `${rawPkg.name} for Angular Desktop Engine`;
  const filesList =
    pkgConfig.dir === 'builders-native'
      ? ['fesm2022', 'bin', 'builders.json', 'schema', 'schematics', 'README.md', 'LICENSE']
      : ['fesm2022', 'README.md', 'LICENSE'];

  // Source maps are not published (no .ts sources shipped). `files` negation is what npm
  // actually honors at the package root; .npmignore is kept as explicit documentation.
  filesList.push('!**/*.map');
  writeFileSync(resolve(pkgOutDir, '.npmignore'), '*.map\n**/*.map\n', 'utf8');

  const apfPkg = {
    name: rawPkg.name,
    version: resolvedVersion,
    description,
    license: 'MIT',
    keywords: ['angular', 'angular22', 'desktop', 'native', 'gtk4', 'winui3', 'appkit', 'rust'],
    homepage: HOMEPAGE_URL,
    bugs: { url: BUGS_URL },
    repository: {
      type: 'git',
      url: REPO_URL,
      directory: `packages/${pkgConfig.dir}`,
    },
    publishConfig: {
      access: 'public',
    },
    type: 'module',
    sideEffects: false,
    files: filesList,
    main: './fesm2022/index.js',
    module: './fesm2022/index.js',
    types: './fesm2022/index.d.ts',
    exports: exportsMap,
    ...(pkgConfig.dir === 'builders-native' ? { builders: './builders.json' } : {}),
    ...(rawPkg.bin ? { bin: rawPkg.bin } : {}),
    ...(rawPkg.schematics ? { schematics: rawPkg.schematics } : {}),
    ...(rawPkg.peerDependencies ? { peerDependencies: rawPkg.peerDependencies } : {}),
    ...(pkgConfig.dir === 'builders-native'
      ? {
          dependencies: {
            '@angular/compiler': '>=22.0.0',
            esbuild: '>=0.24.0',
            'oxc-parser': '>=0.159.0',
            postcss: '>=8.5.0',
            ...rawPkg.dependencies,
          },
          optionalDependencies: optionalEngineDeps,
        }
      : rawPkg.dependencies
        ? { dependencies: rawPkg.dependencies }
        : {}),
  };

  writeFileSync(resolve(pkgOutDir, 'package.json'), `${JSON.stringify(apfPkg, null, 2)}\n`, 'utf8');

  const pkgReadmeSrc = resolve(pkgSrcRoot, 'README.md');
  const readmeOut = resolve(pkgOutDir, 'README.md');
  if (existsSync(pkgReadmeSrc)) {
    copyFileSync(pkgReadmeSrc, readmeOut);
  } else {
    writeFileSync(
      readmeOut,
      generatePackageReadme(rawPkg.name, description, pkgConfig.dir),
      'utf8',
    );
  }

  const licensePath = resolve(ROOT_DIR, 'LICENSE');
  if (existsSync(licensePath)) {
    copyFileSync(licensePath, resolve(pkgOutDir, 'LICENSE'));
  }

  builtPackages.push({ npmName: rawPkg.name, outDir: pkgOutDir });
  process.stdout.write(`[APF Build] Built ${rawPkg.name}@${resolvedVersion} -> ${pkgOutDir}\n`);
}

function main() {
  mkdirSync(DIST_PACKAGES_DIR, { recursive: true });
  const builtPackages = [];
  for (const pkg of PACKAGE_ORDER) {
    buildSinglePackage(pkg, builtPackages);
  }
  process.stdout.write(
    `[APF Build] Successfully compiled ${builtPackages.length} @ng-desktop/* packages.\n`,
  );
}

main();
