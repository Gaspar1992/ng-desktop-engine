import { Component, computed, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { BLOG_POSTS } from '../data/blog-posts.data';

@Component({
  selector: 'docs-blog-post-page',
  imports: [RouterLink],
  template: `
    <div class="docs-container article-shell">
      @if (post(); as article) {
        <nav class="breadcrumb" aria-label="Blog navigation">
          <a routerLink="/blog" class="back-link">&larr; Back to Engineering Blog</a>
        </nav>

        <article class="card article-card">
          <header class="article-header">
            <div class="article-meta">
              <span class="series-badge">Part {{ article.seriesOrder }}</span>
              <span class="category-pill">{{ article.category }}</span>
              <span class="meta-text">{{ article.date }} · {{ article.readingTime }}</span>
            </div>

            <h1>{{ article.title }}</h1>
            <p class="article-subtitle">{{ article.subtitle }}</p>

            <div class="tag-list" aria-label="Article tags">
              @for (tag of article.tags; track tag) {
                <span class="tag-chip">{{ tag }}</span>
              }
            </div>
          </header>

          <div class="article-body">
            @for (section of article.sections; track section.heading) {
              <section class="article-section">
                <h2>{{ section.heading }}</h2>

                @for (paragraph of section.paragraphs; track paragraph) {
                  <p>{{ paragraph }}</p>
                }

                @if (section.bullets; as items) {
                  <ul class="section-bullets">
                    @for (item of items; track item) {
                      <li>{{ item }}</li>
                    }
                  </ul>
                }

                @if (section.code; as snippet) {
                  <figure class="code-figure">
                    @if (section.codeLabel; as label) {
                      <figcaption>{{ label }}</figcaption>
                    }
                    <pre class="code-block"><code>{{ snippet }}</code></pre>
                  </figure>
                }

                @if (section.callout; as note) {
                  <aside class="section-callout" role="note">
                    <p>{{ note }}</p>
                  </aside>
                }
              </section>
            }
          </div>

          <footer class="modules-footer">
            <h2>Related Repository Modules</h2>
            <ul class="module-chips">
              @for (mod of article.relatedModules; track mod) {
                <li>
                  <code>{{ mod }}</code>
                </li>
              }
            </ul>
          </footer>
        </article>

        <nav class="post-pager" aria-label="Adjacent articles">
          @if (prevPost(); as prev) {
            <a [routerLink]="['/blog', prev.slug]" class="card pager-link">
              <span class="pager-label">&larr; Previous · Part {{ prev.seriesOrder }}</span>
              <strong>{{ prev.title }}</strong>
            </a>
          } @else {
            <span></span>
          }

          @if (nextPost(); as next) {
            <a [routerLink]="['/blog', next.slug]" class="card pager-link pager-next">
              <span class="pager-label">Next · Part {{ next.seriesOrder }} &rarr;</span>
              <strong>{{ next.title }}</strong>
            </a>
          }
        </nav>
      } @else {
        <section class="card not-found-card">
          <span class="eyebrow">404</span>
          <h1>Article not found</h1>
          <p>We could not find an engineering blog post matching "{{ slug() }}".</p>
          <a routerLink="/blog" class="btn btn-primary">Browse all articles</a>
        </section>
      }
    </div>
  `,
  styles: `
    .article-shell {
      display: grid;
      gap: 1.5rem;
      max-width: 860px;
    }

    .breadcrumb {
      display: flex;
      align-items: center;
    }

    .back-link {
      color: var(--text-muted);
      text-decoration: none;
      font-weight: 600;
      font-size: 0.92rem;
    }

    .back-link:hover {
      color: var(--accent);
    }

    .article-card {
      display: grid;
      gap: 2rem;
      padding: clamp(1.4rem, 3vw, 2.5rem);
      box-shadow: var(--shadow-md);
    }

    .article-header {
      display: grid;
      gap: 0.9rem;
      border-bottom: 1px solid var(--border);
      padding-bottom: 1.5rem;
    }

    .article-meta {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 0.5rem;
      font-size: 0.84rem;
    }

    .series-badge {
      font-weight: 700;
      padding: 0.14rem 0.5rem;
      border-radius: 999px;
      background: var(--accent-soft);
      color: var(--accent);
    }

    .category-pill {
      font-weight: 600;
      padding: 0.14rem 0.5rem;
      border-radius: 999px;
      background: var(--surface-muted);
      border: 1px solid var(--border);
      color: var(--text);
    }

    .meta-text {
      color: var(--text-muted);
    }

    h1 {
      margin: 0;
      font-size: clamp(1.7rem, 3.2vw, 2.4rem);
      line-height: 1.18;
      letter-spacing: -0.02em;
    }

    .article-subtitle {
      margin: 0;
      font-size: 1.06rem;
      line-height: 1.55;
      color: var(--text-muted);
    }

    .tag-list {
      display: flex;
      flex-wrap: wrap;
      gap: 0.4rem;
    }

    .tag-chip {
      font-size: 0.78rem;
      padding: 0.12rem 0.48rem;
      border-radius: 6px;
      background: var(--surface);
      border: 1px solid var(--border);
      color: var(--text-muted);
    }

    .article-body {
      display: grid;
      gap: 2rem;
    }

    .article-section {
      display: grid;
      gap: 0.85rem;
    }

    .article-section h2,
    .modules-footer h2 {
      margin: 0;
      font-size: 1.32rem;
      line-height: 1.3;
    }

    .article-section p {
      margin: 0;
      line-height: 1.68;
      color: var(--text);
    }

    .section-bullets {
      margin: 0;
      padding-left: 1.25rem;
      display: grid;
      gap: 0.5rem;
      line-height: 1.58;
    }

    .code-figure {
      margin: 0.25rem 0 0;
      display: grid;
      gap: 0.4rem;
    }

    .code-figure figcaption {
      font-size: 0.82rem;
      font-weight: 600;
      color: var(--text-muted);
    }

    .code-block {
      margin: 0;
      padding: 1rem;
      border-radius: 10px;
      border: 1px solid var(--border);
      background: var(--surface);
      overflow-x: auto;
      font-size: 0.88rem;
      line-height: 1.55;
    }

    .section-callout {
      padding: 0.95rem 1.15rem;
      border-left: 3px solid var(--accent);
      border-radius: 0 10px 10px 0;
      background: var(--accent-soft);
    }

    .section-callout p {
      margin: 0;
      font-weight: 500;
    }

    .modules-footer {
      border-top: 1px solid var(--border);
      padding-top: 1.25rem;
      display: grid;
      gap: 0.75rem;
    }

    .module-chips {
      list-style: none;
      margin: 0;
      padding: 0;
      display: flex;
      flex-wrap: wrap;
      gap: 0.5rem;
    }

    .module-chips code {
      display: inline-block;
      padding: 0.22rem 0.55rem;
      border-radius: 6px;
      border: 1px solid var(--border);
      background: var(--surface);
      font-size: 0.84rem;
    }

    .post-pager {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
      gap: 1rem;
    }

    .pager-link {
      display: grid;
      gap: 0.35rem;
      text-decoration: none;
      color: var(--text);
      padding: 1.1rem 1.25rem;
    }

    .pager-link:hover {
      border-color: var(--accent);
    }

    .pager-next {
      text-align: right;
    }

    .pager-label {
      font-size: 0.82rem;
      font-weight: 600;
      color: var(--text-muted);
    }

    .not-found-card {
      display: grid;
      gap: 0.85rem;
      justify-items: start;
      padding: 2rem;
    }

    .not-found-card h1,
    .not-found-card p {
      margin: 0;
    }
  `,
})
export class BlogPostPage {
  readonly slug = input<string>('');

  private readonly postIndex = computed(() =>
    BLOG_POSTS.findIndex((entry) => entry.slug === this.slug()),
  );

  readonly post = computed(() => {
    const index = this.postIndex();
    return index >= 0 ? (BLOG_POSTS[index] ?? null) : null;
  });

  readonly prevPost = computed(() => {
    const index = this.postIndex();
    return index > 0 ? (BLOG_POSTS[index - 1] ?? null) : null;
  });

  readonly nextPost = computed(() => {
    const index = this.postIndex();
    return index >= 0 && index < BLOG_POSTS.length - 1 ? (BLOG_POSTS[index + 1] ?? null) : null;
  });
}
