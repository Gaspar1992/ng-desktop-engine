import { Component } from '@angular/core';
import { RouterLink } from '@angular/router';
import { DocsCodeBlockComponent } from '../shared/docs-code-block.component';

@Component({
  selector: 'docs-getting-started-page',
  imports: [RouterLink, DocsCodeBlockComponent],
  template: `
    <div class="docs-container guide-shell">
      <header class="page-head">
        <span class="eyebrow">Quickstart Guide</span>
        <h1>Getting Started with ng-desktop-engine</h1>
        <p>
          Create a native Linux, Windows, or macOS desktop app from any Angular 22+ workspace in
          five small steps.
        </p>
      </header>

      <section class="card step-card">
        <h2>1. Prerequisites</h2>
        <ul class="req-list">
          <li><strong>Node.js 24+</strong> &amp; Angular CLI 22+ (with pnpm or npm).</li>
          <li>
            <strong>OS Desktop Libraries (Linux runtime / local dev):</strong> GTK4 &amp; Libadwaita
            development headers (Windows Win32/WinUI and macOS AppKit use built-in OS libraries).
          </li>
          <li>
            <strong>Prebuilt Engine Binaries:</strong> automatically installed via
            <code>optionalDependencies</code> on Linux (<code>engine-linux-x64-gnu</code> /
            <code>arm64-gnu</code>), Windows (<code>engine-win32-x64-msvc</code>), and macOS (<code
              >engine-darwin-arm64</code
            >
            / <code>x64</code>) — zero Rust toolchain needed for normal Angular builds.
          </li>
        </ul>
      </section>

      <section class="card step-card">
        <h2>2. Scaffold an Existing Angular Workspace</h2>
        <p>
          Run <code>ng add &#64;ng-desktop/builders</code> inside any Angular CLI workspace. It adds
          the <code>"native"</code> architect target to <code>angular.json</code> without breaking
          existing web builds.
        </p>
        <docs-code-block
          [code]="scaffoldCmd"
          ariaLabel="Scaffold Angular workspace CLI commands"
          [copyable]="true"
          copyLabel="Copy scaffold CLI commands"
        />
      </section>

      <section class="card step-card">
        <h2>3. Configure Native Bootstrap</h2>
        <p>
          Swap <code>bootstrapApplication</code> for <code>bootstrapNativeApplication</code> in
          <code>src/main.ts</code> and register <code>provideNativePlatform()</code> along with
          optional router, forms, HTTP, desktop, and SQLite server providers. In standalone
          components, import only the granular <code>Ng*</code> directives you use (such as
          <code>NgWindow</code>, <code>NgBox</code>, <code>NgLabel</code>, and
          <code>NgButton</code>) — or <code>NATIVE_UI_DIRECTIVES</code> as a convenience bundle.
        </p>
        <docs-code-block
          [code]="bootstrapSnippet"
          ariaLabel="Native bootstrap main.ts snippet"
          [copyable]="true"
          copyLabel="Copy native bootstrap main.ts snippet"
        />
        <docs-code-block
          [code]="granularComponentSnippet"
          ariaLabel="Granular standalone component snippet"
          [copyable]="true"
          copyLabel="Copy granular standalone component snippet"
        />
      </section>

      <section class="card step-card">
        <h2>4. Build, Run &amp; Package OS Installers</h2>
        <docs-code-block
          [code]="cliCommands"
          ariaLabel="Build, run, and package CLI commands"
          [copyable]="true"
          copyLabel="Copy build, run, and package CLI commands"
        />
      </section>

      <section class="card step-card">
        <h2>5. Enable Native ESLint &amp; Oxlint Rules</h2>
        <p>
          Standard HTML ergonomics (<code>&lt;input type="checkbox|range|switch"&gt;</code>,
          <code>display: grid</code>, <code>overflow: auto</code>, and inline
          <code>&lt;strong&gt;</code>/<code>&lt;em&gt;</code>/<code>&lt;code&gt;</code>) compile
          automatically. Wire <code>&#64;ng-desktop/builders/eslint</code> and
          <code>&#64;ng-desktop/builders/oxlint</code> to flag unsupported tags
          (<code>&lt;svg&gt;</code>, <code>&lt;iframe&gt;</code>), attributes
          (<code>[innerHTML]</code>, <code>&lt;input type="file"&gt;</code>), and browser globals
          (<code>localStorage</code>, <code>document.*</code>) with exact native replacements.
        </p>
        <docs-code-block
          [code]="lintSnippet"
          ariaLabel="Native ESLint and Oxlint configuration snippet"
          [copyable]="true"
          copyLabel="Copy native ESLint and Oxlint configuration"
        />
        <div class="next-links">
          <a routerLink="/widgets" class="btn btn-primary">Browse 30 Primitives</a>
          <a routerLink="/architecture" class="btn">Read Architecture</a>
          <a routerLink="/showcase/pokedex" class="btn">Inspect Pokédex Case Study</a>
        </div>
      </section>
    </div>
  `,
  styles: `
    .guide-shell {
      display: grid;
      gap: 1.5rem;
    }

    .page-head {
      display: grid;
      gap: 0.55rem;
      justify-items: start;
    }

    .page-head h1 {
      margin: 0;
      font-size: clamp(1.85rem, 3.2vw, 2.5rem);
    }

    .page-head p {
      margin: 0;
      color: var(--text-muted);
      max-width: 66ch;
    }

    .step-card {
      display: grid;
      gap: 0.85rem;
    }

    .step-card h2,
    .step-card p {
      margin: 0;
    }

    .req-list {
      margin: 0;
      padding-left: 1.25rem;
      display: grid;
      gap: 0.45rem;
    }

    .next-links {
      display: flex;
      flex-wrap: wrap;
      gap: 0.75rem;
      margin-top: 0.35rem;
    }
  `,
})
export class GettingStartedPage {
  readonly scaffoldCmd = `ng new my-desktop-app --minimal
cd my-desktop-app
ng add @ng-desktop/builders`;

  readonly bootstrapSnippet = `// src/main.ts
import { bootstrapNativeApplication, provideNativePlatform } from '@ng-desktop/platform';
import { provideNativeRouter } from '@ng-desktop/router';
import { provideNativeHttpClient } from '@ng-desktop/http';
import { App } from './app/app';
import { routes } from './app/app.routes';

bootstrapNativeApplication(App, {
  providers: [
    provideNativePlatform(),
    provideNativeRouter(routes),
    provideNativeHttpClient(),
  ],
});`;

  readonly granularComponentSnippet = `// src/app/app.ts — tree-shakeable granular Ng* imports
import { Component, signal } from '@angular/core';
import { NgBox, NgButton, NgLabel, NgWindow } from '@ng-desktop/platform';

@Component({
  selector: 'app-root',
  imports: [NgWindow, NgBox, NgLabel, NgButton],
  template: \`
    <ng-window title="Desktop App" [width]="960" [height]="640">
      <ng-box orientation="vertical" [spacing]="12">
        <ng-label [text]="'Count: ' + count()"></ng-label>
        <ng-button label="Increment" (click)="count.update(n => n + 1)"></ng-button>
      </ng-box>
    </ng-window>
  \`,
})
export class App {
  readonly count = signal(0);
}`;

  readonly cliCommands = `# Build Angular app, .ngb bundle, and server routes
ng build && pnpm exec ng-desktop build

# Inspect sandbox capabilities inferred from app usage
pnpm exec ng-desktop permissions

# Launch native window locally
pnpm exec ng-desktop run

# Package OS installers
pnpm exec ng-desktop package --installer=deb   # or appimage | flatpak | msix | dmg`;

  readonly lintSnippet = `// eslint.config.js (ESLint Flat Config)
import { createNativeEslintConfig } from '@ng-desktop/builders/eslint';

export default [
  ...createNativeEslintConfig({
    tsFiles: ['src/**/*.ts'],
    htmlFiles: ['src/**/*.html'],
  }),
];

// .oxlintrc.json (Oxlint jsPlugins)
{
  "jsPlugins": [{ "name": "ng-desktop", "specifier": "@ng-desktop/builders/oxlint" }],
  "rules": {
    "ng-desktop/no-browser-only-globals": "error",
    "ng-desktop/no-unsupported-html-tag": "error",
    "ng-desktop/no-unsupported-html-attr": "error"
  }
}`;
}
