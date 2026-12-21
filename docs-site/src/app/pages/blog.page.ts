import { Component, computed, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { BLOG_POSTS, BlogCategory } from '../data/blog-posts.data';

type CategoryFilter = 'All' | BlogCategory;

const CATEGORY_FILTERS: readonly CategoryFilter[] = [
  'All',
  'Lessons Learned',
  'Rust & FFI',
  'Compiler & IR',
  'Architecture',
];

@Component({
  selector: 'docs-blog-page',
  imports: [RouterLink],
  template: `
    <div class="docs-container blog-shell">
      <section class="blog-hero card">
        <span class="eyebrow">Engineering Blog &amp; Learning Journal</span>
        <h1>Lessons from Building a Native Desktop Engine</h1>
        <p class="blog-lead">
          <code>ng-desktop-engine</code> is an open learning and systems-engineering case study.
          This series documents the architecture, the ecosystem tradeoffs against tools like Tauri,
          Lynx, and Slint, and what it actually takes to drive GTK4, WinUI, and AppKit from Angular
          22 without a WebView.
        </p>

        <div class="filter-row" role="group" aria-label="Filter articles by category">
          @for (category of categories; track category) {
            <button
              type="button"
              class="btn filter-btn"
              [class.is-active]="activeCategory() === category"
              [attr.aria-pressed]="activeCategory() === category"
              (click)="activeCategory.set(category)"
            >
              {{ category }}
            </button>
          }
        </div>
      </section>

      <section class="posts-grid" aria-label="Engineering blog articles">
        @for (post of filteredPosts(); track post.slug) {
          <article class="card post-card">
            <div class="post-meta">
              <span class="series-badge">Part {{ post.seriesOrder }}</span>
              <span class="category-pill">{{ post.category }}</span>
              <span class="meta-text">{{ post.date }} · {{ post.readingTime }}</span>
            </div>

            <h2>
              <a [routerLink]="['/blog', post.slug]" class="post-title-link">{{ post.title }}</a>
            </h2>
            <p class="post-summary">{{ post.summary }}</p>

            <div class="tag-list" aria-label="Topics">
              @for (tag of post.tags; track tag) {
                <span class="tag-chip">{{ tag }}</span>
              }
            </div>

            <div class="post-footer">
              <a [routerLink]="['/blog', post.slug]" class="btn btn-primary">Read article</a>
            </div>
          </article>
        } @empty {
          <article class="card empty-card">
            <p>No articles match the selected category.</p>
          </article>
        }
      </section>
    </div>
  `,
  styles: `
    .blog-shell {
      display: grid;
      gap: 2rem;
    }

    .blog-hero {
      display: grid;
      gap: 1rem;
      justify-items: start;
      padding: 2rem;
      background:
        radial-gradient(circle at top right, var(--accent-soft), transparent 46%),
        var(--bg-elevated);
      box-shadow: var(--shadow-md);
    }

    h1 {
      margin: 0;
      font-size: clamp(1.75rem, 3.4vw, 2.5rem);
      line-height: 1.16;
      letter-spacing: -0.02em;
    }

    .blog-lead {
      margin: 0;
      max-width: 70ch;
      color: var(--text-muted);
      font-size: 1.02rem;
    }

    .filter-row {
      display: flex;
      flex-wrap: wrap;
      gap: 0.5rem;
      padding-top: 0.35rem;
    }

    .filter-btn {
      font-size: 0.88rem;
      background: var(--surface);
      color: var(--text-muted);
      border: 1px solid var(--border);
    }

    .filter-btn.is-active {
      background: var(--accent-soft);
      color: var(--text);
      border-color: var(--accent);
    }

    .posts-grid {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
      gap: 1.25rem;
    }

    .post-card {
      display: grid;
      grid-template-rows: auto auto 1fr auto auto;
      gap: 0.85rem;
      padding: 1.5rem;
    }

    .post-meta {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 0.5rem;
      font-size: 0.82rem;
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

    .post-card h2 {
      margin: 0;
      font-size: 1.25rem;
      line-height: 1.3;
    }

    .post-title-link {
      color: var(--text);
      text-decoration: none;
    }

    .post-title-link:hover {
      color: var(--accent);
    }

    .post-summary {
      margin: 0;
      color: var(--text-muted);
      font-size: 0.95rem;
      line-height: 1.55;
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

    .post-footer {
      display: flex;
      align-items: center;
      padding-top: 0.25rem;
    }

    .empty-card {
      color: var(--text-muted);
    }
  `,
})
export class BlogPage {
  readonly categories = CATEGORY_FILTERS;
  readonly activeCategory = signal<CategoryFilter>('All');

  readonly filteredPosts = computed(() => {
    const selected = this.activeCategory();
    if (selected === 'All') {
      return BLOG_POSTS;
    }
    return BLOG_POSTS.filter((post) => post.category === selected);
  });
}
