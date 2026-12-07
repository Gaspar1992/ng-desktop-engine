import { InMemorySqliteStore } from '../bridge/bridge-sqlite';
import { parseRuntimeStyles } from '../index';

describe('InMemorySqliteStore and CSS runtime style parser edge branches', () => {
  it('executes CREATE, INSERT, UPDATE, DELETE, WHERE LIKE/=, and ORDER BY DESC in InMemorySqliteStore', () => {
    const db = new InMemorySqliteStore();
    expect(
      db.execute('CREATE TABLE notes (id INTEGER PRIMARY KEY, title TEXT, score INTEGER);'),
    ).toBe(true);
    expect(
      db.execute(
        "INSERT INTO notes (id, title, score) VALUES (1, 'First''s note', 10); INSERT INTO notes (id, title, score) VALUES (2, 'Second', 30);",
      ),
    ).toBe(true);

    const desc = db.query(
      "SELECT id, title FROM notes WHERE title LIKE '%e%' ORDER BY score DESC;",
    );
    expect(desc).toHaveLength(2);
    expect(desc[0]!['id']).toBe('2');

    expect(db.query('SELECT * FROM missing_table;')).toEqual([]);
    expect(db.query('INVALID SQL')).toEqual([]);

    expect(db.execute("UPDATE notes SET title = 'Updated' WHERE id = 1;")).toBe(true);
    expect(db.query('SELECT title FROM notes WHERE id = 1;')[0]!['title']).toBe('Updated');
    expect(db.execute('DELETE FROM notes WHERE id = 2;')).toBe(true);
    expect(db.query('SELECT * FROM notes;')).toHaveLength(1);
  });

  it('parses :host, _ngcontent scoping, :focus-visible, CSS var() fallbacks, and @media queries', () => {
    const css = `
      :host[_nghost-ng-c1] { --accent: #38bdf8; background: var(--accent, #000); }
      .btn[_ngcontent-ng-c1]:focus-visible { opacity: 0.9; border-radius: 6px; }
      .layout {
        display: flex;
        flex-direction: row;
        flex-wrap: wrap;
        flex: 1 0 120px;
        width: 100%;
        height: 100%;
        row-gap: 8px;
        transition: opacity 250ms;
      }
      .grid-auto {
        grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
        justify-self: start;
        align-self: end;
      }
      .grid-fixed {
        grid-template-columns: repeat(3, 1fr);
        width: 240px;
        height: 80px;
        justify-content: center;
        align-items: stretch;
        transition-duration: 0.2s;
        transition-property: background;
      }
      @media (prefers-color-scheme: dark) {
        .card[_ngcontent-ng-c1] { color: #f8fafc; }
      }
    `;
    const rules = parseRuntimeStyles(css);
    expect(rules.some((r) => r.className === 'btn__ng-c1' && r.pseudoClass === 'focus')).toBe(true);
    expect(rules.some((r) => r.className === 'card__ng-c1')).toBe(true);
    expect(rules.find((r) => r.className === 'grid-fixed')?.minWidth).toBe(240);
    expect(rules.find((r) => r.className === 'grid-auto')?.maxChildren).toBe(12);
  });
});
