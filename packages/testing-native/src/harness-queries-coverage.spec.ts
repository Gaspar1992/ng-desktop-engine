import { Component, signal } from '@angular/core';
import { NATIVE_UI_DIRECTIVES } from '@ng-desktop/platform';
import { createNativeTestHarness, provideNativeTesting } from './index';

describe('NativeTestHarness and NativeSceneTree full query coverage', () => {
  it('queries by id, text, attr, formats debugTree, and dispatches type/toggle/select', () => {
    @Component({
      imports: [NATIVE_UI_DIRECTIVES],
      template: `
        <ng-box orientation="vertical">
          <ng-label id="hero" text="Welcome Hero"></ng-label>
          <ng-entry id="name-input" (input)="lastInput.set($event)"></ng-entry>
          <ng-switch id="dark-toggle" (toggled)="lastToggle.set($event)"></ng-switch>
          <ng-select id="role-select" (change)="lastSelect.set($event)"></ng-select>
        </ng-box>
      `,
    })
    class HarnessQueryHostComponent {
      readonly lastInput = signal<unknown>(null);
      readonly lastToggle = signal<unknown>(null);
      readonly lastSelect = signal<unknown>(null);
    }

    const harness = createNativeTestHarness(HarnessQueryHostComponent, {
      providers: [provideNativeTesting()],
    });
    harness.detectChanges();

    expect(harness.componentInstance).toBeDefined();
    expect(harness.commandLog.length).toBeGreaterThan(0);

    const hero = harness.getById('hero');
    expect(hero.tag).toBe('ng-label');
    expect(harness.queryById('missing-id')).toBeNull();
    expect(() => harness.getById('missing-id')).toThrow('Expected native widget with id');

    expect(harness.getByText('Welcome').id).toBe(hero.id);
    expect(harness.queryByText('Nonexistent')).toBeNull();
    expect(() => harness.getByText(/Missing/)).toThrow('Expected native widget matching text');

    expect(harness.scene.queryByAttr('orientation', 'vertical')?.tag).toBe('ng-box');
    expect(harness.scene.queryByAttr('missing-attr')).toBeNull();
    expect(harness.debugTree()).toContain('<ng-label#');

    harness.type(harness.getById('name-input'), 'Ada');
    harness.toggle(harness.getById('dark-toggle'), true);
    harness.select(harness.getById('role-select'), 'admin');

    expect(harness.componentInstance.lastInput()).toBeDefined();
    expect(harness.componentInstance.lastToggle()).toBeDefined();
    expect(harness.componentInstance.lastSelect()).toBeDefined();

    // Exercise insert_before, remove, remove_attr, add_class, remove_class, destroy, queryByTag, and queryAllByText
    harness.scene.applyBatch(
      [
        'create 901 ng-box',
        'create 902 ng-label',
        'text 902 ItemA',
        'attr 902 role note',
        'remove_attr 902 role',
        'add_class 902 pill',
        'remove_class 902 pill',
        'create 903 ng-label',
        'text 903 ItemB',
        'append 1 901',
        'append 901 903',
        'insert_before 901 902 903',
        'remove 901 902',
        'destroy 902',
      ].join('\n'),
    );
    expect(harness.queryByTag('ng-box')?.tag).toBe('ng-box');
    expect(harness.queryAllByText('ItemB')).toHaveLength(1);
    expect(harness.scene.queryAllByText('ItemA')).toHaveLength(0);
  });
});
