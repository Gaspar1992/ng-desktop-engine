import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { DOCUMENT } from '@angular/common';
import { type Type } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { provideRouter, Router } from '@angular/router';
import { App } from './app';
import { DocsLiveAnnouncerService } from './core/live-announcer.service';
import { compilePlaygroundToNgb } from './core/ngb-playground-compiler';
import { DOCS_THEME_STORAGE_KEY, DocsThemeService } from './core/theme.service';
import { PIPELINE_STAGES } from './data/architecture-pillars.data';
import { BLOG_POSTS } from './data/blog-posts.data';
import { PACKAGES_CATALOG } from './data/packages-catalog.data';
import { PLAYGROUND_PRESETS } from './data/playground-presets.data';
import { PRIMITIVES_CATALOG } from './data/primitives-catalog.data';
import { SearchDialogComponent } from './layout/search-dialog.component';
import { DocsNavbarComponent } from './layout/docs-navbar.component';
import { ArchitecturePage } from './pages/architecture.page';
import { BlogPage } from './pages/blog.page';
import { BlogPostPage } from './pages/blog-post.page';
import { GettingStartedPage } from './pages/getting-started.page';
import { HomePage } from './pages/home.page';
import { PackagesPage } from './pages/packages.page';
import { PlaygroundPage } from './pages/playground.page';
import { PokedexShowcasePage } from './pages/pokedex-showcase.page';
import { WidgetsPage } from './pages/widgets.page';

describe('ng-desktop-docs portal', () => {
  beforeEach(() => {
    localStorage.removeItem(DOCS_THEME_STORAGE_KEY);
    let meta = document.querySelector('meta[name="color-scheme"]');
    if (!meta) {
      meta = document.createElement('meta');
      meta.setAttribute('name', 'color-scheme');
      document.head.appendChild(meta);
    }
    meta.setAttribute('content', 'light dark');
  });

  afterEach(() => {
    localStorage.removeItem(DOCS_THEME_STORAGE_KEY);
    vi.restoreAllMocks();
  });

  it('contains all 30 UI primitives with unique IDs and GTK4/WinUI 3/AppKit mappings', () => {
    expect(PRIMITIVES_CATALOG.length).toBe(30);
    const ids = new Set(PRIMITIVES_CATALOG.map((p) => p.id));
    expect(ids.size).toBe(30);

    for (const primitive of PRIMITIVES_CATALOG) {
      expect(primitive.canonicalTag.length).toBeGreaterThan(0);
      expect(primitive.directive.startsWith('Ng')).toBe(true);
      expect(primitive.gtk4.length).toBeGreaterThan(0);
      expect(primitive.winui3.length).toBeGreaterThan(0);
      expect(primitive.appkit.length).toBeGreaterThan(0);
    }

    const layoutStage = PIPELINE_STAGES.find((s) => s.id === 'layout-css');
    expect(layoutStage?.modules).toContain('src/platforms/core/layout_solver.rs');

    const htmlPreset = PLAYGROUND_PRESETS.find((p) => p.id === 'html-first-ergonomics');
    expect(htmlPreset).toBeDefined();
    if (htmlPreset) {
      const compiled = compilePlaygroundToNgb(htmlPreset.template, htmlPreset.css, 'light');
      expect(compiled.warnings).toEqual([]);
      expect(compiled.roots[0]?.nativeTag).toBe('ng-box');
    }

    expect(PACKAGES_CATALOG.filter((p) => p.kind === 'library').length).toBe(9);
    expect(PACKAGES_CATALOG.filter((p) => p.kind === 'binary').length).toBe(5);
    const buildersPkg = PACKAGES_CATALOG.find((p) => p.id === 'builders');
    const platformPkg = PACKAGES_CATALOG.find((p) => p.id === 'platform');
    expect(buildersPkg?.summary).toContain('@ng-desktop/builders/eslint');
    expect(buildersPkg?.snippet).toContain('@ng-desktop/builders/oxlint');
    expect(platformPkg?.exportsList).toContain('HtmlTagResolver');
  });

  it('compiles HTML void tags, HeaderBar children, arrow handlers, and dark CSS cascades cleanly', () => {
    const template = `
      <ng-window title="Demo">
        <ng-header-bar title="Workspace">
          <ng-button label="Save" (click)="count.update(n => n + 1)"></ng-button>
        </ng-header-bar>
        <div class="card accent">
          <hr>
          <img src="icon.png">
          <input placeholder="Query">
          <p>After voids</p>
        </div>
      </ng-window>
    `;
    const css = `
      :root { --panel: #ffffff; }
      @media (prefers-color-scheme: dark) {
        :root { --panel: #10141e; }
      }
      .card {
        background: var(--panel);
        padding: 16px;
        gap: 10px;
      }
      .accent {
        color: #ff4d79;
      }
    `;

    const darkResult = compilePlaygroundToNgb(template, css, 'dark');
    expect(darkResult.warnings).toEqual([]);
    const windowNode = darkResult.roots[0];
    expect(windowNode?.nativeTag).toBe('ng-window');
    expect(windowNode?.children.length).toBe(2);

    const headerBar = windowNode?.children[0];
    expect(headerBar?.nativeTag).toBe('ng-header-bar');
    expect(headerBar?.children.length).toBe(1);
    expect(headerBar?.children[0]?.events).toContain('click');

    // True HTML void tags (`<hr>`, `<img>`, `<input>`) must remain siblings under `ng-box`, never nesting `<p>`.
    const cardBox = windowNode?.children[1];
    expect(cardBox?.nativeTag).toBe('ng-box');
    expect(cardBox?.children.map((c) => c.nativeTag)).toEqual([
      'ng-separator',
      'ng-image',
      'ng-entry',
      'ng-label',
    ]);
    expect(cardBox?.style.background).toBe('#10141e');
    expect(cardBox?.style.color).toBe('#ff4d79');
  });

  it('manages two-state system-first theme toggle without retroactive cleanup on OS change', () => {
    let mediaChangeListener: ((event: MediaQueryListEvent) => void) | undefined;
    const mockMql = {
      matches: false,
      media: '(prefers-color-scheme: dark)',
      addEventListener: vi.fn((_ev: string, listener: (event: MediaQueryListEvent) => void) => {
        mediaChangeListener = listener;
      }),
      removeEventListener: vi.fn(),
    };
    Object.defineProperty(globalThis, 'matchMedia', {
      configurable: true,
      writable: true,
      value: vi.fn(() => mockMql),
    });

    TestBed.configureTestingModule({
      providers: [DocsThemeService],
    });
    const service = TestBed.inject(DocsThemeService);
    const doc = TestBed.inject(DOCUMENT);

    expect(service.effectiveTheme()).toBe('light');
    expect(localStorage.getItem(DOCS_THEME_STORAGE_KEY)).toBeNull();
    expect(doc.querySelector('meta[name="color-scheme"]')?.getAttribute('content')).toBe(
      'light dark',
    );

    // Diverge from light OS preference -> persists explicit 'dark'
    service.toggle();
    expect(service.effectiveTheme()).toBe('dark');
    expect(localStorage.getItem(DOCS_THEME_STORAGE_KEY)).toBe('dark');
    expect(doc.querySelector('meta[name="color-scheme"]')?.getAttribute('content')).toBe('dark');

    // OS switches to dark while pinned to 'dark': NEVER retroactively clear localStorage
    mockMql.matches = true;
    mediaChangeListener?.({ matches: true } as MediaQueryListEvent);
    expect(localStorage.getItem(DOCS_THEME_STORAGE_KEY)).toBe('dark');

    // User toggles to light (which now diverges from dark OS) -> persists 'light'
    service.toggle();
    expect(service.effectiveTheme()).toBe('light');
    expect(localStorage.getItem(DOCS_THEME_STORAGE_KEY)).toBe('light');

    // User toggles back to dark (matches current dark OS) -> clears localStorage
    service.toggle();
    expect(service.effectiveTheme()).toBe('dark');
    expect(localStorage.getItem(DOCS_THEME_STORAGE_KEY)).toBeNull();
    expect(doc.querySelector('meta[name="color-scheme"]')?.getAttribute('content')).toBe(
      'light dark',
    );
  });

  it('filters all 30 primitives reactively in WidgetsPage', () => {
    TestBed.configureTestingModule({
      imports: [WidgetsPage],
    });
    const fixture = TestBed.createComponent(WidgetsPage);
    fixture.detectChanges();

    const rows = fixture.nativeElement.querySelectorAll('tbody tr');
    expect(rows.length).toBe(30);

    fixture.componentInstance.activeCategory.set('Form Inputs');
    fixture.detectChanges();
    expect(fixture.componentInstance.filteredPrimitives().length).toBe(9);

    fixture.componentInstance.activeCategory.set('All');
    fixture.componentInstance.searchQuery.set('AdwDialog');
    fixture.detectChanges();
    expect(fixture.componentInstance.filteredPrimitives().length).toBe(1);
    expect(fixture.componentInstance.filteredPrimitives()[0]?.name).toBe('Dialog');
  });

  it('loads presets, pins and unpins theme preview in PlaygroundPage', () => {
    TestBed.configureTestingModule({
      imports: [PlaygroundPage],
    });
    const fixture = TestBed.createComponent(PlaygroundPage);
    fixture.detectChanges();

    for (const preset of PLAYGROUND_PRESETS) {
      fixture.componentInstance.loadPreset(preset);
      fixture.detectChanges();
      expect(fixture.componentInstance.compilation().warnings).toEqual([]);
      expect(fixture.componentInstance.compilation().nodeCount).toBeGreaterThan(0);
    }

    fixture.componentInstance.setPreviewTheme('dark');
    expect(fixture.componentInstance.previewTheme()).toBe('dark');
    fixture.componentInstance.setPreviewTheme(null);
    expect(fixture.componentInstance.pinnedPreviewTheme()).toBeNull();
  });

  it('renders ArchitecturePage, PackagesPage, GettingStartedPage and navigates via SearchDialogComponent', () => {
    TestBed.configureTestingModule({
      imports: [
        HomePage,
        DocsNavbarComponent,
        SearchDialogComponent,
        ArchitecturePage,
        PackagesPage,
        GettingStartedPage,
        PokedexShowcasePage,
      ],
      providers: [provideRouter([])],
    });

    const navbarFixture = TestBed.createComponent(DocsNavbarComponent);
    navbarFixture.detectChanges();
    const brandIcon = navbarFixture.nativeElement.querySelector('.brand-badge svg.brand-icon');
    expect(brandIcon).not.toBeNull();
    expect(brandIcon?.innerHTML).toContain('M32 4 8 13l3.6 31.2L32 60l20.4-15.8L56 13 32 4Z');

    const homeFixture = TestBed.createComponent(HomePage);
    homeFixture.detectChanges();
    expect(homeFixture.nativeElement.textContent).toContain('Angular 22 Native Desktop Apps');

    const archFixture = TestBed.createComponent(ArchitecturePage);
    archFixture.detectChanges();
    expect(archFixture.nativeElement.querySelectorAll('[role="tab"]').length).toBe(6);

    const pkgFixture = TestBed.createComponent(PackagesPage);
    pkgFixture.componentInstance.kindFilter.set('binary');
    pkgFixture.detectChanges();
    expect(pkgFixture.componentInstance.filteredPackages().length).toBe(5);

    const gsFixture = TestBed.createComponent(GettingStartedPage);
    gsFixture.detectChanges();
    expect(gsFixture.nativeElement.textContent).toContain('provideNativeHttpClient');
    expect(gsFixture.nativeElement.textContent).toContain('@ng-desktop/builders/eslint');
    expect(gsFixture.nativeElement.textContent).toContain('@ng-desktop/builders/oxlint');

    const showcaseFixture = TestBed.createComponent(PokedexShowcasePage);
    showcaseFixture.detectChanges();
    expect(showcaseFixture.nativeElement.textContent).toContain('Pokédex');
    expect(showcaseFixture.nativeElement.textContent).toContain('Desktop Workbench');

    const router = TestBed.inject(Router);
    const navSpy = vi.spyOn(router, 'navigate').mockResolvedValue(true);
    const dialogFixture = TestBed.createComponent(SearchDialogComponent);
    dialogFixture.detectChanges();
    dialogFixture.componentInstance.query.set('Play');
    dialogFixture.detectChanges();
    const firstResult = dialogFixture.componentInstance.results()[0];
    expect(firstResult?.route).toBe('/playground');
    if (firstResult) {
      dialogFixture.componentInstance.selectEntry(firstResult);
    }
    expect(navSpy).toHaveBeenCalledWith(['/playground'], undefined);
  });

  it('gives every <pre> across all six docs pages tabindex="0" and a descriptive aria-label', () => {
    TestBed.configureTestingModule({
      imports: [
        HomePage,
        GettingStartedPage,
        WidgetsPage,
        PackagesPage,
        PlaygroundPage,
        PokedexShowcasePage,
      ],
      providers: [provideRouter([])],
    });

    const pages: readonly { component: Type<unknown>; minPreCount: number }[] = [
      { component: HomePage, minPreCount: 1 },
      { component: GettingStartedPage, minPreCount: 5 },
      { component: WidgetsPage, minPreCount: 1 },
      { component: PackagesPage, minPreCount: PACKAGES_CATALOG.length },
      { component: PlaygroundPage, minPreCount: 1 },
      { component: PokedexShowcasePage, minPreCount: 1 },
    ];

    for (const { component, minPreCount } of pages) {
      const fixture = TestBed.createComponent(component);
      fixture.detectChanges();
      const preElements = Array.from<HTMLPreElement>(fixture.nativeElement.querySelectorAll('pre'));
      expect(preElements.length).toBeGreaterThanOrEqual(minPreCount);
      for (const pre of preElements) {
        expect(pre.getAttribute('tabindex')).toBe('0');
        expect(pre.getAttribute('aria-label')?.trim().length ?? 0).toBeGreaterThan(0);
      }
    }
  });

  it('provides unique contextual copy labels and announces copy actions in App role="status" without moving focus', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(globalThis.navigator, 'clipboard', {
      configurable: true,
      value: { writeText },
    });

    TestBed.configureTestingModule({
      imports: [App, GettingStartedPage, HomePage, WidgetsPage],
      providers: [provideRouter([])],
    });

    const appFixture = TestBed.createComponent(App);
    appFixture.detectChanges();
    const statusRegion = appFixture.nativeElement.querySelector(
      '.sr-only[role="status"]',
    ) as HTMLElement | null;
    expect(statusRegion).not.toBeNull();
    expect(statusRegion?.getAttribute('aria-live')).toBe('polite');
    expect(statusRegion?.getAttribute('aria-atomic')).toBe('true');

    // GettingStartedPage: all copy buttons have unique contextual aria-labels
    const gsFixture = TestBed.createComponent(GettingStartedPage);
    gsFixture.detectChanges();
    const gsCopyButtons = Array.from<HTMLButtonElement>(
      gsFixture.nativeElement.querySelectorAll('docs-code-block button.copy-btn'),
    );
    expect(gsCopyButtons.length).toBe(5);
    const gsLabels = gsCopyButtons.map((btn) => btn.getAttribute('aria-label') ?? '');
    expect(new Set(gsLabels).size).toBe(5);
    for (const label of gsLabels) {
      expect(label.toLowerCase()).toContain('copy');
      expect(label.trim()).not.toBe('Copy');
    }

    const firstGsButton = gsCopyButtons[0]!;
    firstGsButton.focus();
    firstGsButton.click();
    await Promise.resolve();
    appFixture.detectChanges();
    expect(writeText).toHaveBeenCalledTimes(1);
    expect(statusRegion?.textContent?.trim()).toMatch(/^Copied /);
    expect(document.activeElement).toBe(firstGsButton);

    // HomePage: quick install copy button has contextual aria-label and announces
    const homeFixture = TestBed.createComponent(HomePage);
    homeFixture.detectChanges();
    const homeCopyBtn = homeFixture.nativeElement.querySelector(
      '.cli-install-bar button.copy-btn',
    ) as HTMLButtonElement | null;
    expect(homeCopyBtn?.getAttribute('aria-label')).toBe('Copy quick install command');
    homeCopyBtn?.focus();
    homeCopyBtn?.click();
    await Promise.resolve();
    appFixture.detectChanges();
    expect(statusRegion?.textContent?.trim()).toBe('Copied quick install command');
    expect(document.activeElement).toBe(homeCopyBtn);

    // WidgetsPage: inspector snippet copy button has primitive-specific aria-label and announces
    const widgetsFixture = TestBed.createComponent(WidgetsPage);
    widgetsFixture.detectChanges();
    const widgetCopyBtn = widgetsFixture.nativeElement.querySelector(
      'docs-code-block button.copy-btn',
    ) as HTMLButtonElement | null;
    expect(widgetCopyBtn?.getAttribute('aria-label')).toBe('Copy Window snippet');
    widgetCopyBtn?.focus();
    widgetCopyBtn?.click();
    await Promise.resolve();
    appFixture.detectChanges();
    expect(statusRegion?.textContent?.trim()).toBe('Copied Window snippet');
    expect(document.activeElement).toBe(widgetCopyBtn);
  });

  it('announces debounced filter counts and empty states in SearchDialogComponent, WidgetsPage, and PackagesPage', () => {
    vi.useFakeTimers();
    try {
      TestBed.configureTestingModule({
        imports: [App, SearchDialogComponent, WidgetsPage, PackagesPage],
        providers: [provideRouter([])],
      });

      const appFixture = TestBed.createComponent(App);
      appFixture.detectChanges();
      const announcer = TestBed.inject(DocsLiveAnnouncerService);
      const globalStatus = appFixture.nativeElement.querySelector(
        '.sr-only[role="status"]',
      ) as HTMLElement;

      // SearchDialogComponent has a local role="status" inside <dialog>
      const dialogFixture = TestBed.createComponent(SearchDialogComponent);
      dialogFixture.detectChanges();
      const dialogStatus = dialogFixture.nativeElement.querySelector(
        'dialog .sr-only[role="status"]',
      ) as HTMLElement | null;
      expect(dialogStatus).not.toBeNull();
      expect(dialogStatus?.getAttribute('aria-live')).toBe('polite');
      expect(dialogStatus?.getAttribute('aria-atomic')).toBe('true');

      dialogFixture.componentInstance.query.set('Play');
      dialogFixture.detectChanges();
      vi.advanceTimersByTime(250);
      dialogFixture.detectChanges();
      expect(dialogStatus?.textContent?.trim()).toContain('matching documentation');

      dialogFixture.componentInstance.query.set('nonexistent-xyz-query');
      dialogFixture.detectChanges();
      vi.advanceTimersByTime(250);
      dialogFixture.detectChanges();
      expect(dialogStatus?.textContent?.trim()).toContain(
        'No matching documentation entries found for "nonexistent-xyz-query".',
      );

      // WidgetsPage debounced filter status updates
      const widgetsFixture = TestBed.createComponent(WidgetsPage);
      widgetsFixture.detectChanges();
      widgetsFixture.componentInstance.searchQuery.set('AdwDialog');
      widgetsFixture.detectChanges();
      vi.advanceTimersByTime(250);
      appFixture.detectChanges();
      expect(globalStatus.textContent?.trim()).toBe('Showing 1 of 30 native UI primitives.');

      widgetsFixture.componentInstance.searchQuery.set('does-not-exist');
      widgetsFixture.detectChanges();
      vi.advanceTimersByTime(250);
      appFixture.detectChanges();
      expect(globalStatus.textContent?.trim()).toBe('No primitives match "does-not-exist".');

      // PackagesPage debounced filter status updates
      const packagesFixture = TestBed.createComponent(PackagesPage);
      packagesFixture.detectChanges();
      packagesFixture.componentInstance.kindFilter.set('binary');
      packagesFixture.detectChanges();
      vi.advanceTimersByTime(250);
      appFixture.detectChanges();
      expect(globalStatus.textContent?.trim()).toBe(
        `Showing 5 of ${PACKAGES_CATALOG.length} packages.`,
      );

      packagesFixture.componentInstance.query.set('no-such-pkg');
      packagesFixture.detectChanges();
      vi.advanceTimersByTime(250);
      appFixture.detectChanges();
      expect(globalStatus.textContent?.trim()).toBe('No packages match "no-such-pkg".');

      announcer.clear();
    } finally {
      vi.useRealTimers();
    }
  });

  it('exposes proper heading hierarchy in ArchitecturePage and PlaygroundPage', () => {
    TestBed.configureTestingModule({
      imports: [ArchitecturePage, PlaygroundPage],
      providers: [provideRouter([])],
    });

    const archFixture = TestBed.createComponent(ArchitecturePage);
    archFixture.detectChanges();
    const pillarsSection = archFixture.nativeElement.querySelector(
      'section.pillars-grid',
    ) as HTMLElement | null;
    const pillarsHeading = pillarsSection?.querySelector('h2#pillars-heading');
    const pillarCardsHeadings = pillarsSection?.querySelectorAll('h3') ?? [];
    expect(pillarsSection?.getAttribute('aria-labelledby')).toBe('pillars-heading');
    expect(pillarsHeading).not.toBeNull();
    expect(pillarCardsHeadings.length).toBe(3);

    const playFixture = TestBed.createComponent(PlaygroundPage);
    playFixture.detectChanges();
    const windowPreview = playFixture.nativeElement.querySelector(
      'article.window-preview',
    ) as HTMLElement | null;
    const previewHeading = windowPreview?.querySelector('h2#playground-preview-heading');
    expect(windowPreview?.getAttribute('aria-labelledby')).toBe('playground-preview-heading');
    expect(previewHeading?.textContent?.trim()).toContain('Native Widget Tree');
    expect(windowPreview?.querySelector('.window-chrome strong')).toBeNull();
  });

  it('satisfies WCAG 2.2 AA contrast ratios for shared tokens, form boundaries, skip link, search badges, and mismatched preview themes', () => {
    interface Rgba {
      r: number;
      g: number;
      b: number;
      a: number;
    }

    const parseColor = (raw: string): Rgba => {
      const value = raw.trim();
      if (value.startsWith('#')) {
        const hex = value.slice(1);
        const full =
          hex.length === 3
            ? hex
                .split('')
                .map((ch) => ch + ch)
                .join('')
            : hex;
        return {
          r: Number.parseInt(full.slice(0, 2), 16),
          g: Number.parseInt(full.slice(2, 4), 16),
          b: Number.parseInt(full.slice(4, 6), 16),
          a: 1,
        };
      }
      const rgbaMatch =
        /^rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)(?:\s*,\s*([\d.]+))?\s*\)$/.exec(value);
      if (!rgbaMatch) {
        throw new Error(`Unsupported color syntax: ${raw}`);
      }
      return {
        r: Number.parseFloat(rgbaMatch[1]!),
        g: Number.parseFloat(rgbaMatch[2]!),
        b: Number.parseFloat(rgbaMatch[3]!),
        a: rgbaMatch[4] === undefined ? 1 : Number.parseFloat(rgbaMatch[4]),
      };
    };

    const compositeOver = (fg: Rgba, bg: Rgba): Rgba => ({
      r: fg.r * fg.a + bg.r * (1 - fg.a),
      g: fg.g * fg.a + bg.g * (1 - fg.a),
      b: fg.b * fg.a + bg.b * (1 - fg.a),
      a: 1,
    });

    const relativeLuminance = (color: Rgba): number => {
      const toLinear = (channel: number): number => {
        const srgb = channel / 255;
        return srgb <= 0.04045 ? srgb / 12.92 : ((srgb + 0.055) / 1.055) ** 2.4;
      };
      return 0.2126 * toLinear(color.r) + 0.7152 * toLinear(color.g) + 0.0722 * toLinear(color.b);
    };

    const contrastRatio = (fg: Rgba, bg: Rgba): number => {
      const effectiveFg = fg.a < 1 ? compositeOver(fg, bg) : fg;
      const l1 = relativeLuminance(effectiveFg);
      const l2 = relativeLuminance(bg);
      return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
    };

    const extractRuleBody = (source: string, selector: string): string => {
      const idx = source.indexOf(`${selector} {`);
      expect(idx, `Missing CSS rule for ${selector}`).toBeGreaterThanOrEqual(0);
      const start = source.indexOf('{', idx) + 1;
      let depth = 1;
      let pos = start;
      while (pos < source.length && depth > 0) {
        if (source[pos] === '{') depth += 1;
        else if (source[pos] === '}') depth -= 1;
        pos += 1;
      }
      return source.slice(start, pos - 1);
    };

    const extractCustomProperties = (block: string): Record<string, string> => {
      const props: Record<string, string> = {};
      for (const match of block.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) {
        props[match[1]!] = match[2]!.trim();
      }
      return props;
    };

    const splitTopLevelComma = (input: string): [string, string] => {
      let depth = 0;
      for (let i = 0; i < input.length; i += 1) {
        const ch = input[i];
        if (ch === '(') depth += 1;
        else if (ch === ')') depth -= 1;
        else if (ch === ',' && depth === 0) {
          return [input.slice(0, i).trim(), input.slice(i + 1).trim()];
        }
      }
      throw new Error(`Unable to split light-dark() arguments: ${input}`);
    };

    const resolveToken = (
      tokens: Record<string, string>,
      name: string,
      theme: 'light' | 'dark',
    ): string => {
      const raw = tokens[name];
      expect(raw, `Missing CSS custom property ${name}`).toBeDefined();
      const value = raw!.trim();
      if (value.startsWith('var(') && value.endsWith(')')) {
        return resolveToken(tokens, value.slice(4, -1).trim(), theme);
      }
      if (value.startsWith('light-dark(') && value.endsWith(')')) {
        const [lightVal, darkVal] = splitTopLevelComma(value.slice('light-dark('.length, -1));
        return theme === 'light' ? lightVal : darkVal;
      }
      return value;
    };

    const readDocsFile = (relPath: string): string =>
      readFileSync(resolve(process.cwd(), 'docs-site/src', relPath), 'utf8');

    const stylesCss = readDocsFile('styles.css');
    const appTs = readDocsFile('app/app.ts');
    const searchDialogTs = readDocsFile('app/layout/search-dialog.component.ts');
    const playgroundTs = readDocsFile('app/pages/playground.page.ts');
    const previewNodeTs = readDocsFile('app/pages/playground-preview-node.component.ts');
    const packagesTs = readDocsFile('app/pages/packages.page.ts');
    const widgetsTs = readDocsFile('app/pages/widgets.page.ts');

    const rootTokens = extractCustomProperties(extractRuleBody(stylesCss, ':root'));

    // Guardrail: inline code pairs foreground + background (WCAG F24) and focus outline stays intact (G195 / F78).
    const inlineCodeRule = extractRuleBody(stylesCss, 'code:not(pre code)');
    expect(inlineCodeRule).toContain('background: var(--surface-muted)');
    expect(inlineCodeRule).toContain('color: var(--text)');
    expect(extractRuleBody(stylesCss, ':focus-visible')).toContain(
      'outline: 3px solid var(--accent)',
    );

    // Component bindings for skip link, search badge, preview node tag, and form borders.
    const skipLinkRule = extractRuleBody(appTs, '.skip-link');
    expect(skipLinkRule).toContain('background: var(--btn-primary-bg)');
    expect(skipLinkRule).toContain('color: #ffffff');

    const resultKindRule = extractRuleBody(searchDialogTs, '.result-kind');
    expect(resultKindRule).toContain('background: var(--accent-soft)');
    expect(resultKindRule).toContain('color: var(--accent-strong)');

    const nodeTagRule = extractRuleBody(previewNodeTs, '.node-tag');
    expect(nodeTagRule).toContain('background: var(--surface-muted)');
    expect(nodeTagRule).toContain('color: var(--text)');

    expect(extractRuleBody(playgroundTs, 'textarea.code-editor')).toContain(
      'border: 1px solid var(--border-strong)',
    );
    expect(extractRuleBody(searchDialogTs, '.search-input')).toContain(
      'border: 1px solid var(--border-strong)',
    );
    expect(extractRuleBody(packagesTs, '.filter-input')).toContain(
      'border: 1px solid var(--border-strong)',
    );
    expect(extractRuleBody(widgetsTs, '.filter-input')).toContain(
      'border: 1px solid var(--border-strong)',
    );

    const themes: readonly ('light' | 'dark')[] = ['light', 'dark'];
    for (const theme of themes) {
      const bg = parseColor(resolveToken(rootTokens, '--bg', theme));
      const bgElevated = parseColor(resolveToken(rootTokens, '--bg-elevated', theme));
      const surface = parseColor(resolveToken(rootTokens, '--surface', theme));
      const surfaceMuted = parseColor(resolveToken(rootTokens, '--surface-muted', theme));
      const codeBg = parseColor(resolveToken(rootTokens, '--code-bg', theme));
      const borderStrong = parseColor(resolveToken(rootTokens, '--border-strong', theme));
      const text = parseColor(resolveToken(rootTokens, '--text', theme));
      const textMuted = parseColor(resolveToken(rootTokens, '--text-muted', theme));
      const btnPrimaryBg = parseColor(resolveToken(rootTokens, '--btn-primary-bg', theme));
      const accentStrong = parseColor(resolveToken(rootTokens, '--accent-strong', theme));
      const accentSoft = parseColor(resolveToken(rootTokens, '--accent-soft', theme));

      // Shared text & inline code contrast (SC 1.4.3 >= 4.5:1)
      expect(contrastRatio(text, bg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(text, bgElevated)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(text, surface)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(text, surfaceMuted)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(text, codeBg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(textMuted, bg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(textMuted, bgElevated)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(textMuted, surface)).toBeGreaterThanOrEqual(4.5);

      // Form input & secondary button boundaries (SC 1.4.11 >= 3.0:1)
      expect(contrastRatio(borderStrong, bgElevated)).toBeGreaterThanOrEqual(3);
      expect(contrastRatio(borderStrong, surface)).toBeGreaterThanOrEqual(3);
      expect(contrastRatio(borderStrong, codeBg)).toBeGreaterThanOrEqual(3);

      // Skip link (#ffffff on --btn-primary-bg, SC 1.4.3 >= 4.5:1)
      expect(contrastRatio(parseColor('#ffffff'), btnPrimaryBg)).toBeGreaterThanOrEqual(4.5);

      // Search result badge (--accent-strong on --accent-soft over idle & hovered surfaces)
      const idleBadgeBg = compositeOver(accentSoft, bgElevated);
      const hoveredBadgeBg = compositeOver(accentSoft, surface);
      expect(contrastRatio(accentStrong, idleBadgeBg)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(accentStrong, hoveredBadgeBg)).toBeGreaterThanOrEqual(4.5);
    }

    // Complete scoped preview palettes in styles.css and playground.page.ts
    const requiredPreviewTokens = [
      '--bg-elevated',
      '--surface',
      '--surface-muted',
      '--border',
      '--border-strong',
      '--text',
      '--text-muted',
    ] as const;

    const previewOverrides = {
      light: extractCustomProperties(
        extractRuleBody(playgroundTs, '.window-preview.preview-light'),
      ),
      dark: extractCustomProperties(extractRuleBody(playgroundTs, '.window-preview.preview-dark')),
    };
    const globalPreviewOverrides = {
      light: extractCustomProperties(extractRuleBody(stylesCss, '.preview-light')),
      dark: extractCustomProperties(extractRuleBody(stylesCss, '.preview-dark')),
    };

    for (const previewTheme of themes) {
      for (const token of requiredPreviewTokens) {
        expect(previewOverrides[previewTheme][token]).toBeDefined();
        expect(globalPreviewOverrides[previewTheme][token]).toBeDefined();
      }
    }

    // Validate all matched and mismatched portal + preview theme combinations
    for (const portalTheme of themes) {
      for (const previewTheme of themes) {
        const mergedTokens: Record<string, string> = {
          ...rootTokens,
          ...previewOverrides[previewTheme],
        };
        const previewBg = parseColor(
          resolveToken(
            mergedTokens,
            previewTheme === 'light' ? '--preview-light-bg' : '--preview-dark-bg',
            portalTheme,
          ),
        );
        const previewElevated = parseColor(
          resolveToken(mergedTokens, '--bg-elevated', portalTheme),
        );
        const previewSurface = parseColor(resolveToken(mergedTokens, '--surface', portalTheme));
        const previewSurfaceMuted = parseColor(
          resolveToken(mergedTokens, '--surface-muted', portalTheme),
        );
        const previewBorderStrong = parseColor(
          resolveToken(mergedTokens, '--border-strong', portalTheme),
        );
        const previewText = parseColor(resolveToken(mergedTokens, '--text', portalTheme));
        const previewTextMuted = parseColor(
          resolveToken(mergedTokens, '--text-muted', portalTheme),
        );

        expect(contrastRatio(previewText, previewSurfaceMuted)).toBeGreaterThanOrEqual(4.5);
        expect(contrastRatio(previewTextMuted, previewBg)).toBeGreaterThanOrEqual(4.5);
        expect(contrastRatio(previewBorderStrong, previewSurface)).toBeGreaterThanOrEqual(3);
        expect(contrastRatio(previewBorderStrong, previewElevated)).toBeGreaterThanOrEqual(3);
      }
    }
  });

  it('exposes 5 engineering blog posts, filters BlogPage, renders BlogPostPage, and searches posts', () => {
    expect(BLOG_POSTS.length).toBe(5);
    const slugs = new Set(BLOG_POSTS.map((p) => p.slug));
    expect(slugs.size).toBe(5);
    expect(BLOG_POSTS.map((p) => p.seriesOrder)).toEqual([1, 2, 3, 4, 5]);
    for (const post of BLOG_POSTS) {
      expect(post.sections.length).toBeGreaterThan(0);
    }

    TestBed.configureTestingModule({
      imports: [BlogPage, BlogPostPage, SearchDialogComponent],
      providers: [provideRouter([])],
    });

    const blogFixture = TestBed.createComponent(BlogPage);
    blogFixture.detectChanges();
    expect(blogFixture.nativeElement.querySelectorAll('.post-card').length).toBe(5);

    blogFixture.componentInstance.activeCategory.set('Rust & FFI');
    blogFixture.detectChanges();
    expect(blogFixture.componentInstance.filteredPosts().length).toBe(1);
    expect(blogFixture.nativeElement.querySelectorAll('.post-card').length).toBe(1);

    const postFixture = TestBed.createComponent(BlogPostPage);
    postFixture.componentRef.setInput('slug', 'safe-js-rust-boundary-generational-arena');
    postFixture.detectChanges();
    expect(postFixture.nativeElement.textContent).toContain('Generational Arena');
    expect(postFixture.componentInstance.prevPost()?.seriesOrder).toBe(1);
    expect(postFixture.componentInstance.nextPost()?.seriesOrder).toBe(3);

    postFixture.componentRef.setInput('slug', 'does-not-exist');
    postFixture.detectChanges();
    expect(postFixture.nativeElement.textContent).toContain('Article not found');

    const router = TestBed.inject(Router);
    const navSpy = vi.spyOn(router, 'navigate').mockResolvedValue(true);
    const dialogFixture = TestBed.createComponent(SearchDialogComponent);
    dialogFixture.detectChanges();
    dialogFixture.componentInstance.query.set('Generational Arena');
    dialogFixture.detectChanges();
    const match = dialogFixture.componentInstance.results().find((r) => r.kind === 'Blog');
    expect(match?.route).toBe('/blog/safe-js-rust-boundary-generational-arena');
    if (match) {
      dialogFixture.componentInstance.selectEntry(match);
    }
    expect(navSpy).toHaveBeenCalledWith(
      ['/blog/safe-js-rust-boundary-generational-arena'],
      undefined,
    );
  });

  it('groups reference links in a Reference dropdown on desktop and flattens them on mobile', async () => {
    TestBed.configureTestingModule({
      imports: [DocsNavbarComponent],
      providers: [provideRouter([])],
    });

    const fixture = TestBed.createComponent(DocsNavbarComponent);
    fixture.detectChanges();

    const nav = fixture.nativeElement.querySelector('#docs-primary-nav') as HTMLElement;
    const directChildren = Array.from(nav.children);
    expect(directChildren.length).toBe(4);
    expect(fixture.nativeElement.querySelector('.nav-dropdown-trigger')?.textContent).toContain(
      'Reference',
    );

    const refMenuLinks = Array.from<HTMLAnchorElement>(
      fixture.nativeElement.querySelectorAll('#docs-reference-menu a'),
    );
    expect(refMenuLinks.map((a) => a.textContent?.trim())).toEqual([
      'Architecture',
      '30 Primitives',
      'Packages',
      'Pokédex Showcase',
      'TypeScript API',
      'Rust API',
    ]);

    const router = TestBed.inject(Router);
    router.resetConfig([
      { path: 'widgets', component: WidgetsPage },
      { path: 'blog', component: BlogPage },
    ]);
    await router.navigateByUrl('/widgets');
    fixture.detectChanges();
    expect(fixture.componentInstance.isReferenceActive()).toBe(true);

    await router.navigateByUrl('/blog');
    fixture.detectChanges();
    expect(fixture.componentInstance.isReferenceActive()).toBe(false);

    fixture.componentInstance.isWide.set(false);
    fixture.detectChanges();
    expect(fixture.nativeElement.querySelector('.nav-dropdown-trigger')).toBeNull();
    const mobileGroupLinks = Array.from<HTMLAnchorElement>(
      fixture.nativeElement.querySelectorAll('.mobile-nav-group a'),
    );
    expect(mobileGroupLinks.length).toBe(6);
  });
});
