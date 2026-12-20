import { Component } from '@angular/core';
import { RouterLink } from '@angular/router';
import { DocsCodeBlockComponent } from '../shared/docs-code-block.component';

@Component({
  selector: 'docs-pokedex-showcase-page',
  imports: [RouterLink, DocsCodeBlockComponent],
  template: `
    <div class="docs-container showcase-shell">
      <header class="page-head">
        <span class="eyebrow">Reference Applications · Pokédex &amp; Desktop Workbench</span>
        <h1>Native Desktop Showcase Apps</h1>
        <p>
          Two end-to-end Angular 22 desktop applications in the repository exercising 2D
          virtualization, Signal Forms, local SQLite server routes, multi-window dialogs, OS
          keychain, drag-and-drop, and granular <code>Ng*</code> imports.
        </p>
      </header>

      <section class="highlights-grid" aria-label="Pokédex architectural highlights">
        <article class="card">
          <h2>1. Responsive 2D Virtual Grid</h2>
          <p>
            <code>&lt;ng-virtual-grid&gt;</code> uses an <code>O(log n)</code> Fenwick prefix-sum
            tree so scrolling thousands of Pokémon entries binds only visible native cells inside
            <code>&lt;ng-scroll&gt;</code>.
          </p>
        </article>
        <article class="card">
          <h2>2. Signal Forms &amp; Local SQLite Routes</h2>
          <p>
            Trainer notes in <code>PokemonDetailView</code> bind directly via Angular 22
            <code>form()</code> + <code>[formField]</code> and persist offline through
            <code>&#64;ng-desktop/server</code> SQLite route handlers.
          </p>
        </article>
        <article class="card">
          <h2>3. Single Router Outlet &amp; Split Detail</h2>
          <p>
            The shell hosts one <code>&lt;router-outlet /&gt;</code> inside
            <code>&lt;ng-window&gt;</code>, while <code>PokemonDetailView</code> splits artwork and
            base stats inside <code>&lt;ng-paned&gt;</code> with
            <code>NativeStackRouteReuseStrategy</code>.
          </p>
        </article>
        <article class="card">
          <h2>4. Automatic Light/Dark Theme Tokens</h2>
          <p>
            Shared <code>:root</code> CSS variables rewrite dynamically on <code>SetTheme</code>,
            updating cards, badges, headers, and borders live across GTK4, WinUI 3, and AppKit.
          </p>
        </article>
      </section>

      <section class="card code-walkthrough">
        <h2>Core Shell &amp; Granular Imports (examples/counter-app)</h2>
        <docs-code-block
          [code]="sampleTemplate"
          ariaLabel="Pokédex shell and granular imports template"
        />
        <div class="cta-row">
          <a routerLink="/playground" class="btn btn-primary">Try Pokédex Preset in Playground</a>
          <a routerLink="/widgets" class="btn">Inspect Paned &amp; Virtual Grid Primitives</a>
        </div>
      </section>

      <section class="card code-walkthrough">
        <span class="eyebrow">Second Reference App · examples/workbench-app</span>
        <h2>Desktop Workbench (Multi-Window, DnD, Keychain &amp; 10k Rows)</h2>
        <p>
          Exercises secondary <code>&lt;ng-window&gt;</code> inspectors, modal
          <code>&lt;ng-dialog [transientFor]&gt;</code> close guards,
          <code>NativeDropTargetDirective</code> + kernel FS watch, 10,000-row
          <code>&lt;ng-virtual-list&gt;</code> (<code>FenwickOffsetTree</code>),
          <code>NativeSecureStorageService</code>, streaming HTTP, and WebSockets.
        </p>
      </section>
    </div>
  `,
  styles: `
    .showcase-shell {
      display: grid;
      gap: 1.5rem;
    }

    .page-head {
      display: grid;
      gap: 0.5rem;
      justify-items: start;
    }

    .page-head h1,
    .page-head p {
      margin: 0;
    }

    .page-head p {
      color: var(--text-muted);
      max-width: 70ch;
    }

    .highlights-grid {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
      gap: 1rem;
    }

    .highlights-grid h2 {
      margin: 0 0 0.45rem;
      font-size: 1.1rem;
    }

    .highlights-grid p {
      margin: 0;
      color: var(--text-muted);
      font-size: 0.94rem;
    }

    .code-walkthrough {
      display: grid;
      gap: 0.9rem;
    }

    .code-walkthrough h2 {
      margin: 0;
      font-size: 1.15rem;
    }

    .cta-row {
      display: flex;
      flex-wrap: wrap;
      gap: 0.75rem;
    }
  `,
})
export class PokedexShowcasePage {
  readonly sampleTemplate = `// imports: [NgWindow, NgHeaderBar, NgBox, NgButton, RouterOutlet]
<ng-window title="Pokédex Nacional" [width]="1080" [height]="720" [theme]="theme()">
  <ng-header-bar [subtitle]="subtitle()">Pokédex Nacional</ng-header-bar>
  <ng-box orientation="vertical" [spacing]="12">
    <router-outlet />
  </ng-box>
</ng-window>`;
}
